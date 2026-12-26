use crate::layout::{ChromeLayout, SidebarMode, TabLayout};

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

#[derive(Debug, Clone, PartialEq)]
pub struct BrowserSession {
    pub tabs: Vec<Tab>,
    pub active: Option<TabId>,
    pub chrome: ChromeLayout,
    closed: Vec<Tab>,
    next_id: u64,
}

impl Default for BrowserSession {
    fn default() -> Self {
        let mut session = Self {
            tabs: Vec::new(),
            active: None,
            chrome: ChromeLayout::default(),
            closed: Vec::new(),
            next_id: 1,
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
    }

    pub fn set_tab_layout(&mut self, layout: TabLayout) {
        self.chrome.tab_layout = layout;
    }

    pub fn set_sidebar(&mut self, mode: SidebarMode) {
        self.chrome.sidebar = mode;
    }
}
