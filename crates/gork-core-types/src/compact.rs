//! Platform-independent Zen Compact Mode state machine.
//!
//! Visibility is the union of active holds. Hover reveal never reflows the
//! WebKit viewport: the webpage stays at the 4 DIP bezel while the sidebar
//! floats above it.

use std::collections::BTreeSet;

use crate::layout::SidebarMode;

pub const COMPACT_EDGE_ZONE_DEFAULT_DIP: i32 = 4;
pub const COMPACT_EDGE_ZONE_MIN_DIP: i32 = 2;
pub const COMPACT_EDGE_ZONE_MAX_DIP: i32 = 8;
pub const COMPACT_HIDE_GRACE_MS: u64 = 150;
pub const COMPACT_SIDEBAR_EXIT_KEEP_DIP: i32 = 200;
pub const COMPACT_REVEAL_ANIM_MS: u64 = 250;
pub const COMPACT_HIDE_ANIM_MS: u64 = 150;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompactReveal {
    #[default]
    Hidden,
    Revealing,
    Visible,
    HidePending,
    Hiding,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CompactHolds {
    pub pointer: bool,
    pub manual_pin: bool,
    pub address_editing: bool,
    pub popups: BTreeSet<String>,
    pub tab_drag: bool,
    pub tab_rename: bool,
    pub empty_workspace: bool,
    pub keyboard_focus: bool,
    pub flash: bool,
}

impl CompactHolds {
    pub fn any(&self) -> bool {
        self.pointer
            || self.manual_pin
            || self.address_editing
            || !self.popups.is_empty()
            || self.tab_drag
            || self.tab_rename
            || self.empty_workspace
            || self.keyboard_focus
            || self.flash
    }

    pub fn insert_popup(&mut self, id: impl Into<String>) {
        self.popups.insert(id.into());
    }

    pub fn remove_popup(&mut self, id: &str) -> bool {
        self.popups.remove(id)
    }

    pub fn has_popup(&self, id: &str) -> bool {
        self.popups.contains(id)
    }

    pub fn topmost_popup(&self) -> Option<&str> {
        self.popups.iter().next_back().map(String::as_str)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompactEvent {
    PointerMoved {
        x_dip: i32,
        y_dip: i32,
        now_ms: u64,
        foreground: bool,
        over_gork: bool,
    },
    Tick {
        now_ms: u64,
    },
    HoldPopup(String),
    ReleasePopup(String),
    TogglePin,
    KeyboardPin,
    AddressEditing(bool),
    TabRename(bool),
    TabDrag(bool),
    EmptyWorkspace(bool),
    Flash(bool),
    Escape,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CompactEscape {
    pub closed_popup: Option<String>,
    pub dismissed_keyboard_pin: bool,
    pub return_focus_to_page: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactState {
    pub enabled: bool,
    pub hide_sidebar: bool,
    pub hide_top_toolbar: bool,
    pub previous_sidebar: SidebarMode,
    pub reveal: CompactReveal,
    pub holds: CompactHolds,
    pub suppress_initial_hover: bool,
    pub edge_zone_dip: i32,
    pub hide_deadline_ms: Option<u64>,
    pub webkit_resize_calls: u32,
}

impl Default for CompactState {
    fn default() -> Self {
        Self {
            enabled: false,
            hide_sidebar: true,
            hide_top_toolbar: true,
            previous_sidebar: SidebarMode::Expanded,
            reveal: CompactReveal::Hidden,
            holds: CompactHolds::default(),
            suppress_initial_hover: false,
            edge_zone_dip: COMPACT_EDGE_ZONE_DEFAULT_DIP,
            hide_deadline_ms: None,
            webkit_resize_calls: 0,
        }
    }
}

impl CompactState {
    pub fn enabled_from(previous: SidebarMode) -> Self {
        let mut state = Self::default();
        state.enable(previous, false);
        state
    }

    pub fn set_edge_zone_dip(&mut self, dip: i32) {
        self.edge_zone_dip = dip.clamp(COMPACT_EDGE_ZONE_MIN_DIP, COMPACT_EDGE_ZONE_MAX_DIP);
    }

    pub fn enable(&mut self, previous: SidebarMode, suppress_hover: bool) {
        self.enabled = true;
        self.previous_sidebar = previous;
        self.hide_sidebar = true;
        self.reveal = CompactReveal::Hidden;
        self.holds = CompactHolds::default();
        self.hide_deadline_ms = None;
        self.suppress_initial_hover = suppress_hover;
    }

    pub fn disable(&mut self) -> SidebarMode {
        let previous = self.previous_sidebar;
        *self = Self {
            previous_sidebar: previous,
            edge_zone_dip: self.edge_zone_dip,
            hide_sidebar: self.hide_sidebar,
            hide_top_toolbar: self.hide_top_toolbar,
            ..Self::default()
        };
        previous
    }

    pub fn sidebar_visible(&self) -> bool {
        self.enabled
            && matches!(
                self.reveal,
                CompactReveal::Revealing
                    | CompactReveal::Visible
                    | CompactReveal::HidePending
                    | CompactReveal::Hiding
            )
    }

    pub fn handle(&mut self, event: CompactEvent) -> CompactEscape {
        if !self.enabled && !matches!(event, CompactEvent::Tick { .. }) {
            // Allow enable() to be driven separately; pointer events while
            // disabled are ignored.
            if !matches!(
                event,
                CompactEvent::PointerMoved { .. } | CompactEvent::Tick { .. }
            ) {
                return CompactEscape::default();
            }
        }
        match event {
            CompactEvent::PointerMoved {
                x_dip,
                now_ms,
                foreground,
                over_gork,
                ..
            } => {
                self.on_pointer(x_dip, now_ms, foreground, over_gork);
                CompactEscape::default()
            }
            CompactEvent::Tick { now_ms } => {
                self.on_tick(now_ms);
                CompactEscape::default()
            }
            CompactEvent::HoldPopup(id) => {
                self.holds.insert_popup(id);
                self.reveal_now();
                CompactEscape::default()
            }
            CompactEvent::ReleasePopup(id) => {
                self.holds.remove_popup(&id);
                self.maybe_hide(0);
                CompactEscape::default()
            }
            CompactEvent::TogglePin => {
                self.holds.manual_pin = !self.holds.manual_pin;
                if self.holds.manual_pin {
                    self.reveal_now();
                } else {
                    self.maybe_hide(0);
                }
                CompactEscape::default()
            }
            CompactEvent::KeyboardPin => {
                self.holds.keyboard_focus = true;
                self.holds.manual_pin = true;
                self.reveal_now();
                CompactEscape::default()
            }
            CompactEvent::AddressEditing(on) => {
                self.holds.address_editing = on;
                if on {
                    self.reveal_now();
                } else {
                    self.maybe_hide(0);
                }
                CompactEscape::default()
            }
            CompactEvent::TabRename(on) => {
                self.holds.tab_rename = on;
                if on {
                    self.reveal_now();
                } else {
                    self.maybe_hide(0);
                }
                CompactEscape::default()
            }
            CompactEvent::TabDrag(on) => {
                self.holds.tab_drag = on;
                if on {
                    self.reveal_now();
                } else {
                    self.maybe_hide(0);
                }
                CompactEscape::default()
            }
            CompactEvent::EmptyWorkspace(on) => {
                self.holds.empty_workspace = on;
                if on {
                    self.reveal_now();
                } else {
                    self.maybe_hide(0);
                }
                CompactEscape::default()
            }
            CompactEvent::Flash(on) => {
                self.holds.flash = on;
                if on {
                    self.reveal_now();
                } else {
                    self.maybe_hide(0);
                }
                CompactEscape::default()
            }
            CompactEvent::Escape => self.on_escape(),
        }
    }

    fn on_pointer(&mut self, x_dip: i32, now_ms: u64, foreground: bool, over_gork: bool) {
        if !self.enabled {
            return;
        }
        if !foreground {
            self.holds.pointer = false;
            self.maybe_hide(now_ms);
            return;
        }
        let in_edge = over_gork && (0..=self.edge_zone_dip).contains(&x_dip);
        let over_sidebar = over_gork && (0..=crate::layout::SIDEBAR_MAX_DIP).contains(&x_dip);
        let sidebar_side_keep = foreground && (-COMPACT_SIDEBAR_EXIT_KEEP_DIP..0).contains(&x_dip);

        if self.suppress_initial_hover {
            if in_edge {
                self.holds.pointer = false;
                return;
            }
            self.suppress_initial_hover = false;
        }

        if in_edge || (self.sidebar_visible() && over_sidebar) || sidebar_side_keep {
            self.holds.pointer = true;
            self.reveal_now();
            return;
        }

        self.holds.pointer = false;
        self.maybe_hide(now_ms);
    }

    fn on_tick(&mut self, now_ms: u64) {
        if !self.enabled {
            return;
        }
        if self.holds.any() {
            if self.reveal == CompactReveal::HidePending {
                self.reveal_now();
            }
            return;
        }
        if self.reveal == CompactReveal::HidePending {
            let deadline = *self
                .hide_deadline_ms
                .get_or_insert(now_ms.saturating_add(COMPACT_HIDE_GRACE_MS));
            if now_ms >= deadline {
                self.reveal = CompactReveal::Hidden;
                self.hide_deadline_ms = None;
            }
        }
    }

    fn reveal_now(&mut self) {
        self.reveal = CompactReveal::Visible;
        self.hide_deadline_ms = None;
    }

    fn maybe_hide(&mut self, now_ms: u64) {
        if self.holds.any() {
            self.reveal_now();
            return;
        }
        if matches!(
            self.reveal,
            CompactReveal::Visible | CompactReveal::Revealing | CompactReveal::HidePending
        ) {
            self.reveal = CompactReveal::HidePending;
            if now_ms > 0 && self.hide_deadline_ms.is_none() {
                self.hide_deadline_ms = Some(now_ms.saturating_add(COMPACT_HIDE_GRACE_MS));
            }
        }
    }

    fn on_escape(&mut self) -> CompactEscape {
        if let Some(id) = self.holds.topmost_popup().map(str::to_string) {
            self.holds.remove_popup(&id);
            self.maybe_hide(0);
            return CompactEscape {
                closed_popup: Some(id),
                dismissed_keyboard_pin: false,
                return_focus_to_page: false,
            };
        }
        if self.holds.keyboard_focus || self.holds.manual_pin {
            self.holds.keyboard_focus = false;
            self.holds.manual_pin = false;
            self.maybe_hide(0);
            return CompactEscape {
                closed_popup: None,
                dismissed_keyboard_pin: true,
                return_focus_to_page: true,
            };
        }
        CompactEscape::default()
    }
}

pub fn clamp_edge_zone_dip(dip: i32) -> i32 {
    dip.clamp(COMPACT_EDGE_ZONE_MIN_DIP, COMPACT_EDGE_ZONE_MAX_DIP)
}
