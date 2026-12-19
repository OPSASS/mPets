use std::mem::{size_of, zeroed};

use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug)]
pub struct Surface {
    /// 0 = floor (top edge of the taskbar)
    pub hwnd: usize,
    pub left: i32,
    pub right: i32,
    pub y: i32,
}

/// A vertical edge the pet can climb: a side of a window or of the screen.
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    /// 0 = screen edge
    pub hwnd: usize,
    pub x: i32,
    pub top: i32,
    pub bottom: i32,
    /// Which side of `x` the pet's body hangs on: -1 = left of the edge, +1 = right.
    pub side: i32,
}

#[derive(Clone, Copy)]
pub struct Monitor {
    pub full: RECT,
    pub work: RECT,
}

/// Standing surfaces: visible top edges of windows (with occlusion) and the taskbar top edge of each monitor.
pub struct World {
    pub surfaces: Vec<Surface>,
    pub walls: Vec<Wall>,
    pub monitors: Vec<Monitor>,
    pub virt: RECT,
    /// Ledges of the pet's own furniture, standing surfaces kept across refreshes.
    pub extra: Vec<Surface>,
    own: usize,
    wins: Vec<(usize, RECT, bool)>,
}

fn same(a: &RECT, b: &RECT) -> bool {
    (a.left, a.top, a.right, a.bottom) == (b.left, b.top, b.right, b.bottom)
}

fn rect0() -> RECT {
    RECT { left: 0, top: 0, right: 0, bottom: 0 }
}

pub fn frame_rect(hwnd: HWND) -> Option<RECT> {
    unsafe {
        let mut r = rect0();
        let hr = DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            &mut r as *mut _ as *mut _,
            size_of::<RECT>() as u32,
        );
        if hr == 0 || GetWindowRect(hwnd, &mut r) != 0 { Some(r) } else { None }
    }
}

fn cloaked(hwnd: HWND) -> bool {
    let mut v: u32 = 0;
    unsafe {
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, &mut v as *mut _ as *mut _, 4) == 0 && v != 0
    }
}

fn class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn is_shell(hwnd: HWND) -> bool {
    matches!(
        class_name(hwnd).as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    )
}

/// A made-up desktop for tests: windows that exist only in memory.
#[cfg(test)]
pub mod fake {
    use std::cell::RefCell;

    use windows_sys::Win32::Foundation::RECT;

    pub struct Desk {
        pub screen: RECT,
        pub work: RECT,
        /// Front to back.
        pub wins: Vec<(usize, RECT)>,
    }

    thread_local!(static DESK: RefCell<Option<Desk>> = const { RefCell::new(None) });

    pub fn set(d: Desk) {
        DESK.with(|x| *x.borrow_mut() = Some(d));
    }

    /// Moves (or with None closes) a fake window.
    pub fn move_window(hwnd: usize, r: Option<RECT>) {
        DESK.with(|x| {
            if let Some(d) = x.borrow_mut().as_mut() {
                match r {
                    Some(r) => {
                        if let Some(w) = d.wins.iter_mut().find(|w| w.0 == hwnd) {
                            w.1 = r;
                        }
                    }
                    None => d.wins.retain(|w| w.0 != hwnd),
                }
            }
        });
    }

    pub(super) fn active() -> bool {
        DESK.with(|x| x.borrow().is_some())
    }

    pub(super) fn rect(hwnd: usize) -> Option<RECT> {
        DESK.with(|x| x.borrow().as_ref().and_then(|d| d.wins.iter().find(|w| w.0 == hwnd).map(|w| w.1)))
    }

    pub(super) fn layout() -> Option<(RECT, RECT, Vec<(usize, RECT)>)> {
        DESK.with(|x| x.borrow().as_ref().map(|d| (d.screen, d.work, d.wins.clone())))
    }
}

/// Current frame of a window. None if closed/hidden/minimized.
pub fn window_rect(hwnd: usize) -> Option<RECT> {
    #[cfg(test)]
    if fake::active() {
        return fake::rect(hwnd);
    }
    let h = hwnd as HWND;
    unsafe {
        if IsWindow(h) == 0 || IsWindowVisible(h) == 0 || IsIconic(h) != 0 || cloaked(h) {
            return None;
        }
    }
    frame_rect(h)
}

/// Current top edge of a window: (left, right, top). None if closed/hidden/minimized.
pub fn window_edge(hwnd: usize) -> Option<(i32, i32, i32)> {
    #[cfg(test)]
    if fake::active() {
        return fake::rect(hwnd).map(|r| (r.left, r.right, r.top));
    }
    let h = hwnd as HWND;
    unsafe {
        if IsWindow(h) == 0 || IsWindowVisible(h) == 0 || IsIconic(h) != 0 || cloaked(h) {
            return None;
        }
    }
    frame_rect(h).map(|r| (r.left, r.right, r.top))
}

struct EnumCtx {
    own: usize,
    wins: Vec<(usize, RECT, bool)>,
}

unsafe extern "system" fn enum_windows_cb(hwnd: HWND, lp: LPARAM) -> BOOL {
    let ctx = unsafe { &mut *(lp as *mut EnumCtx) };
    if hwnd as usize == ctx.own {
        return 1;
    }
    unsafe {
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 || cloaked(hwnd) {
            return 1;
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if ex & WS_EX_TRANSPARENT != 0 || GetWindowTextLengthW(hwnd) == 0 || is_shell(hwnd) {
            return 1;
        }
        let Some(r) = frame_rect(hwnd) else { return 1 };
        if r.right - r.left < 120 || r.bottom - r.top < 60 {
            return 1;
        }
        // Tool windows still occlude but don't act as standing surfaces.
        ctx.wins.push((hwnd as usize, r, ex & WS_EX_TOOLWINDOW == 0));
    }
    1
}

unsafe extern "system" fn enum_monitors_cb(m: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
    let list = unsafe { &mut *(lp as *mut Vec<Monitor>) };
    let mut mi: MONITORINFO = unsafe { zeroed() };
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if unsafe { GetMonitorInfoW(m, &mut mi) } != 0 {
        list.push(Monitor { full: mi.rcMonitor, work: mi.rcWork });
    }
    1
}

/// Removes the interval [a, b] from a list of segments.
fn subtract(segs: &mut Vec<(i32, i32)>, a: i32, b: i32) {
    let mut out = Vec::with_capacity(segs.len() + 1);
    for &(l, r) in segs.iter() {
        if b <= l || a >= r {
            out.push((l, r));
            continue;
        }
        if a > l {
            out.push((l, a));
        }
        if b < r {
            out.push((b, r));
        }
    }
    *segs = out;
}

impl World {
    pub fn new(own: usize) -> Self {
        let mut w = World { surfaces: Vec::new(), walls: Vec::new(), monitors: Vec::new(), virt: rect0(), extra: Vec::new(), own, wins: Vec::new() };
        w.refresh();
        w
    }

    /// A desktop of these monitors and no windows.
    #[cfg(test)]
    pub fn with_monitors(monitors: Vec<Monitor>) -> Self {
        let virt = monitors.iter().fold(monitors[0].full, |v, m| RECT { left: v.left.min(m.full.left), top: v.top.min(m.full.top), right: v.right.max(m.full.right), bottom: v.bottom.max(m.full.bottom) });
        let mut w = World { surfaces: Vec::new(), walls: Vec::new(), monitors, virt, extra: Vec::new(), own: 0, wins: Vec::new() };
        w.rebuild();
        w
    }

    pub fn refresh(&mut self) {
        #[cfg(test)]
        if let Some((screen, work, wins)) = fake::layout() {
            self.virt = screen;
            self.monitors = vec![Monitor { full: screen, work }];
            self.wins = wins.into_iter().map(|(h, r)| (h, r, true)).collect();
            self.rebuild();
            return;
        }
        unsafe {
            self.virt = RECT {
                left: GetSystemMetrics(SM_XVIRTUALSCREEN),
                top: GetSystemMetrics(SM_YVIRTUALSCREEN),
                right: GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN),
                bottom: GetSystemMetrics(SM_YVIRTUALSCREEN) + GetSystemMetrics(SM_CYVIRTUALSCREEN),
            };
            let mut mons = Vec::new();
            EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(enum_monitors_cb), &mut mons as *mut _ as LPARAM);
            self.monitors = mons;
            let mut ctx = EnumCtx { own: self.own, wins: std::mem::take(&mut self.wins) };
            ctx.wins.clear();
            EnumWindows(Some(enum_windows_cb), &mut ctx as *mut EnumCtx as LPARAM);
            self.wins = ctx.wins;
        }
        self.rebuild();
    }

    /// Standing surfaces and climbable walls from the monitor and window lists.
    fn rebuild(&mut self) {
        self.surfaces.clear();
        self.walls.clear();
        self.surfaces.extend(self.extra.iter().copied());
        for m in &self.monitors {
            self.surfaces.push(Surface { hwnd: 0, left: m.work.left, right: m.work.right, y: m.work.bottom });
            let (top, bottom) = (m.work.top, m.work.bottom);
            // An edge another monitor carries on from is no wall: the pet walks over instead.
            if self.beside(m, -1).is_none() {
                self.walls.push(Wall { hwnd: 0, x: m.work.left, top, bottom, side: 1 });
            }
            if self.beside(m, 1).is_none() {
                self.walls.push(Wall { hwnd: 0, x: m.work.right, top, bottom, side: -1 });
            }
        }
        // EnumWindows returns windows in z-order from top: front windows occlude the edges of windows behind.
        for i in 0..self.wins.len() {
            let (h, r, can_stand) = self.wins[i];
            if !can_stand {
                continue;
            }
            let Some(m) = self.monitors.iter().find(|m| {
                let cx = (r.left + r.right) / 2;
                cx >= m.full.left && cx < m.full.right && r.top >= m.full.top && r.top < m.work.bottom
            }) else {
                continue;
            };
            if r.top - m.full.top < 50 {
                continue; // maximized / touching the top edge: no room to stand
            }
            let mut segs = vec![(r.left.max(m.full.left), r.right.min(m.full.right))];
            for &(_, o, _) in &self.wins[..i] {
                if o.top < r.top + 2 && o.bottom > r.top - 2 {
                    subtract(&mut segs, o.left, o.right);
                }
            }
            for (l, rr) in segs {
                if rr - l >= 40 {
                    self.surfaces.push(Surface { hwnd: h, left: l, right: rr, y: r.top });
                }
            }
            // Side edges, cut where front windows cover them; keep the visible run that starts at the top.
            let bottom = r.bottom.min(m.work.bottom);
            for (x, side) in [(r.left, -1), (r.right, 1)] {
                if x <= m.work.left + 4 || x >= m.work.right - 4 {
                    continue;
                }
                let mut runs = vec![(r.top, bottom)];
                for &(_, o, _) in &self.wins[..i] {
                    if o.left < x + 6 && o.right > x - 6 {
                        subtract(&mut runs, o.top, o.bottom);
                    }
                }
                if let Some(&(t, b)) = runs.first() {
                    if t == r.top && b - t >= 60 {
                        self.walls.push(Wall { hwnd: h, x, top: t, bottom: b, side });
                    }
                }
            }
        }
    }

    /// Front-most listed window containing the point (our own windows are never listed).
    pub fn window_under(&self, x: i32, y: i32) -> Option<(usize, RECT)> {
        self.wins
            .iter()
            .find(|(_, r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
            .map(|(h, r, _)| (*h, *r))
    }

    /// Closest climbable wall ahead (direction `dir`) within `reach` px whose span covers foot height `y`.
    pub fn wall_ahead(&self, x: f32, y: f32, dir: f32, reach: f32) -> Option<Wall> {
        self.walls
            .iter()
            .filter(|w| {
                let d = (w.x as f32 - x) * dir;
                d >= -2.0 && d <= reach && (w.top as f32) < y - 30.0 && (w.bottom as f32) >= y - 3.0
                    // the pet must be on the outside of the edge it climbs
                    && (w.side as f32) == -dir
            })
            .min_by_key(|w| ((w.x as f32 - x) * dir) as i32)
            .copied()
    }

    /// Highest surface the feet cross when falling from y0 to y1 at x.
    pub fn find_landing(&self, x: f32, y0: f32, y1: f32) -> Option<Surface> {
        self.surfaces
            .iter()
            .filter(|s| (s.y as f32) > y0 && (s.y as f32) <= y1 && x >= s.left as f32 && x <= s.right as f32)
            .min_by_key(|s| s.y)
            .copied()
    }

    /// Surface at the same height that contains x (e.g. the taskbar of a neighbouring monitor).
    pub fn surface_at(&self, x: f32, y: i32, hwnd: usize) -> Option<Surface> {
        self.surfaces
            .iter()
            .find(|s| s.hwnd == hwnd && (s.y - y).abs() <= 2 && x >= s.left as f32 && x <= s.right as f32)
            .copied()
    }

    /// The monitor that carries on from `m` on its left (`side` -1) or right (1) edge, sharing
    /// some height with it.
    fn beside(&self, m: &Monitor, side: i32) -> Option<Monitor> {
        let edge = if side < 0 { m.full.left } else { m.full.right };
        self.monitors
            .iter()
            .find(|n| {
                let near = if side < 0 { n.full.right } else { n.full.left };
                !same(&n.full, &m.full) && (near - edge).abs() <= 2 && n.work.top < m.work.bottom && n.work.bottom > m.work.top
            })
            .copied()
    }

    /// Where a free-roaming pet with its feet at (x, y) may go: its monitor's work area, opened
    /// up towards each neighbouring monitor its feet line up with, so it can walk across.
    pub fn roam_area(&self, x: i32, y: i32) -> RECT {
        let Some(m) = self.monitor_at(x, y - 1) else { return self.virt };
        let mut a = m.work;
        let lines_up = |n: &Monitor| y > n.work.top && y <= n.work.bottom;
        if let Some(n) = self.beside(&m, -1).filter(lines_up) {
            a.left = n.work.left;
        }
        if let Some(n) = self.beside(&m, 1).filter(lines_up) {
            a.right = n.work.right;
        }
        // Stacked monitors: above or below, where the feet are over the other one.
        for n in &self.monitors {
            if same(&n.full, &m.full) || x <= n.work.left || x >= n.work.right {
                continue;
            }
            if (n.full.top - m.full.bottom).abs() <= 2 {
                a.bottom = n.work.bottom;
            } else if (n.full.bottom - m.full.top).abs() <= 2 {
                a.top = n.work.top;
            }
        }
        a
    }

    /// Puts the ledges of the pet's furniture in place of the ones it had.
    pub fn set_extra(&mut self, ledges: Vec<Surface>) {
        let old: Vec<usize> = self.extra.iter().map(|s| s.hwnd).collect();
        self.surfaces.retain(|s| !old.contains(&s.hwnd));
        self.extra = ledges;
        self.surfaces.extend(self.extra.iter().copied());
    }

    /// The bottom edge (floor) of whichever monitor spans `x`, at any height.
    pub fn floor_at(&self, x: f32) -> Option<Surface> {
        self.surfaces.iter().find(|s| s.hwnd == 0 && x >= s.left as f32 && x <= s.right as f32).copied()
    }

    pub fn monitor_at(&self, x: i32, y: i32) -> Option<Monitor> {
        self.monitors
            .iter()
            .find(|m| x >= m.full.left && x < m.full.right && y >= m.full.top && y < m.full.bottom)
            .or(self.monitors.first())
            .copied()
    }
}

/// Whether a fullscreen app (game, video...) is in front.
pub fn fullscreen_app_active(own: usize) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() || fg as usize == own || is_shell(fg) {
            return false;
        }
        // Maximized windows (even with an auto-hide taskbar) or windows with a title bar are not fullscreen.
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        if IsZoomed(fg) != 0 || style & WS_CAPTION == WS_CAPTION {
            return false;
        }
        let mut r = rect0();
        if GetWindowRect(fg, &mut r) == 0 {
            return false;
        }
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
            return false;
        }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }

    /// A main screen with its taskbar, and a taller one on its right without a taskbar.
    pub fn two_screens() -> World {
        World::with_monitors(vec![
            Monitor { full: r(0, 0, 1920, 1080), work: r(0, 0, 1920, 1040) },
            Monitor { full: r(1920, -200, 3840, 1080), work: r(1920, -200, 3840, 1080) },
        ])
    }

    #[test]
    fn the_shared_edge_is_no_wall_and_roaming_carries_on_over_it() {
        let w = two_screens();
        assert!(w.walls.iter().all(|x| x.x != 1920), "no wall where the screens meet");
        assert_eq!(w.walls.iter().filter(|x| x.hwnd == 0).count(), 2, "the outer edges stay walls");
        let a = w.roam_area(1800, 900);
        assert_eq!((a.left, a.right, a.bottom), (0, 3840, 1040), "{:?}", (a.left, a.top, a.right, a.bottom));
        let b = w.roam_area(2000, 900);
        assert_eq!((b.left, b.right, b.top, b.bottom), (0, 3840, -200, 1080));
        // Feet above the main screen's top: only the tall screen is open.
        assert_eq!(w.roam_area(2000, -100).left, 1920);
        assert_eq!(w.floor_at(2500.0).map(|s| s.y), Some(1080));
    }
}
