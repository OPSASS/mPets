use super::{contains, Found, Kind, MAX_TITLE};
use crate::win::RECT;

/// Height of a standard macOS title bar, in points.
const TITLE_PT: f32 = 28.0;

/// What a control is, from its Accessibility role and subrole.
fn kind_of(role: &str, subrole: &str) -> Option<Kind> {
    Some(match (role, subrole) {
        (_, "AXCloseButton") => Kind::CloseButton,
        (_, "AXZoomButton" | "AXFullScreenButton") => Kind::MaxButton,
        (_, "AXMinimizeButton") => Kind::MinButton,
        (_, "AXTabButton") | ("AXTab", _) => Kind::Tab,
        ("AXButton" | "AXPopUpButton" | "AXMenuButton", _) => Kind::Button,
        ("AXTextField" | "AXComboBox" | "AXSearchField", _) => Kind::Field,
        ("AXCheckBox" | "AXRadioButton", _) => Kind::Check,
        ("AXLink", _) => Kind::Link,
        ("AXMenuBarItem" | "AXMenuItem", _) => Kind::MenuItem,
        _ => return None,
    })
}

/// What Accessibility says is under screen point (x, y), when MPets is allowed to ask.
pub(super) fn object_at(x: i32, y: i32) -> Option<Found> {
    let hit = crate::win::element_at(x, y)?;
    let win = hit.window;
    let bar = (TITLE_PT * crate::win::system_scale()).round() as i32;
    if hit.role == "AXWindow" && y < win.top + bar {
        let (left, right) = (win.left, win.right);
        let (l, r) = if right - left <= MAX_TITLE { (left, right) } else { let l = (x - MAX_TITLE / 2).clamp(left, right - MAX_TITLE); (l, l + MAX_TITLE) };
        return Some(Found { kind: Kind::Title, rect: RECT { left: l, top: win.top, right: r, bottom: win.top + bar } });
    }
    let kind = kind_of(&hit.role, &hit.subrole)?;
    let rect = hit.rect;
    let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
    (contains(&rect, x, y) && (6..=420).contains(&w) && (6..=110).contains(&h)).then_some(Found { kind, rect })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_are_told_apart_by_role() {
        assert_eq!(kind_of("AXButton", "AXCloseButton"), Some(Kind::CloseButton));
        assert_eq!(kind_of("AXButton", "AXFullScreenButton"), Some(Kind::MaxButton));
        assert_eq!(kind_of("AXRadioButton", "AXTabButton"), Some(Kind::Tab));
        assert_eq!(kind_of("AXButton", ""), Some(Kind::Button));
        assert_eq!(kind_of("AXTextField", ""), Some(Kind::Field));
        assert_eq!(kind_of("AXGroup", ""), None);
    }
}
