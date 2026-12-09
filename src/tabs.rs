use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{HDC, HFONT};

use crate::setup::{BG, INK, PINK_D, PINK_L};
use crate::win;

/// The pet's windows that open from one another like tabs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Profile,
    Shop,
    Sound,
    /// Making a character with an AI image site.
    Ai,
    Donate,
}

const TABS: [(Tab, &str); 5] =
    [(Tab::Profile, "Hồ sơ"), (Tab::Shop, "Cửa hàng"), (Tab::Sound, "Âm thanh"), (Tab::Ai, "AI"), (Tab::Donate, "Ủng hộ")];

/// Tab boxes in window units: a row along the bottom of the 38-unit pink header from `x0`.
pub struct TabRow {
    boxes: Vec<(Tab, (i32, i32, i32, i32))>,
    pub active: Tab,
}

impl TabRow {
    pub fn new(dc: HDC, font: HFONT, x0: i32, active: Tab) -> TabRow {
        let mut x = x0;
        let boxes = TABS
            .iter()
            .map(|&(t, label)| {
                let (tw, _) = win::measure_text(dc, font, label, 1000);
                let r = (x, 22, tw + 10, 16);
                x += r.2 + 2;
                (t, r)
            })
            .collect();
        TabRow { boxes, active }
    }

    /// The other tab under the point, if any.
    pub fn hit(&self, x: i32, y: i32) -> Option<Tab> {
        self.boxes.iter().find(|(t, r)| *t != self.active && x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3).map(|(t, _)| *t)
    }

    /// Draws the tabs into a `w`-unit-wide canvas: the active one joins the window body below.
    pub fn paint(&self, px: &mut [u32], w: i32, hover: Option<Tab>) {
        let h = px.len() as i32 / w;
        let mut rect = |x: i32, y: i32, rw: i32, rh: i32, c: u32| {
            for yy in y.max(0)..(y + rh).min(h) {
                for xx in x.max(0)..(x + rw).min(w) {
                    px[(yy * w + xx) as usize] = 0xFF00_0000 | c;
                }
            }
        };
        for &(t, (x, y, bw, bh)) in &self.boxes {
            let on = t == self.active;
            let fill = if on { BG } else if hover == Some(t) { 0xFFF6D8 } else { PINK_L };
            let top = if on { y - 2 } else { y };
            rect(x + 1, top, bw - 2, 1, INK);
            rect(x, top + 1, 1, y + bh - top - 1, INK);
            rect(x + bw - 1, top + 1, 1, y + bh - top - 1, INK);
            rect(x + 1, top + 1, bw - 2, y + bh - top - 1, fill);
            if !on {
                rect(x + 1, y + bh - 1, bw - 2, 1, PINK_D);
            }
        }
    }

    /// Labels, drawn with GDI after the shapes.
    pub fn label(&self, dc: HDC, font: HFONT) {
        for &(t, (x, y, bw, bh)) in &self.boxes {
            let label = TABS.iter().find(|(tt, _)| *tt == t).map_or("", |(_, l)| l);
            let (tw, th) = win::measure_text(dc, font, label, 1000);
            let top = if t == self.active { y - 1 } else { y };
            let (lx, ly) = (x + (bw - tw) / 2, top + (bh - th) / 2);
            win::draw_text(dc, font, label, RECT { left: lx, top: ly, right: lx + tw + 2, bottom: ly + th }, INK);
        }
    }
}

/// One pixel size for all the tab windows, so their tabs and text look the same in each: the
/// largest that fits every one of them on screen.
pub fn scale() -> i32 {
    [crate::setup::SIZE, crate::shop::size(), crate::voice::size(), crate::about::SIZE]
        .iter()
        .map(|&(w, h)| crate::import::fit_scale(w, h))
        .min()
        .unwrap_or(1)
}

/// Where a tab switch leaves off: the next tab and the center of the window it closes.
pub type Switch = Option<(Tab, (i32, i32))>;

/// Top-left of a `w` x `h` window centered on `at` (or on the work area), kept on screen.
pub fn origin(at: Option<(i32, i32)>, w: i32, h: i32) -> (i32, i32) {
    let area = win::work_area();
    let (cx, cy) = at.unwrap_or(((area.left + area.right) / 2, (area.top + area.bottom) / 2));
    let x = (cx - w / 2).clamp(area.left, (area.right - w).max(area.left));
    let y = (cy - h / 2).clamp(area.top, (area.bottom - h).max(area.top));
    (x, y)
}

