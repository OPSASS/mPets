use std::ffi::c_void;
use std::mem::{size_of, transmute, zeroed};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::System::Variant::{VariantClear, VARIANT, VT_I4};
use windows_sys::Win32::UI::Accessibility::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::{contains, Found, Kind, MAX_TITLE};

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
pub(super) fn object_at(x: i32, y: i32) -> Option<Found> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_are_told_apart_by_role() {
        assert_eq!(kind_of_role(ROLE_SYSTEM_PUSHBUTTON), Some(Kind::Button));
        assert_eq!(kind_of_role(ROLE_SYSTEM_PAGETAB), Some(Kind::Tab));
        assert_eq!(kind_of_role(ROLE_SYSTEM_TEXT), Some(Kind::Field));
        assert_eq!(kind_of_role(ROLE_SYSTEM_CLIENT), None);
    }
}
