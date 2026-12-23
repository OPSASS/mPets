use std::time::Instant;

use crate::win::RECT;

use super::{capture, detect, diff, Element};

/// What a piece of the screen is, as far as Windows can tell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Kind {
    Text,
    Icon,
    Button,
    /// An input box or drop-down list.
    Field,
    /// A check box or radio button.
    Check,
    Link,
    Tab,
    MenuItem,
    /// A whole window title bar.
    Title,
    CloseButton,
    MaxButton,
    MinButton,
    /// The little app icon at the left of a title bar.
    AppIcon,
    /// A top corner of a window, to bite.
    Corner,
}

impl Kind {
    /// The copy is an opaque block: no words to jumble, bites come off its edge.
    pub fn boxy(self) -> bool {
        !matches!(self, Kind::Text | Kind::Icon)
    }

    /// What a person pet may say on taking it.
    pub fn quips(self) -> &'static [&'static str] {
        match self {
            Kind::CloseButton => &["Nút đóng là của tớ!", "Hết tắt được rồi nha!", "Dấu X này đẹp ghê."],
            Kind::MaxButton | Kind::MinButton => &["Nút này để làm gì ta?", "Cho tớ mượn cái nút nhé."],
            Kind::Title => &["Thanh này dài ghê!", "Tớ lấy thanh tiêu đề nha.", "Cửa sổ này hết tên rồi."],
            Kind::MenuItem => &["Menu này của tớ!", "Chọn món này nè."],
            Kind::Tab => &["Tớ mang tab này đi chơi."],
            Kind::Field => &["Ô này để gõ chữ à?", "Ô trống, tớ lấy nhé."],
            Kind::Check => &["Tích hay không tích đây?"],
            Kind::Link => &["Link này dẫn đi đâu ta?"],
            Kind::Button => &["Bấm thử nha!", "Cái nút này hay quá."],
            Kind::AppIcon => &["Icon nhỏ xinh!"],
            _ => &[],
        }
    }
}

/// A recognised piece of the screen, in screen pixels.
#[derive(Clone, Copy)]
pub struct Found {
    pub kind: Kind,
    pub rect: RECT,
}

fn contains(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::object_at;

/// Only pixels are looked at where the system does not say what is on the screen.
#[cfg(not(windows))]
fn object_at(_x: i32, _y: i32) -> Option<Found> {
    None
}

/// The widest piece of a title bar the pet takes.
#[cfg_attr(not(windows), allow(dead_code))]
pub(super) const MAX_TITLE: i32 = 720;

/// Things found at `points`, nearest first as the points are given, without looking past
/// `budget_ms` or into `avoid` (the app's own windows).
pub fn near(points: &[(i32, i32)], avoid: &[RECT], budget_ms: u128, most: usize) -> Vec<Found> {
    let start = Instant::now();
    let mut out: Vec<Found> = Vec::new();
    for &(x, y) in points {
        if out.len() >= most || start.elapsed().as_millis() > budget_ms {
            break;
        }
        if avoid.iter().chain(out.iter().map(|f| &f.rect)).any(|r| contains(r, x, y)) {
            continue;
        }
        let Some(f) = object_at(x, y) else { continue };
        if avoid.iter().any(|a| super::intersects(a, &f.rect)) || out.iter().any(|o| (o.rect.left, o.rect.top, o.rect.right, o.rect.bottom) == (f.rect.left, f.rect.top, f.rect.right, f.rect.bottom)) {
            continue;
        }
        out.push(f);
    }
    out
}

/// The most common colour of each row, for a bar emptied of its contents.
fn row_modes(px: &[u32], w: usize, h: usize) -> Vec<u32> {
    (0..h)
        .map(|y| {
            let mut row: Vec<u32> = px[y * w..(y + 1) * w].iter().map(|c| c & 0xF0F0F0).collect();
            row.sort_unstable();
            let (mut best, mut n, mut i) = (row[0], 0, 0);
            while i < row.len() {
                let j = row[i..].iter().position(|&c| c != row[i]).map_or(row.len(), |k| i + k);
                if j - i > n {
                    (best, n) = (row[i], j - i);
                }
                i = j;
            }
            let hits: Vec<u32> = px[y * w..(y + 1) * w].iter().copied().filter(|c| c & 0xF0F0F0 == best).collect();
            let avg = |s: u32| hits.iter().map(|c| (c >> s) & 0xFF).sum::<u32>() / hits.len().max(1) as u32;
            0xFF00_0000 | avg(16) << 16 | avg(8) << 8 | avg(0)
        })
        .collect()
}

/// A copy of what was found that the pet can carry off, with the patch that hides the real one.
pub fn element_of(f: &Found) -> Option<Element> {
    let r = f.rect;
    let (w, h) = ((r.right - r.left) as usize, (r.bottom - r.top) as usize);
    if w < 6 || h < 6 {
        return None;
    }
    // Text and pictures are cut out of their background, like the ones found in pixels.
    if matches!(f.kind, Kind::Text | Kind::Icon) {
        const PAD: i32 = 8;
        let around = RECT { left: r.left - PAD, top: r.top - PAD, right: r.right + PAD, bottom: r.bottom + PAD };
        let px = capture(around)?;
        let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        let mut els = detect(&px, w + 2 * PAD as usize, h + 2 * PAD as usize, around.left, around.top, &[]);
        els.retain(|e| !e.boxy);
        let best = els.into_iter().min_by_key(|e| (e.x0 + e.w as i32 / 2 - cx).abs() + (e.y0 + e.h as i32 / 2 - cy).abs());
        if let Some(mut e) = best {
            e.kind = f.kind;
            return Some(e);
        }
    }
    // A block: the copy is the thing itself, the patch is what is round it.
    let ring = RECT { left: r.left - 2, top: r.top - 2, right: r.right + 2, bottom: r.bottom + 2 };
    let px = capture(ring)?;
    let rw = w + 4;
    let at = |x: usize, y: usize| px[y * rw + x] | 0xFF00_0000;
    let sprite: Vec<u32> = (0..w * h).map(|i| at(2 + i % w, 2 + i / w)).collect();
    let patch: Vec<u32> = match f.kind {
        Kind::Title => {
            let rows = row_modes(&sprite, w, h);
            (0..w * h).map(|i| rows[i / w]).collect()
        }
        _ => {
            // Each row runs from the colour left of it to the colour right of it. Caption buttons
            // sit against the window edge, so only the title bar side is used for them.
            let above = at(rw / 2, 0);
            (0..h)
                .flat_map(|y| {
                    let (l, rr) = (at(0, y + 2), at(rw - 1, y + 2));
                    let (l, rr) = match f.kind {
                        Kind::CloseButton | Kind::MaxButton | Kind::MinButton => (l, l),
                        Kind::AppIcon => (rr, rr),
                        _ if diff(l, rr) > 80 => {
                            let c = if diff(l, above) <= diff(rr, above) { l } else { rr };
                            (c, c)
                        }
                        _ => (l, rr),
                    };
                    (0..w).map(move |x| {
                        let t = x as f32 / (w - 1).max(1) as f32;
                        let mix = |s: u32| {
                            let (a, b) = (((l >> s) & 0xFF) as f32, ((rr >> s) & 0xFF) as f32);
                            (a + (b - a) * t) as u32
                        };
                        0xFF00_0000 | mix(16) << 16 | mix(8) << 8 | mix(0)
                    })
                })
                .collect()
        }
    };
    let check_rect = RECT { left: r.left - 1, top: r.top - 1, right: r.right + 1, bottom: r.bottom + 1 };
    let check: Vec<u32> = (1..h + 3).flat_map(|y| (1..w + 3).map(move |x| (x, y))).map(|(x, y)| px[y * rw + x]).collect();
    Some(Element {
        x0: r.left,
        y0: r.top,
        w,
        h,
        sprite,
        patch_x: r.left,
        patch_y: r.top,
        patch_w: w,
        patch_h: h,
        patch,
        check_rect,
        check,
        boxy: f.kind.boxy(),
        corner: None,
        kind: f.kind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_bar_is_emptied_to_its_own_colour() {
        let (w, h) = (40, 3);
        let mut px = vec![0xFF20_4080u32; w * h];
        px[w + 5] = 0xFFFF_FFFF;
        px[w + 6] = 0xFFFF_FFFF;
        let rows = row_modes(&px, w, h);
        assert!(rows.iter().all(|&c| diff(c, 0xFF20_4080) < 30), "{rows:x?}");
    }

    #[test]
    fn only_controls_are_boxy() {
        assert!(Kind::CloseButton.boxy() && !Kind::Text.boxy());
        assert!(!Kind::Title.quips().is_empty());
    }
}
