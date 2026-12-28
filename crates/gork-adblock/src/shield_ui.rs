use crate::mode::ShieldMode;

/// What a Shield toolbar click should do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldClickAction {
    Open,
    Cycle,
}

/// Opening the popover and cycling the site mode are distinct actions.
/// Cycle must close any existing popover before opening a replacement so the
/// two paths cannot recurse into each other.
pub fn shield_click_action(popover_open: bool) -> ShieldClickAction {
    if popover_open {
        ShieldClickAction::Cycle
    } else {
        ShieldClickAction::Open
    }
}

pub fn next_site_shield_mode(mode: ShieldMode) -> ShieldMode {
    match mode {
        ShieldMode::Off => ShieldMode::Standard,
        ShieldMode::Standard => ShieldMode::Aggressive,
        ShieldMode::Aggressive => ShieldMode::Off,
    }
}

/// Structural guard: cycling is a single step and never re-enters itself.
pub fn cycle_shield_once(already_cycling: bool, mode: ShieldMode) -> Option<ShieldMode> {
    if already_cycling {
        return None;
    }
    Some(next_site_shield_mode(mode))
}
