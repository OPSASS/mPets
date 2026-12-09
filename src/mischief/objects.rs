use std::ffi::c_void;
use std::mem::{size_of, transmute, zeroed};
use std::ptr::null_mut;
use std::time::Instant;

use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::System::Variant::{VariantClear, VARIANT, VT_I4};
use windows_sys::Win32::UI::Accessibility::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::{capture, detect, diff, Element};

/// What a piece of the screen is, as far as Windows can tell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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

fn ensure_com() {
    thread_local!(static DONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    DONE.with(|d| {
        if !d.get() {
            // SAFETY: plain COM start-up for this thread; a thread already started in another mode is fine too.
            unsafe { CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as u32) };
            d.set(true);
        }
    });
}

/// Asks window `hwnd` which part of it is at (x, y), like Windows does when the mouse moves.
fn hit(hwnd: HWND, x: i32, y: i32) -> Option<u32> {
    let lp = ((y as u16 as u32) << 16 | x as u16 as u32) as isize;
    let mut res = 0usize;
    // SAFETY: WM_NCHITTEST carries no pointers. The timeout keeps a hung window from blocking the app.
    let ok = unsafe { SendMessageTimeoutW(hwnd, WM_NCHITTEST, 0, lp, SMTO_ABORTIFHUNG | SMTO_BLOCK, 40, &mut res) };
    (ok != 0).then_some(res as u32)
}

/// How far around (x, y) window `hwnd` answers `code`: the rectangle of that button or bar.
fn extent(hwnd: HWND, x: i32, y: i32, code: u32, max_w: i32, max_h: i32) -> RECT {
    const STEP: i32 = 3;
    let reach = |dx: i32, dy: i32, max: i32| {
        let mut k = STEP;
        while k <= max && hit(hwnd, x + dx * k, y + dy * k) == Some(code) {
            k += STEP;
        }
        k - STEP
    };
    let (l, r) = (reach(-1, 0, max_w), reach(1, 0, max_w));
    let (t, b) = (reach(0, -1, max_h), reach(0, 1, max_h));
    RECT { left: x - l - 1, top: y - t - 1, right: x + r + 2, bottom: y + b + 2 }
}

/// Browsers and Electron apps switch their whole accessibility tree on when asked, which costs
/// them a lot of CPU, so they are only looked at through hit tests and pixels.
fn heavy(hwnd: HWND) -> bool {
    let mut buf = [0u16; 64];
    // SAFETY: the buffer outlives the call and its length is passed.
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize;
    let class = String::from_utf16_lossy(&buf[..n]);
    class.starts_with("Chrome_WidgetWin") || class.starts_with("MozillaWindowClass")
}

type Com = *mut c_void;

/// Method `i` of a COM object's table.
unsafe fn method(p: Com, i: usize) -> usize {
    // SAFETY: `p` is a live COM object, whose first field points at its method table.
    unsafe { *(*(p as *const *const usize)).add(i) }
}

/// Role and rectangle of the accessible object at (x, y), through MSAA (`IAccessible`).
fn accessible_at(x: i32, y: i32) -> Option<(u32, RECT)> {
    ensure_com();
    // SAFETY: IAccessible's table is fixed by the COM ABI: Release is 2, get_accRole 13,
    // accLocation 22. Every VARIANT read is cleared and the object released once.
    unsafe {
        let mut acc: Com = null_mut();
        let mut child: VARIANT = zeroed();
        if AccessibleObjectFromPoint(POINT { x, y }, &mut acc, &mut child) < 0 || acc.is_null() {
            return None;
        }
        let get_role: extern "system" fn(Com, VARIANT, *mut VARIANT) -> i32 = transmute(method(acc, 13));
        let location: extern "system" fn(Com, *mut i32, *mut i32, *mut i32, *mut i32, VARIANT) -> i32 = transmute(method(acc, 22));
        let release: extern "system" fn(Com) -> u32 = transmute(method(acc, 2));
        let mut role: VARIANT = zeroed();
        let r = if get_role(acc, child, &mut role) >= 0 && role.Anonymous.Anonymous.vt == VT_I4 { Some(role.Anonymous.Anonymous.Anonymous.lVal as u32) } else { None };
        VariantClear(&mut role);
        let (mut l, mut t, mut w, mut h) = (0, 0, 0, 0);
        let rect = (location(acc, &mut l, &mut t, &mut w, &mut h, child) >= 0).then_some(RECT { left: l, top: t, right: l + w, bottom: t + h });
        VariantClear(&mut child);
        release(acc);
        Some((r?, rect?))
    }
}

fn kind_of_role(role: u32) -> Option<Kind> {
    Some(match role {
        ROLE_SYSTEM_PUSHBUTTON | ROLE_SYSTEM_BUTTONDROPDOWN | ROLE_SYSTEM_BUTTONMENU | ROLE_SYSTEM_SPLITBUTTON | ROLE_SYSTEM_BUTTONDROPDOWNGRID => Kind::Button,
        ROLE_SYSTEM_CHECKBUTTON | ROLE_SYSTEM_RADIOBUTTON => Kind::Check,
        ROLE_SYSTEM_TEXT | ROLE_SYSTEM_COMBOBOX | ROLE_SYSTEM_SPINBUTTON => Kind::Field,
        ROLE_SYSTEM_LINK => Kind::Link,
        ROLE_SYSTEM_PAGETAB => Kind::Tab,
        ROLE_SYSTEM_MENUITEM => Kind::MenuItem,
        ROLE_SYSTEM_LISTITEM | ROLE_SYSTEM_OUTLINEITEM | ROLE_SYSTEM_GRAPHIC => Kind::Icon,
        ROLE_SYSTEM_STATICTEXT => Kind::Text,
        _ => return None,
    })
}

/// What is at screen point (x, y), if it is something the pet can take: first the window's own
/// answer for its frame (title bar and its buttons, menu bar), then the accessibility tree.
pub fn object_at(x: i32, y: i32) -> Option<Found> {
    // SAFETY: plain window queries on whatever window is under the point.
    let (root, own) = unsafe {
        let w = WindowFromPoint(POINT { x, y });
        let root = GetAncestor(w, GA_ROOT);
        let mut pid = 0;
        GetWindowThreadProcessId(root, &mut pid);
        (root, pid == GetCurrentProcessId())
    };
    if root.is_null() || own {
        return None;
    }
    let win = crate::world::window_rect(root as usize)?;
    let found = |kind, rect| Some(Found { kind, rect });
    match hit(root, x, y)? {
        HTCLOSE => found(Kind::CloseButton, extent(root, x, y, HTCLOSE, 90, 60)),
        HTMAXBUTTON => found(Kind::MaxButton, extent(root, x, y, HTMAXBUTTON, 90, 60)),
        HTMINBUTTON => found(Kind::MinButton, extent(root, x, y, HTMINBUTTON, 90, 60)),
        HTSYSMENU => found(Kind::AppIcon, extent(root, x, y, HTSYSMENU, 40, 40)),
        HTCAPTION => {
            // The whole bar, or a long torn-off piece of it round the point on wide windows.
            let bar = extent(root, x, y, HTCAPTION, 0, 50);
            let (left, right) = (win.left, win.right);
            let (l, r) = if right - left <= MAX_TITLE { (left, right) } else { let l = (x - MAX_TITLE / 2).clamp(left, right - MAX_TITLE); (l, l + MAX_TITLE) };
            found(Kind::Title, RECT { left: l, top: bar.top.max(win.top), right: r, bottom: bar.bottom })
        }
        HTMENU => {
            // SAFETY: the menu bar queries only read the menu's item rectangles.
            unsafe {
                let menu = GetMenu(root);
                let i = MenuItemFromPoint(root, menu, POINT { x, y });
                let mut info: MENUBARINFO = zeroed();
                info.cbSize = size_of::<MENUBARINFO>() as u32;
                (i >= 0 && GetMenuBarInfo(root, OBJID_MENU, i + 1, &mut info) != 0).then(|| Found { kind: Kind::MenuItem, rect: info.rcBar })
            }
        }
        HTCLIENT if !heavy(root) => {
            let (role, rect) = accessible_at(x, y)?;
            let kind = kind_of_role(role)?;
            let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
            (contains(&rect, x, y) && (6..=420).contains(&w) && (6..=110).contains(&h)).then_some(Found { kind, rect })
        }
        _ => None,
    }
}

/// The widest piece of a title bar the pet takes.
const MAX_TITLE: i32 = 720;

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
    fn controls_are_told_apart_by_role() {
        assert_eq!(kind_of_role(ROLE_SYSTEM_PUSHBUTTON), Some(Kind::Button));
        assert_eq!(kind_of_role(ROLE_SYSTEM_PAGETAB), Some(Kind::Tab));
        assert_eq!(kind_of_role(ROLE_SYSTEM_TEXT), Some(Kind::Field));
        assert_eq!(kind_of_role(ROLE_SYSTEM_CLIENT), None);
        assert!(Kind::CloseButton.boxy() && !Kind::Text.boxy());
        assert!(!Kind::Title.quips().is_empty());
    }
}
