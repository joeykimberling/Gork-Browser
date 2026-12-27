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
    pub sleeping: bool,
    pub loading: bool,
    pub zoom: f64,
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
            sleeping: false,
            loading: false,
            zoom: 1.0,
        }
    }
}

/// Global pinned essential. Metadata only until the first click.
#[derive(Debug, Clone, PartialEq)]
pub struct Essential {
    pub url: String,
    pub title: String,
    pub favicon_png: Option<Vec<u8>>,
    pub loaded: bool,
}

impl Essential {
    pub fn unloaded(url: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            url: url.into(),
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
}

impl SplitPane {
    pub fn toggle(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// Two tabs shown side-by-side in the active workspace.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SplitPair {
    pub left_tab_id: TabId,
    pub right_tab_id: TabId,
    pub ratio: f32,
    pub focus: SplitPane,
}

impl SplitPair {
    pub fn new(left_tab_id: TabId, right_tab_id: TabId) -> Option<Self> {
        if left_tab_id == right_tab_id {
            return None;
        }
        Some(Self {
            left_tab_id,
            right_tab_id,
            ratio: SPLIT_RATIO_DEFAULT,
            focus: SplitPane::Left,
        })
    }

    pub fn contains(&self, id: TabId) -> bool {
        self.left_tab_id == id || self.right_tab_id == id
    }

    pub fn focused_tab(&self) -> TabId {
        match self.focus {
            SplitPane::Left => self.left_tab_id,
            SplitPane::Right => self.right_tab_id,
        }
    }

    pub fn pane_for(&self, id: TabId) -> Option<SplitPane> {
        if id == self.left_tab_id {
            Some(SplitPane::Left)
        } else if id == self.right_tab_id {
            Some(SplitPane::Right)
        } else {
            None
        }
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
}

impl GlancePreview {
    pub fn open(url: impl Into<String>) -> Self {
        let url = url.into();
        Self {
            title: url.clone(),
            url,
        }
    }

    /// Resolve a Glance target from an optional explicit URL or the current tab.
    /// Blank / `about:blank` tabs open Kagi.
    pub fn resolve_url(explicit: Option<&str>, current_tab_url: Option<&str>) -> String {
        if let Some(url) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
            return resolve_omnibar(url)
                .target_url()
                .unwrap_or("https://kagi.com")
                .to_string();
        }
        let current = current_tab_url.unwrap_or("").trim();
        if current.is_empty() || current == "about:blank" {
            "https://kagi.com".into()
        } else {
            current.to_string()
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
}

impl TabFolder {
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            collapsed: false,
            tab_ids: Vec::new(),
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
            color_rgb: GORK_EMERALD_RGB,
            tabs: Vec::new(),
            active: None,
            folders: Vec::new(),
            split: None,
            closed: Vec::new(),
        }
    }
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
    pub compact: CompactState,
    closed: Vec<Tab>,
    next_id: u64,
    next_workspace_id: u64,
    next_folder_id: u64,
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
            compact: CompactState::default(),
            closed: Vec::new(),
            next_id: 1,
            next_workspace_id: 2,
            next_folder_id: 1,
        };
        session.open_tab("about:blank");
        session
    }
}

impl BrowserSession {
    pub fn open_tab(&mut self, url: impl Into<String>) -> TabId {
        let id = TabId(self.next_id);
        self.next_id += 1;
        self.tabs.push(Tab::new(id, url));
        self.active = Some(id);
        self.sync_split_with_active();
        id
    }

    pub fn close_tab(&mut self, id: TabId) -> Option<Tab> {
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
            created.zoom = tab.zoom;
        }
        Some(new_id)
    }

    pub fn toggle_tab_pin(&mut self, id: TabId) {
        if let Some(tab) = self.tab_mut(id) {
            tab.pinned = !tab.pinned;
        }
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
        if self.essentials.len() >= 6 {
            return;
        }
        let Some(tab) = self.active_tab() else {
            return;
        };
        if self.essentials.iter().any(|e| e.url == tab.url) {
            return;
        }
        self.essentials
            .push(Essential::unloaded(tab.url.clone(), tab.title.clone()));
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
            if self.workspaces.len() == 1 && delta != 0 {
                self.add_workspace(format!("Workspace {}", self.workspaces.len() + 1));
            }
            return;
        }
        let len = self.workspaces.len() as isize;
        let next = (self.active_workspace as isize + delta).rem_euclid(len) as usize;
        self.switch_workspace(next);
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
            vec![split.left_tab_id, split.right_tab_id]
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
        if self.split.as_ref().is_some_and(|s| s.contains(id)) {
            self.split = None;
        }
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
        let left_ok = self.tabs.iter().any(|t| t.id == split.left_tab_id);
        let right_ok = self.tabs.iter().any(|t| t.id == split.right_tab_id);
        if !left_ok || !right_ok || split.left_tab_id == split.right_tab_id {
            self.split = None;
            return;
        }
        if let Some(split) = &mut self.split {
            split.set_ratio(split.ratio);
        }
        self.sync_split_with_active();
    }

    pub fn open_glance(&mut self, explicit_url: Option<&str>) {
        let current = self.active_tab().map(|t| t.url.as_str());
        let url = GlancePreview::resolve_url(explicit_url, current);
        self.glance = Some(GlancePreview::open(url));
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
        self.tabs.push(tab);
        self.active = Some(id);
        self.sync_split_with_active();
        Some(id)
    }

    pub fn create_folder(&mut self, name: impl Into<String>) -> u64 {
        let id = self.next_folder_id;
        self.next_folder_id += 1;
        self.folders.push(TabFolder::new(id, name));
        id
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
        let before = self.folders.len();
        self.folders.retain(|f| f.id != folder_id);
        self.folders.len() != before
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
        let live: Vec<TabId> = self.tabs.iter().map(|t| t.id).collect();
        for folder in &mut self.folders {
            folder.tab_ids.retain(|id| live.contains(id));
        }
        let max_id = self.folders.iter().map(|f| f.id).max().unwrap_or(0);
        if self.next_folder_id <= max_id {
            self.next_folder_id = max_id + 1;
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
