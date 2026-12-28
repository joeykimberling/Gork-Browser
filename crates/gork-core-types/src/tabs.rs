use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::compact::{CompactEvent, CompactState};
use crate::layout::{ChromeLayout, SidebarMode, TabLayout, GORK_EMERALD_RGB};
use crate::omnibar::resolve_omnibar;

/// Sentinel tab id used by Glance preview callbacks. Real tabs start at 1.
pub const GLANCE_CALLBACK_TAB_ID: u64 = 0;

pub const SPLIT_RATIO_MIN: f32 = 0.2;
pub const SPLIT_RATIO_MAX: f32 = 0.8;
pub const SPLIT_RATIO_DEFAULT: f32 = 0.5;
pub const SPLIT_RATIO_STEP: f32 = 0.05;
pub const FOLDER_DEPTH_CAP: usize = 6;
pub const ESSENTIALS_CAP: usize = 6;

/// Built-in workspace glyphs. No color, gradient, or theme picker.
pub const WORKSPACE_ICONS: &[&str] = &[
    "circle",
    "star",
    "home",
    "briefcase",
    "book",
    "code",
    "leaf",
    "bolt",
    "heart",
    "globe",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TabId(pub u64);

#[derive(Debug, Clone, PartialEq)]
pub struct Tab {
    pub id: TabId,
    pub url: String,
    pub title: String,
    pub favicon_png: Option<Vec<u8>>,
    pub scroll_x: f64,
    pub scroll_y: f64,
    pub pinned: bool,
    pub pinned_url: Option<String>,
    pub sleeping: bool,
    pub loading: bool,
    pub zoom: f64,
    pub container_id: String,
}

impl Tab {
    pub fn new(id: TabId, url: impl Into<String>) -> Self {
        let url = url.into();
        Self {
            title: url.clone(),
            url,
            id,
            favicon_png: None,
            scroll_x: 0.0,
            scroll_y: 0.0,
            pinned: false,
            pinned_url: None,
            sleeping: false,
            loading: false,
            zoom: 1.0,
            container_id: crate::containers::DEFAULT_CONTAINER_ID.to_string(),
        }
    }

    pub fn unloaded(&self) -> bool {
        self.sleeping
    }
}

/// Global pinned essential. Metadata only until the first click.
#[derive(Debug, Clone, PartialEq)]
pub struct Essential {
    pub id: u64,
    pub url: String,
    pub pinned_url: String,
    pub title: String,
    pub favicon_png: Option<Vec<u8>>,
    pub loaded: bool,
}

impl Essential {
    pub fn unloaded(url: impl Into<String>, title: impl Into<String>) -> Self {
        let url = url.into();
        Self {
            id: 0,
            pinned_url: url.clone(),
            url,
            title: title.into(),
            favicon_png: None,
            loaded: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SplitPane {
    #[default]
    Left,
    Right,
    Third,
    Fourth,
}

impl SplitPane {
    pub fn toggle(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
            Self::Third => Self::Fourth,
            Self::Fourth => Self::Left,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
            Self::Third => 2,
            Self::Fourth => 3,
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Left,
            1 => Self::Right,
            2 => Self::Third,
            _ => Self::Fourth,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SplitLayoutKind {
    #[default]
    Vertical,
    Horizontal,
    Grid,
}

impl SplitLayoutKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Vertical => "vertical",
            Self::Horizontal => "horizontal",
            Self::Grid => "grid",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "horizontal" => Self::Horizontal,
            "grid" => Self::Grid,
            _ => Self::Vertical,
        }
    }
}

/// One to four tabs shown in Split View in the active workspace.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SplitPair {
    pub left_tab_id: TabId,
    pub right_tab_id: TabId,
    #[serde(default)]
    pub extra_tab_ids: Vec<TabId>,
    pub ratio: f32,
    #[serde(default = "default_split_ratio")]
    pub ratio_y: f32,
    pub focus: SplitPane,
    #[serde(default)]
    pub layout: SplitLayoutKind,
}

fn default_split_ratio() -> f32 {
    SPLIT_RATIO_DEFAULT
}

impl SplitPair {
    pub fn new(left_tab_id: TabId, right_tab_id: TabId) -> Option<Self> {
        if left_tab_id == right_tab_id {
            return None;
        }
        Some(Self {
            left_tab_id,
            right_tab_id,
            extra_tab_ids: Vec::new(),
            ratio: SPLIT_RATIO_DEFAULT,
            ratio_y: SPLIT_RATIO_DEFAULT,
            focus: SplitPane::Left,
            layout: SplitLayoutKind::Vertical,
        })
    }

    pub fn pane_ids(&self) -> Vec<TabId> {
        let mut ids = vec![self.left_tab_id, self.right_tab_id];
        ids.extend(self.extra_tab_ids.iter().copied());
        ids
    }

    pub fn pane_count(&self) -> usize {
        self.pane_ids().len()
    }

    pub fn contains(&self, id: TabId) -> bool {
        self.pane_ids().contains(&id)
    }

    pub fn focused_tab(&self) -> TabId {
        self.pane_ids()
            .get(self.focus.index())
            .copied()
            .unwrap_or(self.left_tab_id)
    }

    pub fn pane_for(&self, id: TabId) -> Option<SplitPane> {
        self.pane_ids()
            .iter()
            .position(|pane| *pane == id)
            .map(SplitPane::from_index)
    }

    pub fn set_pane_id(&mut self, pane: SplitPane, id: TabId) {
        match pane {
            SplitPane::Left => self.left_tab_id = id,
            SplitPane::Right => self.right_tab_id = id,
            SplitPane::Third | SplitPane::Fourth => {
                let extra_index = pane.index() - 2;
                if extra_index < self.extra_tab_ids.len() {
                    self.extra_tab_ids[extra_index] = id;
                }
            }
        }
    }

    pub fn add_pane(&mut self, id: TabId) -> bool {
        if self.contains(id) || self.pane_count() >= 4 {
            return false;
        }
        self.extra_tab_ids.push(id);
        if self.pane_count() >= 3 {
            self.layout = SplitLayoutKind::Grid;
        }
        true
    }

    pub fn remove_pane(&mut self, id: TabId) -> bool {
        let mut ids = self.pane_ids();
        let Some(index) = ids.iter().position(|pane| *pane == id) else {
            return false;
        };
        ids.remove(index);
        if ids.len() < 2 {
            return false;
        }
        self.left_tab_id = ids[0];
        self.right_tab_id = ids[1];
        self.extra_tab_ids = ids.into_iter().skip(2).collect();
        if self.focus.index() >= self.pane_count() {
            self.focus = SplitPane::from_index(self.pane_count() - 1);
        }
        if self.pane_count() < 3 && self.layout == SplitLayoutKind::Grid {
            self.layout = SplitLayoutKind::Vertical;
        }
        true
    }

    pub fn swap_first_two(&mut self) {
        std::mem::swap(&mut self.left_tab_id, &mut self.right_tab_id);
        self.focus = match self.focus {
            SplitPane::Left => SplitPane::Right,
            SplitPane::Right => SplitPane::Left,
            other => other,
        };
    }

    pub fn clamp_ratio(ratio: f32) -> f32 {
        if !ratio.is_finite() {
            return SPLIT_RATIO_DEFAULT;
        }
        ratio.clamp(SPLIT_RATIO_MIN, SPLIT_RATIO_MAX)
    }

    pub fn set_ratio(&mut self, ratio: f32) {
        self.ratio = Self::clamp_ratio(ratio);
    }

    pub fn nudge_ratio(&mut self, delta: f32) {
        self.set_ratio(self.ratio + delta);
    }
}

/// Transient overlay preview. Never written to session JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlancePreview {
    pub url: String,
    pub title: String,
    pub container_id: String,
}

impl GlancePreview {
    pub fn open(url: impl Into<String>) -> Self {
        Self::open_in(url, crate::containers::DEFAULT_CONTAINER_ID)
    }

    pub fn open_in(url: impl Into<String>, container_id: &str) -> Self {
        let url = url.into();
        Self {
            title: url.clone(),
            url,
            container_id: crate::containers::sanitize_container_id(container_id)
                .unwrap_or_else(|| crate::containers::DEFAULT_CONTAINER_ID.to_string()),
        }
    }

    pub fn url_allowed(url: &str) -> bool {
        let lower = url.trim().to_ascii_lowercase();
        if lower.starts_with("javascript:")
            || lower.starts_with("file:")
            || lower.starts_with("data:")
            || lower.starts_with("about:")
        {
            return false;
        }
        lower.starts_with("https://") || lower.starts_with("http://")
    }

    /// Resolve a Glance target from an optional explicit URL or the current tab.
    /// Blank / `about:blank` tabs open Kagi.
    pub fn resolve_url(explicit: Option<&str>, current_tab_url: Option<&str>) -> String {
        if let Some(url) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
            let lower = url.to_ascii_lowercase();
            if lower.starts_with("javascript:")
                || lower.starts_with("file:")
                || lower.starts_with("data:")
            {
                return String::new();
            }
            let resolved = resolve_omnibar(url)
                .target_url()
                .unwrap_or("https://kagi.com")
                .to_string();
            return if Self::url_allowed(&resolved) {
                resolved
            } else {
                String::new()
            };
        }
        let current = current_tab_url.unwrap_or("").trim();
        if current.is_empty() || current == "about:blank" {
            "https://kagi.com".into()
        } else if Self::url_allowed(current) {
            current.to_string()
        } else {
            String::new()
        }
    }
}

/// Collapsible group of tabs inside a workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabFolder {
    pub id: u64,
    pub name: String,
    pub collapsed: bool,
    pub tab_ids: Vec<TabId>,
    #[serde(default)]
    pub parent_id: Option<u64>,
    #[serde(default)]
    pub child_folder_ids: Vec<u64>,
}

impl TabFolder {
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            collapsed: false,
            tab_ids: Vec::new(),
            parent_id: None,
            child_folder_ids: Vec::new(),
        }
    }

    pub fn contains(&self, id: TabId) -> bool {
        self.tab_ids.contains(&id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Workspace {
    pub id: u64,
    pub name: String,
    pub icon: String,
    pub color_rgb: (u8, u8, u8),
    pub tabs: Vec<Tab>,
    pub active: Option<TabId>,
    pub folders: Vec<TabFolder>,
    pub split: Option<SplitPair>,
    closed: Vec<Tab>,
}

impl Workspace {
    fn personal() -> Self {
        Self {
            id: 1,
            name: "Personal".into(),
            icon: "circle".into(),
            color_rgb: GORK_EMERALD_RGB,
            tabs: Vec::new(),
            active: None,
            folders: Vec::new(),
            split: None,
            closed: Vec::new(),
        }
    }

    pub fn restored(
        id: u64,
        name: String,
        icon: String,
        tabs: Vec<Tab>,
        active: Option<TabId>,
        folders: Vec<TabFolder>,
        split: Option<SplitPair>,
    ) -> Self {
        Self {
            id,
            name,
            icon,
            color_rgb: GORK_EMERALD_RGB,
            tabs,
            active,
            folders,
            split,
            closed: Vec::new(),
        }
    }
}

/// Drop target used by sidebar drag-and-drop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropTarget {
    Tab { id: TabId, after: bool },
    Folder { id: u64 },
    Pinned,
    Unpinned,
    Essential { index: usize },
    EssentialsZone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BrowserSession {
    pub tabs: Vec<Tab>,
    pub active: Option<TabId>,
    pub chrome: ChromeLayout,
    pub essentials: Vec<Essential>,
    pub workspaces: Vec<Workspace>,
    pub active_workspace: usize,
    pub folders: Vec<TabFolder>,
    pub split: Option<SplitPair>,
    pub glance: Option<GlancePreview>,
    pub media_tab: Option<TabId>,
    pub media_muted: bool,
    pub media_playing: bool,
    pub compact: CompactState,
    pub live_folders: crate::live_folders::LiveFolderStore,
    closed: Vec<Tab>,
    next_id: u64,
    next_workspace_id: u64,
    next_folder_id: u64,
    next_essential_id: u64,
}

impl Default for BrowserSession {
    fn default() -> Self {
        let mut session = Self {
            tabs: Vec::new(),
            active: None,
            chrome: ChromeLayout::default(),
            essentials: Vec::new(),
            workspaces: vec![Workspace::personal()],
            active_workspace: 0,
            folders: Vec::new(),
            split: None,
            glance: None,
            media_tab: None,
            media_muted: false,
            media_playing: false,
            compact: CompactState::default(),
            live_folders: crate::live_folders::LiveFolderStore::default(),
            closed: Vec::new(),
            next_id: 1,
            next_workspace_id: 2,
            next_folder_id: 1,
            next_essential_id: 1,
        };
        session.open_tab("about:blank");
        session
    }
}

impl BrowserSession {
    pub fn open_tab(&mut self, url: impl Into<String>) -> TabId {
        let container = self
            .active_tab()
            .map(|tab| tab.container_id.clone())
            .unwrap_or_else(|| crate::containers::DEFAULT_CONTAINER_ID.to_string());
        self.open_tab_in_container(url, &container)
    }

    pub fn open_tab_in_container(&mut self, url: impl Into<String>, container_id: &str) -> TabId {
        let id = TabId(self.next_id);
        self.next_id += 1;
        let mut tab = Tab::new(id, url);
        tab.container_id = crate::containers::sanitize_container_id(container_id)
            .unwrap_or_else(|| crate::containers::DEFAULT_CONTAINER_ID.to_string());
        self.tabs.push(tab);
        self.active = Some(id);
        self.sync_split_with_active();
        id
    }

    pub fn reopen_tab_in_container(&mut self, id: TabId, container_id: &str) -> Option<TabId> {
        let tab = self.tab(id)?.clone();
        Some(self.open_tab_in_container(tab.url, container_id))
    }

    pub fn close_tab(&mut self, id: TabId) -> Option<Tab> {
        if self.tab(id).is_some_and(|tab| tab.pinned) {
            self.unload_tab(id);
            return self.tab(id).cloned();
        }
        self.close_tab_force(id)
    }

    /// Destroy a tab even when it is pinned. Used by "Close Pinned Tab".
    pub fn close_tab_force(&mut self, id: TabId) -> Option<Tab> {
        let index = self.tabs.iter().position(|t| t.id == id)?;
        let tab = self.tabs.remove(index);
        self.closed.push(tab.clone());
        self.remove_tab_from_folders(id);
        self.unsplit_if_contains(id);
        if self.active == Some(id) {
            self.active = self
                .tabs
                .get(index)
                .or_else(|| self.tabs.get(index.saturating_sub(1)))
                .map(|t| t.id);
        }
        if self.tabs.is_empty() {
            self.open_tab("about:blank");
        } else {
            self.sync_split_with_active();
        }
        Some(tab)
    }

    pub fn reopen_closed(&mut self) -> Option<TabId> {
        let tab = self.closed.pop()?;
        let id = tab.id;
        self.tabs.push(tab);
        self.active = Some(id);
        self.sync_split_with_active();
        Some(id)
    }

    pub fn activate(&mut self, id: TabId) -> bool {
        if self.tabs.iter().any(|t| t.id == id) {
            self.active = Some(id);
            if let Some(tab) = self.tab_mut(id) {
                tab.sleeping = false;
            }
            self.sync_split_with_active();
            true
        } else {
            false
        }
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        let id = self.active?;
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        let id = self.active?;
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn tab(&self, id: TabId) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn tab_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    /// Update loading for one tab. Returns false when `id` is unknown.
    pub fn set_tab_loading(&mut self, id: TabId, loading: bool) -> bool {
        if let Some(tab) = self.tab_mut(id) {
            tab.loading = loading;
            true
        } else {
            false
        }
    }

    /// Apply a live engine URL to a tab. Returns `None` for unknown/closed ids.
    pub fn apply_tab_url(&mut self, id: TabId, url: &str) -> Option<LiveNavUpdate> {
        let is_active = self.active == Some(id);
        let tab = self.tab_mut(id)?;
        let previous = tab.url.clone();
        tab.url = url.to_string();
        Some(LiveNavUpdate {
            tab_found: true,
            is_active,
            origin_changed: https_origin_key(&previous) != https_origin_key(url),
        })
    }

    /// Apply a live engine title to a tab. Returns false for unknown/closed ids.
    pub fn apply_tab_title(&mut self, id: TabId, title: &str) -> bool {
        if title.is_empty() {
            return self.tab(id).is_some();
        }
        if let Some(tab) = self.tab_mut(id) {
            tab.title = title.to_string();
            true
        } else {
            false
        }
    }

    pub fn active_loading(&self) -> bool {
        self.active_tab().map(|tab| tab.loading).unwrap_or(false)
    }

    pub fn cycle(&mut self, delta: isize) {
        if self.tabs.is_empty() {
            return;
        }
        let current = self
            .active
            .and_then(|id| self.tabs.iter().position(|t| t.id == id))
            .unwrap_or(0);
        let len = self.tabs.len() as isize;
        let next = (current as isize + delta).rem_euclid(len) as usize;
        self.active = Some(self.tabs[next].id);
        self.sync_split_with_active();
    }

    pub fn jump_to(&mut self, one_based: usize) {
        if one_based == 9 {
            if let Some(last) = self.tabs.last() {
                self.active = Some(last.id);
            }
            self.sync_split_with_active();
            return;
        }
        if let Some(tab) = self.tabs.get(one_based.saturating_sub(1)) {
            self.active = Some(tab.id);
            self.sync_split_with_active();
        }
    }

    /// Reorder a tab. Moving a paired tab unsplits so views cannot be stranded.
    pub fn move_tab(&mut self, id: TabId, to_index: usize) -> bool {
        let Some(from) = self.tabs.iter().position(|t| t.id == id) else {
            return false;
        };
        self.unsplit_if_contains(id);
        let tab = self.tabs.remove(from);
        let dest = to_index.min(self.tabs.len());
        self.tabs.insert(dest, tab);
        true
    }

    pub fn toggle_tab_layout(&mut self) {
        self.chrome.tab_layout = self.chrome.tab_layout.toggle();
    }

    pub fn toggle_sidebar(&mut self) {
        self.toggle_compact_mode();
    }

    pub fn enable_compact_mode(&mut self) {
        self.enable_compact_mode_with_hover_suppress(false);
    }

    pub fn enable_compact_mode_with_hover_suppress(&mut self, suppress_hover: bool) {
        if self.compact.enabled {
            self.sync_compact_chrome();
            return;
        }
        let previous = if self.chrome.sidebar == SidebarMode::Hidden {
            SidebarMode::Expanded
        } else {
            self.chrome.sidebar
        };
        self.compact.enable(previous, suppress_hover);
        self.sync_compact_chrome();
    }

    pub fn disable_compact_mode(&mut self) {
        if !self.compact.enabled {
            return;
        }
        let previous = self.compact.disable();
        self.chrome.sidebar = previous;
        self.chrome.compact_overlay = false;
    }

    pub fn toggle_compact_mode(&mut self) {
        if self.compact.enabled {
            self.disable_compact_mode();
        } else {
            self.enable_compact_mode_with_hover_suppress(true);
        }
    }

    pub fn sync_compact_chrome(&mut self) {
        if self.compact.enabled {
            self.chrome.sidebar = SidebarMode::Hidden;
            self.chrome.compact_overlay = self.compact.sidebar_visible();
        }
    }

    pub fn toggle_compact_pin(&mut self) {
        if !self.compact.enabled {
            self.enable_compact_mode();
        }
        self.compact.handle(CompactEvent::TogglePin);
        self.sync_compact_chrome();
    }

    pub fn duplicate_tab(&mut self, id: TabId) -> Option<TabId> {
        let tab = self.tab(id)?.clone();
        let new_id = self.open_tab(tab.url);
        if let Some(created) = self.tab_mut(new_id) {
            created.title = tab.title;
            created.pinned = tab.pinned;
            created.pinned_url = tab.pinned_url.clone();
            created.zoom = tab.zoom;
            created.container_id = tab.container_id;
        }
        Some(new_id)
    }

    pub fn toggle_tab_pin(&mut self, id: TabId) {
        if self.tab(id).is_some_and(|tab| tab.pinned) {
            self.unpin_tab(id);
        } else {
            self.pin_tab(id);
        }
    }

    pub fn pin_tab(&mut self, id: TabId) -> bool {
        let Some(tab) = self.tab_mut(id) else {
            return false;
        };
        tab.pinned = true;
        if tab.pinned_url.as_deref().unwrap_or("").is_empty() {
            tab.pinned_url = Some(tab.url.clone());
        }
        self.remove_tab_from_folders(id);
        self.reorder_pinned_block();
        true
    }

    pub fn unpin_tab(&mut self, id: TabId) -> bool {
        let Some(tab) = self.tab_mut(id) else {
            return false;
        };
        tab.pinned = false;
        tab.pinned_url = None;
        self.reorder_pinned_block();
        true
    }

    pub fn reset_pinned_tab(&mut self, id: TabId) -> Option<String> {
        let tab = self.tab_mut(id)?;
        if !tab.pinned {
            return None;
        }
        let url = tab
            .pinned_url
            .clone()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| tab.url.clone());
        tab.url = url.clone();
        tab.sleeping = false;
        Some(url)
    }

    pub fn unload_tab(&mut self, id: TabId) -> bool {
        if self.active == Some(id) && self.visible_tab_ids().len() <= 1 {
            // Keep the focused tab awake so the viewport is never blank.
            if let Some(tab) = self.tab_mut(id) {
                if tab.pinned {
                    tab.sleeping = true;
                    return true;
                }
            }
        }
        if let Some(tab) = self.tab_mut(id) {
            tab.sleeping = true;
            tab.loading = false;
            true
        } else {
            false
        }
    }

    pub fn wake_tab(&mut self, id: TabId) -> bool {
        if let Some(tab) = self.tab_mut(id) {
            tab.sleeping = false;
            true
        } else {
            false
        }
    }

    pub fn unload_other_tabs(&mut self, keep: TabId) {
        let ids: Vec<TabId> = self
            .tabs
            .iter()
            .filter(|tab| tab.id != keep)
            .map(|tab| tab.id)
            .collect();
        for id in ids {
            self.unload_tab(id);
        }
    }

    fn reorder_pinned_block(&mut self) {
        let mut pinned = Vec::new();
        let mut rest = Vec::new();
        for tab in self.tabs.drain(..) {
            if tab.pinned {
                pinned.push(tab);
            } else {
                rest.push(tab);
            }
        }
        pinned.append(&mut rest);
        self.tabs = pinned;
    }

    pub fn set_tab_zoom(&mut self, id: TabId, zoom: f64) -> f64 {
        let clamped = clamp_zoom(zoom);
        if let Some(tab) = self.tab_mut(id) {
            tab.zoom = clamped;
        }
        clamped
    }

    pub fn nudge_tab_zoom(&mut self, id: TabId, delta: f64) -> f64 {
        let current = self.tab(id).map(|t| t.zoom).unwrap_or(1.0);
        self.set_tab_zoom(id, current + delta)
    }

    pub fn toggle_sidebar_rail(&mut self) {
        if self.chrome.sidebar == SidebarMode::Hidden {
            self.chrome.sidebar = SidebarMode::Expanded;
            self.chrome.compact_overlay = false;
            return;
        }
        self.chrome.sidebar = self.chrome.sidebar.toggle_rail();
    }

    pub fn set_tab_layout(&mut self, layout: TabLayout) {
        self.chrome.tab_layout = layout;
    }

    pub fn set_sidebar(&mut self, mode: SidebarMode) {
        self.chrome.sidebar = mode;
        if mode != SidebarMode::Hidden {
            self.chrome.compact_overlay = false;
        }
    }

    pub fn pin_active_to_essentials(&mut self) {
        let Some(id) = self.active else {
            return;
        };
        self.add_tab_to_essentials(id);
    }

    pub fn add_tab_to_essentials(&mut self, id: TabId) -> bool {
        if self.essentials.len() >= ESSENTIALS_CAP {
            return false;
        }
        let Some(tab) = self.tab(id) else {
            return false;
        };
        if self
            .essentials
            .iter()
            .any(|e| e.url == tab.url || e.pinned_url == tab.url)
        {
            return false;
        }
        let mut essential = Essential::unloaded(tab.url.clone(), tab.title.clone());
        essential.id = self.next_essential_id;
        self.next_essential_id += 1;
        self.essentials.push(essential);
        true
    }

    pub fn remove_essential(&mut self, index: usize) -> Option<Essential> {
        if index >= self.essentials.len() {
            return None;
        }
        Some(self.essentials.remove(index))
    }

    pub fn reorder_essential(&mut self, from: usize, to: usize) -> bool {
        if from >= self.essentials.len() {
            return false;
        }
        let item = self.essentials.remove(from);
        let dest = to.min(self.essentials.len());
        self.essentials.insert(dest, item);
        true
    }

    /// First click loads the essential into a workspace tab.
    pub fn activate_essential(&mut self, index: usize) -> Option<TabId> {
        let essential = self.essentials.get_mut(index)?;
        essential.loaded = true;
        let url = essential.url.clone();
        if let Some(existing) = self.tabs.iter().find(|t| t.url == url) {
            let id = existing.id;
            self.active = Some(id);
            self.sync_split_with_active();
            return Some(id);
        }
        Some(self.open_tab(url))
    }

    pub fn stash_for_persist(&mut self) {
        self.stash_active_workspace();
    }

    pub fn load_workspace_for_restore(&mut self, index: usize) {
        self.load_workspace(index);
    }

    fn stash_active_workspace(&mut self) {
        if let Some(ws) = self.workspaces.get_mut(self.active_workspace) {
            ws.tabs = self.tabs.clone();
            ws.active = self.active;
            ws.closed = self.closed.clone();
            ws.folders = self.folders.clone();
            ws.split = self.split.clone();
        }
    }

    fn load_workspace(&mut self, index: usize) {
        let Some(ws) = self.workspaces.get(index) else {
            return;
        };
        self.tabs = ws.tabs.clone();
        self.active = ws.active;
        self.closed = ws.closed.clone();
        self.folders = ws.folders.clone();
        self.split = ws.split.clone();
        self.active_workspace = index;
        self.glance = None;
        if self.tabs.is_empty() {
            self.open_tab("about:blank");
        } else {
            self.sanitize_split();
            self.sanitize_folders();
        }
    }

    pub fn add_workspace(&mut self, name: impl Into<String>) -> usize {
        self.stash_active_workspace();
        let id = self.next_workspace_id;
        self.next_workspace_id += 1;
        self.workspaces.push(Workspace {
            id,
            name: name.into(),
            icon: "circle".into(),
            color_rgb: GORK_EMERALD_RGB,
            tabs: Vec::new(),
            active: None,
            folders: Vec::new(),
            split: None,
            closed: Vec::new(),
        });
        let index = self.workspaces.len() - 1;
        self.load_workspace(index);
        index
    }

    pub fn switch_workspace(&mut self, index: usize) {
        if index >= self.workspaces.len() || index == self.active_workspace {
            return;
        }
        self.stash_active_workspace();
        self.load_workspace(index);
    }

    pub fn cycle_workspace(&mut self, delta: isize) {
        if self.workspaces.len() < 2 {
            return;
        }
        let len = self.workspaces.len() as isize;
        let next = (self.active_workspace as isize + delta).rem_euclid(len) as usize;
        self.switch_workspace(next);
    }

    pub fn switch_workspace_one_based(&mut self, one_based: usize) {
        if one_based == 0 {
            return;
        }
        let index = one_based - 1;
        if index < self.workspaces.len() {
            self.switch_workspace(index);
        }
    }

    pub fn rename_workspace(&mut self, index: usize, name: impl Into<String>) -> bool {
        let name = name.into();
        if name.trim().is_empty() {
            return false;
        }
        let Some(ws) = self.workspaces.get_mut(index) else {
            return false;
        };
        ws.name = name;
        true
    }

    pub fn set_workspace_icon(&mut self, index: usize, icon: impl Into<String>) -> bool {
        let icon = icon.into();
        if !WORKSPACE_ICONS.contains(&icon.as_str()) {
            return false;
        }
        let Some(ws) = self.workspaces.get_mut(index) else {
            return false;
        };
        ws.icon = icon;
        true
    }

    pub fn reorder_workspace(&mut self, from: usize, to: usize) -> bool {
        if from >= self.workspaces.len() || from == to {
            return false;
        }
        self.stash_active_workspace();
        let active_id = self
            .workspaces
            .get(self.active_workspace)
            .map(|ws| ws.id)
            .unwrap_or(1);
        let ws = self.workspaces.remove(from);
        let dest = to.min(self.workspaces.len());
        self.workspaces.insert(dest, ws);
        self.active_workspace = self
            .workspaces
            .iter()
            .position(|item| item.id == active_id)
            .unwrap_or(0);
        true
    }

    /// Delete a workspace. The last remaining workspace cannot be removed.
    pub fn delete_workspace(&mut self, index: usize) -> bool {
        if self.workspaces.len() <= 1 || index >= self.workspaces.len() {
            return false;
        }
        self.stash_active_workspace();
        let removing_active = index == self.active_workspace;
        self.workspaces.remove(index);
        if removing_active {
            let next = index.min(self.workspaces.len() - 1);
            self.load_workspace(next);
        } else if self.active_workspace > index {
            self.active_workspace -= 1;
        }
        true
    }

    pub fn workspace_icon(&self) -> &str {
        self.workspaces
            .get(self.active_workspace)
            .map(|w| w.icon.as_str())
            .unwrap_or("circle")
    }

    pub fn workspace_name(&self) -> &str {
        self.workspaces
            .get(self.active_workspace)
            .map(|w| w.name.as_str())
            .unwrap_or("Personal")
    }

    pub fn workspace_color(&self) -> (u8, u8, u8) {
        self.workspaces
            .get(self.active_workspace)
            .map(|w| w.color_rgb)
            .unwrap_or(GORK_EMERALD_RGB)
    }

    pub fn is_split(&self) -> bool {
        self.split.is_some()
    }

    pub fn visible_tab_ids(&self) -> Vec<TabId> {
        if let Some(split) = &self.split {
            split.pane_ids()
        } else {
            self.active.into_iter().collect()
        }
    }

    /// Pair the active tab with the next workspace tab, or open a blank right pane.
    pub fn toggle_split(&mut self) {
        if self.split.is_some() {
            self.unsplit();
            return;
        }
        let Some(active) = self.active else {
            return;
        };
        let partner = self
            .tabs
            .iter()
            .map(|t| t.id)
            .find(|id| *id != active)
            .unwrap_or_else(|| {
                let id = TabId(self.next_id);
                self.next_id += 1;
                self.tabs.push(Tab::new(id, "about:blank"));
                id
            });
        if let Some(mut pair) = SplitPair::new(active, partner) {
            pair.focus = SplitPane::Left;
            self.split = Some(pair);
            self.active = Some(active);
        }
    }

    pub fn unsplit(&mut self) {
        if let Some(split) = self.split.take() {
            self.active = Some(split.focused_tab());
        }
    }

    fn ensure_split_partner(&mut self, active: TabId) -> TabId {
        self.tabs
            .iter()
            .map(|t| t.id)
            .find(|id| *id != active)
            .unwrap_or_else(|| {
                let id = TabId(self.next_id);
                self.next_id += 1;
                self.tabs.push(Tab::new(id, "about:blank"));
                id
            })
    }

    fn open_split_layout(&mut self, layout: SplitLayoutKind, panes: usize) {
        let Some(active) = self.active else {
            return;
        };
        if self.split.is_none() {
            let partner = self.ensure_split_partner(active);
            if let Some(mut pair) = SplitPair::new(active, partner) {
                pair.focus = SplitPane::Left;
                self.split = Some(pair);
            }
        }
        while self.split.as_ref().is_some_and(|s| s.pane_count() < panes) {
            let used = self
                .split
                .as_ref()
                .map(|s| s.pane_ids())
                .unwrap_or_default();
            let next = self
                .tabs
                .iter()
                .map(|t| t.id)
                .find(|id| !used.contains(id))
                .unwrap_or_else(|| {
                    let id = TabId(self.next_id);
                    self.next_id += 1;
                    self.tabs.push(Tab::new(id, "about:blank"));
                    id
                });
            if let Some(split) = &mut self.split {
                if !split.add_pane(next) {
                    break;
                }
            }
        }
        if let Some(split) = &mut self.split {
            split.layout = layout;
            if layout != SplitLayoutKind::Grid {
                split.extra_tab_ids.clear();
            }
        }
        self.active = Some(active);
        self.sync_split_with_active();
    }

    pub fn split_vertical(&mut self) {
        self.open_split_layout(SplitLayoutKind::Vertical, 2);
    }

    pub fn split_horizontal(&mut self) {
        self.open_split_layout(SplitLayoutKind::Horizontal, 2);
    }

    pub fn split_grid(&mut self) {
        self.open_split_layout(SplitLayoutKind::Grid, 4);
    }

    pub fn split_with_tab(&mut self, id: TabId) {
        if self.tab(id).is_none() {
            return;
        }
        let Some(active) = self.active else {
            return;
        };
        if id == active {
            if self.split.is_none() {
                self.split_vertical();
            }
            return;
        }
        if let Some(split) = &mut self.split {
            if split.contains(id) {
                if let Some(pane) = split.pane_for(id) {
                    split.focus = pane;
                    self.active = Some(id);
                }
                return;
            }
            if split.add_pane(id) {
                split.focus = split.pane_for(id).unwrap_or(SplitPane::Left);
                self.active = Some(id);
                return;
            }
        }
        if let Some(mut pair) = SplitPair::new(active, id) {
            pair.focus = SplitPane::Right;
            self.split = Some(pair);
            self.active = Some(id);
        }
    }

    pub fn swap_split_panes(&mut self) {
        if let Some(split) = &mut self.split {
            split.swap_first_two();
            self.active = Some(split.focused_tab());
        }
    }

    pub fn set_split_ratio_y(&mut self, ratio: f32) {
        if let Some(split) = &mut self.split {
            split.ratio_y = SplitPair::clamp_ratio(ratio);
        }
    }

    pub fn set_split_ratio(&mut self, ratio: f32) {
        if let Some(split) = &mut self.split {
            split.set_ratio(ratio);
        }
    }

    pub fn nudge_split_ratio(&mut self, delta: f32) {
        if let Some(split) = &mut self.split {
            split.nudge_ratio(delta);
        }
    }

    pub fn focus_split_pane(&mut self, pane: SplitPane) -> bool {
        let Some(split) = self.split.as_mut() else {
            return false;
        };
        split.focus = pane;
        self.active = Some(split.focused_tab());
        true
    }

    pub fn focus_split_left(&mut self) -> bool {
        self.focus_split_pane(SplitPane::Left)
    }

    pub fn focus_split_right(&mut self) -> bool {
        self.focus_split_pane(SplitPane::Right)
    }

    fn unsplit_if_contains(&mut self, id: TabId) {
        let Some(split) = self.split.as_mut() else {
            return;
        };
        if !split.contains(id) {
            return;
        }
        if split.pane_count() > 2 && split.remove_pane(id) {
            self.active = Some(split.focused_tab());
            return;
        }
        self.split = None;
    }

    fn sync_split_with_active(&mut self) {
        let Some(active) = self.active else {
            self.split = None;
            return;
        };
        if let Some(split) = &mut self.split {
            if let Some(pane) = split.pane_for(active) {
                split.focus = pane;
            } else {
                self.split = None;
            }
        }
    }

    fn sanitize_split(&mut self) {
        let Some(split) = &self.split else {
            return;
        };
        let ids = split.pane_ids();
        let unique: HashSet<TabId> = ids.iter().copied().collect();
        let all_present = ids.iter().all(|id| self.tabs.iter().any(|t| t.id == *id));
        if ids.len() < 2 || unique.len() != ids.len() || !all_present {
            self.split = None;
            return;
        }
        if let Some(split) = &mut self.split {
            split.set_ratio(split.ratio);
            split.ratio_y = SplitPair::clamp_ratio(split.ratio_y);
            split.extra_tab_ids.truncate(2);
        }
        self.sync_split_with_active();
    }

    pub fn open_glance(&mut self, explicit_url: Option<&str>) {
        let current = self.active_tab().map(|t| t.url.as_str());
        let url = GlancePreview::resolve_url(explicit_url, current);
        if !GlancePreview::url_allowed(&url) {
            return;
        }
        let container = self
            .active_tab()
            .map(|tab| tab.container_id.clone())
            .unwrap_or_else(|| crate::containers::DEFAULT_CONTAINER_ID.to_string());
        self.glance = Some(GlancePreview::open_in(url, &container));
    }

    pub fn dismiss_glance(&mut self) -> Option<GlancePreview> {
        self.glance.take()
    }

    /// Promote Glance into a normal tab without implying a reload. The shell
    /// transfers the existing native view after this returns the new tab id.
    pub fn promote_glance_to_tab(&mut self) -> Option<TabId> {
        let glance = self.glance.take()?;
        let id = TabId(self.next_id);
        self.next_id += 1;
        let mut tab = Tab::new(id, glance.url);
        tab.title = glance.title;
        tab.container_id = glance.container_id;
        self.tabs.push(tab);
        self.active = Some(id);
        self.sync_split_with_active();
        Some(id)
    }

    pub fn create_folder(&mut self, name: impl Into<String>) -> u64 {
        self.create_folder_in(name, None).unwrap_or(0)
    }

    pub fn create_folder_in(
        &mut self,
        name: impl Into<String>,
        parent_id: Option<u64>,
    ) -> Option<u64> {
        if let Some(parent) = parent_id {
            if self.folder_depth(parent) + 1 >= FOLDER_DEPTH_CAP {
                return None;
            }
            if !self.folders.iter().any(|folder| folder.id == parent) {
                return None;
            }
        }
        let id = self.next_folder_id;
        self.next_folder_id += 1;
        let mut folder = TabFolder::new(id, name);
        folder.parent_id = parent_id;
        self.folders.push(folder);
        if let Some(parent) = parent_id {
            if let Some(folder) = self.folders.iter_mut().find(|item| item.id == parent) {
                folder.child_folder_ids.push(id);
            }
        }
        Some(id)
    }

    pub fn create_subfolder(&mut self, parent_id: u64, name: impl Into<String>) -> Option<u64> {
        self.create_folder_in(name, Some(parent_id))
    }

    pub fn rename_folder(&mut self, folder_id: u64, name: impl Into<String>) -> bool {
        let name = name.into();
        if name.trim().is_empty() {
            return false;
        }
        let Some(folder) = self.folders.iter_mut().find(|item| item.id == folder_id) else {
            return false;
        };
        folder.name = name;
        true
    }

    pub fn folder_depth(&self, folder_id: u64) -> usize {
        let mut depth: usize = 0;
        let mut current = Some(folder_id);
        let mut guard = 0;
        while let Some(id) = current {
            depth += 1;
            guard += 1;
            if guard > FOLDER_DEPTH_CAP + 2 {
                break;
            }
            current = self
                .folders
                .iter()
                .find(|folder| folder.id == id)
                .and_then(|folder| folder.parent_id);
        }
        depth.saturating_sub(1)
    }

    fn folder_is_descendant(&self, ancestor: u64, maybe_child: u64) -> bool {
        let mut current = Some(maybe_child);
        let mut guard = 0;
        while let Some(id) = current {
            if id == ancestor {
                return true;
            }
            guard += 1;
            if guard > FOLDER_DEPTH_CAP + 2 {
                break;
            }
            current = self
                .folders
                .iter()
                .find(|folder| folder.id == id)
                .and_then(|folder| folder.parent_id);
        }
        false
    }

    pub fn nest_folder(&mut self, folder_id: u64, parent_id: Option<u64>) -> bool {
        if Some(folder_id) == parent_id {
            return false;
        }
        if let Some(parent) = parent_id {
            if self.folder_is_descendant(folder_id, parent) {
                return false;
            }
            if self.folder_depth(parent) + 1 + self.subtree_height(folder_id) >= FOLDER_DEPTH_CAP {
                return false;
            }
        }
        let old_parent = self
            .folders
            .iter()
            .find(|folder| folder.id == folder_id)
            .and_then(|folder| folder.parent_id);
        if let Some(old) = old_parent {
            if let Some(folder) = self.folders.iter_mut().find(|item| item.id == old) {
                folder.child_folder_ids.retain(|id| *id != folder_id);
            }
        }
        if let Some(folder) = self.folders.iter_mut().find(|item| item.id == folder_id) {
            folder.parent_id = parent_id;
        } else {
            return false;
        }
        if let Some(parent) = parent_id {
            if let Some(folder) = self.folders.iter_mut().find(|item| item.id == parent) {
                if !folder.child_folder_ids.contains(&folder_id) {
                    folder.child_folder_ids.push(folder_id);
                }
            }
        }
        true
    }

    fn subtree_height(&self, folder_id: u64) -> usize {
        subtree_height_in(&self.folders, folder_id, &mut HashSet::new())
    }

    pub fn create_folder_from_active(&mut self) -> Option<u64> {
        let tab_id = self.active?;
        let name = self
            .active_tab()
            .map(|t| {
                if t.title.trim().is_empty() {
                    "Folder".to_string()
                } else {
                    t.title.clone()
                }
            })
            .unwrap_or_else(|| "Folder".into());
        let folder_id = self.create_folder(name);
        self.add_tab_to_folder(folder_id, tab_id);
        Some(folder_id)
    }

    pub fn add_tab_to_folder(&mut self, folder_id: u64, tab_id: TabId) -> bool {
        if !self.tabs.iter().any(|t| t.id == tab_id) {
            return false;
        }
        if !self.folders.iter().any(|f| f.id == folder_id) {
            return false;
        }
        self.remove_tab_from_folders(tab_id);
        if let Some(folder) = self.folders.iter_mut().find(|f| f.id == folder_id) {
            folder.tab_ids.push(tab_id);
            true
        } else {
            false
        }
    }

    pub fn remove_tab_from_folder(&mut self, folder_id: u64, tab_id: TabId) -> bool {
        let Some(folder) = self.folders.iter_mut().find(|f| f.id == folder_id) else {
            return false;
        };
        let before = folder.tab_ids.len();
        folder.tab_ids.retain(|id| *id != tab_id);
        folder.tab_ids.len() != before
    }

    pub fn toggle_folder_collapsed(&mut self, folder_id: u64) -> bool {
        let Some(folder) = self.folders.iter_mut().find(|f| f.id == folder_id) else {
            return false;
        };
        folder.collapsed = !folder.collapsed;
        true
    }

    /// Delete a folder and ungroup its tabs. Tabs stay open.
    pub fn delete_folder(&mut self, folder_id: u64) -> bool {
        self.delete_folder_with(folder_id, false)
    }

    pub fn delete_folder_with(&mut self, folder_id: u64, close_children: bool) -> bool {
        let Some(folder) = self
            .folders
            .iter()
            .find(|item| item.id == folder_id)
            .cloned()
        else {
            return false;
        };
        if close_children {
            for tab_id in folder.tab_ids.clone() {
                self.close_tab_force(tab_id);
            }
            for child in folder.child_folder_ids.clone() {
                self.delete_folder_with(child, true);
            }
        } else {
            for child in folder.child_folder_ids.clone() {
                self.nest_folder(child, folder.parent_id);
            }
            if let Some(parent) = folder.parent_id {
                if let Some(parent_folder) = self.folders.iter_mut().find(|item| item.id == parent)
                {
                    for tab_id in &folder.tab_ids {
                        if !parent_folder.tab_ids.contains(tab_id) {
                            parent_folder.tab_ids.push(*tab_id);
                        }
                    }
                }
            }
        }
        if let Some(parent) = folder.parent_id {
            if let Some(parent_folder) = self.folders.iter_mut().find(|item| item.id == parent) {
                parent_folder.child_folder_ids.retain(|id| *id != folder_id);
            }
        }
        let before = self.folders.len();
        self.folders.retain(|f| f.id != folder_id);
        self.folders.len() != before
    }

    pub fn apply_drop(&mut self, tab_id: TabId, target: DropTarget) -> bool {
        match target {
            DropTarget::Tab { id, after } => {
                if tab_id == id {
                    return false;
                }
                let Some(dest) = self.tabs.iter().position(|tab| tab.id == id) else {
                    return false;
                };
                let index = if after { dest + 1 } else { dest };
                if let Some(folder) = self.folder_for_tab(id).map(|folder| folder.id) {
                    self.add_tab_to_folder(folder, tab_id);
                } else {
                    self.remove_tab_from_folders(tab_id);
                }
                if self.tab(id).is_some_and(|tab| tab.pinned) {
                    self.pin_tab(tab_id);
                } else if self.tab(tab_id).is_some_and(|tab| tab.pinned) {
                    self.unpin_tab(tab_id);
                }
                self.move_tab(tab_id, index)
            }
            DropTarget::Folder { id } => self.add_tab_to_folder(id, tab_id),
            DropTarget::Pinned => self.pin_tab(tab_id),
            DropTarget::Unpinned => {
                self.remove_tab_from_folders(tab_id);
                self.unpin_tab(tab_id)
            }
            DropTarget::Essential { index } => {
                let added = self.add_tab_to_essentials(tab_id);
                if let Some(from) = self.essentials.iter().position(|item| {
                    self.tab(tab_id)
                        .is_some_and(|tab| item.url == tab.url || item.pinned_url == tab.url)
                }) {
                    self.reorder_essential(from, index);
                }
                added
            }
            DropTarget::EssentialsZone => self.add_tab_to_essentials(tab_id),
        }
    }

    pub fn apply_essential_drop_to_tabs(&mut self, index: usize) -> Option<TabId> {
        let essential = self.remove_essential(index)?;
        Some(self.open_tab(essential.pinned_url))
    }

    pub fn folder_for_tab(&self, tab_id: TabId) -> Option<&TabFolder> {
        self.folders.iter().find(|f| f.contains(tab_id))
    }

    fn remove_tab_from_folders(&mut self, tab_id: TabId) {
        for folder in &mut self.folders {
            folder.tab_ids.retain(|id| *id != tab_id);
        }
    }

    fn sanitize_folders(&mut self) {
        self.stash_active_workspace();
        remint_colliding_ids(self);
        for workspace in &mut self.workspaces {
            sanitize_folder_list(&mut workspace.folders, &workspace.tabs);
        }
        sanitize_essentials(&mut self.essentials, &mut self.next_essential_id);
        self.recompute_next_ids();
        if let Some(workspace) = self.workspaces.get(self.active_workspace) {
            self.tabs = workspace.tabs.clone();
            self.active = workspace.active;
            self.folders = workspace.folders.clone();
            self.split = workspace.split.clone();
        }
    }

    fn recompute_next_ids(&mut self) {
        let mut max_tab = 0u64;
        let mut max_folder = 0u64;
        let mut max_workspace = 0u64;
        for workspace in &self.workspaces {
            max_workspace = max_workspace.max(workspace.id);
            for tab in &workspace.tabs {
                max_tab = max_tab.max(tab.id.0);
            }
            for folder in &workspace.folders {
                max_folder = max_folder.max(folder.id);
            }
        }
        for tab in &self.tabs {
            max_tab = max_tab.max(tab.id.0);
        }
        for folder in &self.folders {
            max_folder = max_folder.max(folder.id);
        }
        let max_essential = self.essentials.iter().map(|e| e.id).max().unwrap_or(0);
        self.next_id = self.next_id.max(max_tab + 1).max(1);
        self.next_folder_id = self.next_folder_id.max(max_folder + 1).max(1);
        self.next_workspace_id = self.next_workspace_id.max(max_workspace + 1).max(2);
        self.next_essential_id = self.next_essential_id.max(max_essential + 1).max(1);
    }

    pub fn restore_ids(&mut self, next_id: u64, next_workspace_id: u64, next_folder_id: u64) {
        self.next_id = next_id.max(self.next_id);
        self.next_workspace_id = next_workspace_id.max(self.next_workspace_id);
        self.next_folder_id = next_folder_id.max(self.next_folder_id);
        self.sanitize_folders();
    }

    pub fn replace_from_restore(&mut self, restored: BrowserSession) {
        *self = restored;
        self.sanitize_folders();
        if self.tabs.is_empty() {
            self.open_tab("about:blank");
        }
    }

    pub fn restore_folders(&mut self, folders: Vec<TabFolder>) {
        self.folders = folders;
        self.sanitize_folders();
    }

    pub fn restore_split(&mut self, split: Option<SplitPair>) {
        self.split = split;
        self.sanitize_split();
    }
}

/// Result of applying a live engine URL/title callback to session state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveNavUpdate {
    pub tab_found: bool,
    pub is_active: bool,
    pub origin_changed: bool,
}

/// True when the address bar should follow the active tab URL.
pub fn should_sync_omnibar(omnibar_focused: bool, omnibar_modal_open: bool) -> bool {
    !omnibar_focused && !omnibar_modal_open
}

fn https_origin_key(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://")?;
    let authority_end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    let authority = rest.get(..authority_end)?;
    if authority.is_empty() {
        return None;
    }
    let host_port = authority
        .rsplit_once('@')
        .map(|(_, host)| host)
        .unwrap_or(authority);
    let (host, port) = if let Some(stripped) = host_port.strip_prefix('[') {
        let end = stripped.find(']')?;
        let host = &stripped[..end];
        let port = stripped
            .get(end + 1..)
            .and_then(|tail| tail.strip_prefix(':'))
            .unwrap_or("443");
        (host.to_string(), port.to_string())
    } else if let Some((host, port)) = host_port.rsplit_once(':') {
        if host.contains(':') {
            (host_port.to_string(), "443".to_string())
        } else {
            (host.to_string(), port.to_string())
        }
    } else {
        (host_port.to_string(), "443".to_string())
    };
    if host.is_empty() {
        return None;
    }
    let port = if port.is_empty() {
        "443"
    } else {
        port.as_str()
    };
    Some(format!("{host}:{port}"))
}

pub const ZOOM_MIN: f64 = 0.5;
pub const ZOOM_MAX: f64 = 3.0;
pub const ZOOM_STEP: f64 = 0.1;

pub fn clamp_zoom(zoom: f64) -> f64 {
    if !zoom.is_finite() {
        return 1.0;
    }
    ((zoom * 10.0).round() / 10.0).clamp(ZOOM_MIN, ZOOM_MAX)
}

fn subtree_height_in(folders: &[TabFolder], folder_id: u64, visiting: &mut HashSet<u64>) -> usize {
    if !visiting.insert(folder_id) {
        return 0;
    }
    let Some(folder) = folders.iter().find(|item| item.id == folder_id) else {
        visiting.remove(&folder_id);
        return 0;
    };
    let height = folder
        .child_folder_ids
        .iter()
        .map(|child| 1 + subtree_height_in(folders, *child, visiting))
        .max()
        .unwrap_or(0);
    visiting.remove(&folder_id);
    height
}

fn sanitize_essentials(essentials: &mut [Essential], next_essential_id: &mut u64) {
    let mut seen = HashSet::new();
    for (index, essential) in essentials.iter_mut().enumerate() {
        if essential.id == 0 || !seen.insert(essential.id) {
            essential.id = (*next_essential_id).max((index as u64) + 1);
            while !seen.insert(essential.id) {
                essential.id += 1;
            }
            *next_essential_id = essential.id + 1;
        }
        if essential.pinned_url.is_empty() {
            essential.pinned_url = essential.url.clone();
        }
    }
}

fn sanitize_folder_list(folders: &mut [TabFolder], tabs: &[Tab]) {
    let live: HashSet<TabId> = tabs.iter().map(|tab| tab.id).collect();
    let folder_ids: HashSet<u64> = folders.iter().map(|folder| folder.id).collect();
    for folder in folders.iter_mut() {
        folder.tab_ids.retain(|id| live.contains(id));
        if folder
            .parent_id
            .is_some_and(|parent| !folder_ids.contains(&parent) || parent == folder.id)
        {
            folder.parent_id = None;
        }
    }
    let parent_of: HashMap<u64, Option<u64>> = folders
        .iter()
        .map(|folder| (folder.id, folder.parent_id))
        .collect();
    for folder in folders.iter_mut() {
        let mut seen = HashSet::new();
        seen.insert(folder.id);
        let mut current = folder.parent_id;
        let mut depth = 0usize;
        while let Some(id) = current {
            if !seen.insert(id) || depth + 1 >= FOLDER_DEPTH_CAP {
                folder.parent_id = None;
                break;
            }
            depth += 1;
            current = parent_of.get(&id).copied().flatten();
        }
    }
    let parents: HashMap<u64, Option<u64>> = folders
        .iter()
        .map(|folder| (folder.id, folder.parent_id))
        .collect();
    for folder in folders.iter_mut() {
        folder.child_folder_ids = parents
            .iter()
            .filter_map(|(id, parent)| {
                if *parent == Some(folder.id) {
                    Some(*id)
                } else {
                    None
                }
            })
            .collect();
        folder.child_folder_ids.sort_unstable();
    }
}

fn remint_colliding_ids(session: &mut BrowserSession) {
    let mut seen_workspaces = HashSet::new();
    let mut next_workspace = session
        .workspaces
        .iter()
        .map(|workspace| workspace.id)
        .max()
        .unwrap_or(1)
        + 1;
    for workspace in &mut session.workspaces {
        if workspace.id == 0 || !seen_workspaces.insert(workspace.id) {
            workspace.id = next_workspace;
            next_workspace += 1;
            seen_workspaces.insert(workspace.id);
        }
    }

    let mut seen_tabs = HashSet::new();
    let mut next_tab = session
        .workspaces
        .iter()
        .flat_map(|workspace| workspace.tabs.iter().map(|tab| tab.id.0))
        .max()
        .unwrap_or(0)
        + 1;
    for workspace in &mut session.workspaces {
        let mut remap = HashMap::new();
        for tab in &mut workspace.tabs {
            if tab.id.0 == 0 || !seen_tabs.insert(tab.id) {
                let new_id = TabId(next_tab);
                next_tab += 1;
                remap.insert(tab.id, new_id);
                tab.id = new_id;
                seen_tabs.insert(new_id);
            }
        }
        if !remap.is_empty() {
            if let Some(active) = workspace.active {
                if let Some(mapped) = remap.get(&active) {
                    workspace.active = Some(*mapped);
                }
            }
            if let Some(split) = workspace.split.as_mut() {
                if let Some(mapped) = remap.get(&split.left_tab_id) {
                    split.left_tab_id = *mapped;
                }
                if let Some(mapped) = remap.get(&split.right_tab_id) {
                    split.right_tab_id = *mapped;
                }
            }
            for folder in &mut workspace.folders {
                for tab_id in &mut folder.tab_ids {
                    if let Some(mapped) = remap.get(tab_id) {
                        *tab_id = *mapped;
                    }
                }
            }
        }
    }

    let mut seen_folders = HashSet::new();
    let mut next_folder = session
        .workspaces
        .iter()
        .flat_map(|workspace| workspace.folders.iter().map(|folder| folder.id))
        .max()
        .unwrap_or(0)
        + 1;
    for workspace in &mut session.workspaces {
        let mut remap = HashMap::new();
        for folder in &mut workspace.folders {
            if folder.id == 0 || !seen_folders.insert(folder.id) {
                let new_id = next_folder;
                next_folder += 1;
                remap.insert(folder.id, new_id);
                folder.id = new_id;
                seen_folders.insert(new_id);
            }
        }
        if remap.is_empty() {
            continue;
        }
        for folder in &mut workspace.folders {
            if let Some(parent) = folder.parent_id {
                if let Some(mapped) = remap.get(&parent) {
                    folder.parent_id = Some(*mapped);
                }
            }
            for child in &mut folder.child_folder_ids {
                if let Some(mapped) = remap.get(child) {
                    *child = *mapped;
                }
            }
        }
    }
}
