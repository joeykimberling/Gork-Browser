use crate::layout::{ChromeLayout, ContentRect, SIDEBAR_FOLDER_INDENT_DIP};
use crate::tabs::{BrowserSession, TabFolder, TabId};

/// One painted / hit-tested row in the vertical workspace sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarRow {
    Folder {
        folder_id: u64,
        name: String,
        collapsed: bool,
        tab_count: usize,
    },
    Tab {
        tab_id: TabId,
        indent: bool,
    },
}

impl SidebarRow {
    pub fn indent_dip(&self) -> i32 {
        match self {
            Self::Tab { indent: true, .. } => SIDEBAR_FOLDER_INDENT_DIP,
            Self::Folder { .. } | Self::Tab { indent: false, .. } => 0,
        }
    }
}

/// Folder-aware sidebar rows. Collapsed folders hide member tabs.
pub fn sidebar_rows(session: &BrowserSession) -> Vec<SidebarRow> {
    let mut rows = Vec::new();
    let mut emitted_folders = Vec::new();
    for tab in &session.tabs {
        if let Some(folder) = session.folder_for_tab(tab.id) {
            if emitted_folders.contains(&folder.id) {
                continue;
            }
            emitted_folders.push(folder.id);
            rows.push(folder_row(folder));
            if !folder.collapsed {
                for member in &folder.tab_ids {
                    if session.tabs.iter().any(|t| t.id == *member) {
                        rows.push(SidebarRow::Tab {
                            tab_id: *member,
                            indent: true,
                        });
                    }
                }
            }
        } else {
            rows.push(SidebarRow::Tab {
                tab_id: tab.id,
                indent: false,
            });
        }
    }
    for folder in &session.folders {
        if !emitted_folders.contains(&folder.id) {
            rows.push(folder_row(folder));
        }
    }
    rows
}

fn folder_row(folder: &TabFolder) -> SidebarRow {
    SidebarRow::Folder {
        folder_id: folder.id,
        name: folder.name.clone(),
        collapsed: folder.collapsed,
        tab_count: folder.tab_ids.len(),
    }
}

pub fn sidebar_row_rect(
    layout: ChromeLayout,
    has_essentials: bool,
    index: usize,
    indent_dip: i32,
) -> ContentRect {
    layout.sidebar_row_rect(index, has_essentials, indent_dip)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarHit {
    Folder(u64),
    Tab(TabId),
}

/// Hit-test folder headers and visible tab rows. Coordinates are DIP.
pub fn hit_test_sidebar(session: &BrowserSession, x: i32, y: i32) -> Option<SidebarHit> {
    let has_essentials = !session.essentials.is_empty();
    for (index, row) in sidebar_rows(session).into_iter().enumerate() {
        let rect = sidebar_row_rect(session.chrome, has_essentials, index, row.indent_dip());
        if x >= rect.x && x <= rect.x + rect.width && y >= rect.y && y <= rect.y + rect.height {
            return Some(match row {
                SidebarRow::Folder { folder_id, .. } => SidebarHit::Folder(folder_id),
                SidebarRow::Tab { tab_id, .. } => SidebarHit::Tab(tab_id),
            });
        }
    }
    None
}
