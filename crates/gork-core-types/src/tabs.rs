use crate::layout::{ChromeLayout, SidebarMode, TabLayout, GORK_EMERALD_RGB};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

#[derive(Debug, Clone, PartialEq)]
pub struct Workspace {
    pub id: u64,
    pub name: String,
    pub color_rgb: (u8, u8, u8),
    pub tabs: Vec<Tab>,
    pub active: Option<TabId>,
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
    closed: Vec<Tab>,
    next_id: u64,
    next_workspace_id: u64,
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
            closed: Vec::new(),
            next_id: 1,
            next_workspace_id: 2,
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
        id
    }

    pub fn close_tab(&mut self, id: TabId) -> Option<Tab> {
        let index = self.tabs.iter().position(|t| t.id == id)?;
        let tab = self.tabs.remove(index);
        self.closed.push(tab.clone());
        if self.active == Some(id) {
            self.active = self
                .tabs
                .get(index)
                .or_else(|| self.tabs.get(index.saturating_sub(1)))
                .map(|t| t.id);
        }
        if self.tabs.is_empty() {
            self.open_tab("about:blank");
        }
        Some(tab)
    }

    pub fn reopen_closed(&mut self) -> Option<TabId> {
        let tab = self.closed.pop()?;
        let id = tab.id;
        self.tabs.push(tab);
        self.active = Some(id);
        Some(id)
    }

    pub fn activate(&mut self, id: TabId) -> bool {
        if self.tabs.iter().any(|t| t.id == id) {
            self.active = Some(id);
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
    }

    pub fn jump_to(&mut self, one_based: usize) {
        if one_based == 9 {
            if let Some(last) = self.tabs.last() {
                self.active = Some(last.id);
            }
            return;
        }
        if let Some(tab) = self.tabs.get(one_based.saturating_sub(1)) {
            self.active = Some(tab.id);
        }
    }

    pub fn toggle_tab_layout(&mut self) {
        self.chrome.tab_layout = self.chrome.tab_layout.toggle();
    }

    pub fn toggle_sidebar(&mut self) {
        self.chrome.sidebar = self.chrome.sidebar.toggle_hidden();
        if self.chrome.sidebar != SidebarMode::Hidden {
            self.chrome.compact_overlay = false;
        }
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
            return Some(id);
        }
        Some(self.open_tab(url))
    }

    fn stash_active_workspace(&mut self) {
        if let Some(ws) = self.workspaces.get_mut(self.active_workspace) {
            ws.tabs = self.tabs.clone();
            ws.active = self.active;
            ws.closed = self.closed.clone();
        }
    }

    fn load_workspace(&mut self, index: usize) {
        let Some(ws) = self.workspaces.get(index) else {
            return;
        };
        self.tabs = ws.tabs.clone();
        self.active = ws.active;
        self.closed = ws.closed.clone();
        self.active_workspace = index;
        if self.tabs.is_empty() {
            self.open_tab("about:blank");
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
}
