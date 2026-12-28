use crate::layout::{
    rect_contains, ChromeLayout, ContentRect, SidebarMode, WindowMetrics, SIDEBAR_FOLDER_INDENT_DIP,
};
use crate::tabs::{BrowserSession, TabFolder, TabId};

/// One painted / hit-tested row in the vertical workspace sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarRow {
    Folder {
        folder_id: u64,
        name: String,
        collapsed: bool,
        tab_count: usize,
        depth: usize,
    },
    Tab {
        tab_id: TabId,
        indent: bool,
        depth: usize,
        pinned: bool,
    },
    PinnedDivider,
    LiveFolder {
        folder_id: u64,
        name: String,
        collapsed: bool,
        item_count: usize,
    },
    LiveItem {
        folder_id: u64,
        item_index: usize,
        title: String,
        url: String,
    },
}

impl SidebarRow {
    pub fn indent_dip(&self) -> i32 {
        match self {
            Self::Tab { depth, indent, .. } => {
                if *indent || *depth > 0 {
                    SIDEBAR_FOLDER_INDENT_DIP * (*depth as i32).max(1)
                } else {
                    0
                }
            }
            Self::Folder { depth, .. } => SIDEBAR_FOLDER_INDENT_DIP * (*depth as i32),
            Self::PinnedDivider => 0,
            Self::LiveFolder { .. } => 0,
            Self::LiveItem { .. } => SIDEBAR_FOLDER_INDENT_DIP,
        }
    }
}

/// Folder-aware sidebar rows. Pinned tabs sit above a hairline divider.
pub fn sidebar_rows(session: &BrowserSession) -> Vec<SidebarRow> {
    let mut rows = Vec::new();
    let pinned: Vec<TabId> = session
        .tabs
        .iter()
        .filter(|tab| tab.pinned)
        .map(|tab| tab.id)
        .collect();
    for id in &pinned {
        rows.push(SidebarRow::Tab {
            tab_id: *id,
            indent: false,
            depth: 0,
            pinned: true,
        });
    }
    if !pinned.is_empty() {
        rows.push(SidebarRow::PinnedDivider);
    }

    let mut emitted_folders = Vec::new();
    for tab in &session.tabs {
        if tab.pinned {
            continue;
        }
        if let Some(folder) = session.folder_for_tab(tab.id) {
            let root = root_folder(session, folder);
            if emitted_folders.contains(&root.id) {
                continue;
            }
            emit_folder(session, root, 0, &mut rows, &mut emitted_folders);
        } else {
            rows.push(SidebarRow::Tab {
                tab_id: tab.id,
                indent: false,
                depth: 0,
                pinned: false,
            });
        }
    }
    for folder in &session.folders {
        if folder.parent_id.is_none() && !emitted_folders.contains(&folder.id) {
            emit_folder(session, folder, 0, &mut rows, &mut emitted_folders);
        }
    }
    for folder in &session.live_folders.folders {
        rows.push(SidebarRow::LiveFolder {
            folder_id: folder.id,
            name: folder.name.clone(),
            collapsed: folder.collapsed,
            item_count: folder.items.len(),
        });
        if folder.collapsed {
            continue;
        }
        for (item_index, item) in folder.items.iter().enumerate() {
            rows.push(SidebarRow::LiveItem {
                folder_id: folder.id,
                item_index,
                title: item.title.clone(),
                url: item.url.clone(),
            });
        }
    }
    rows
}

fn root_folder<'a>(session: &'a BrowserSession, folder: &'a TabFolder) -> &'a TabFolder {
    let mut current = folder;
    let mut guard = 0;
    while let Some(parent_id) = current.parent_id {
        guard += 1;
        if guard > 8 {
            break;
        }
        match session.folders.iter().find(|item| item.id == parent_id) {
            Some(parent) => current = parent,
            None => break,
        }
    }
    current
}

fn emit_folder(
    session: &BrowserSession,
    folder: &TabFolder,
    depth: usize,
    rows: &mut Vec<SidebarRow>,
    emitted: &mut Vec<u64>,
) {
    if emitted.contains(&folder.id) {
        return;
    }
    emitted.push(folder.id);
    rows.push(folder_row(folder, depth));
    if folder.collapsed {
        return;
    }
    for child_id in &folder.child_folder_ids {
        if let Some(child) = session.folders.iter().find(|item| item.id == *child_id) {
            emit_folder(session, child, depth + 1, rows, emitted);
        }
    }
    for member in &folder.tab_ids {
        if session.tabs.iter().any(|t| t.id == *member && !t.pinned) {
            rows.push(SidebarRow::Tab {
                tab_id: *member,
                indent: true,
                depth: depth + 1,
                pinned: false,
            });
        }
    }
}

fn folder_row(folder: &TabFolder, depth: usize) -> SidebarRow {
    SidebarRow::Folder {
        folder_id: folder.id,
        name: folder.name.clone(),
        collapsed: folder.collapsed,
        tab_count: folder.tab_ids.len(),
        depth,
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
    LiveFolder(u64),
    LiveItem { folder_id: u64, item_index: usize },
}

/// Hit-test folder headers and visible tab rows. Coordinates are DIP.
pub fn hit_test_sidebar(session: &BrowserSession, x: i32, y: i32) -> Option<SidebarHit> {
    let has_essentials = !session.essentials.is_empty();
    for (index, row) in sidebar_rows(session).into_iter().enumerate() {
        let rect = sidebar_row_rect(session.chrome, has_essentials, index, row.indent_dip());
        if x >= rect.x && x <= rect.x + rect.width && y >= rect.y && y <= rect.y + rect.height {
            match row {
                SidebarRow::Folder { folder_id, .. } => {
                    return Some(SidebarHit::Folder(folder_id));
                }
                SidebarRow::Tab { tab_id, .. } => return Some(SidebarHit::Tab(tab_id)),
                SidebarRow::PinnedDivider => continue,
                SidebarRow::LiveFolder { folder_id, .. } => {
                    return Some(SidebarHit::LiveFolder(folder_id));
                }
                SidebarRow::LiveItem {
                    folder_id,
                    item_index,
                    ..
                } => {
                    return Some(SidebarHit::LiveItem {
                        folder_id,
                        item_index,
                    });
                }
            }
        }
    }
    None
}

/// Liquid Glass chrome hit, including rail, scrolled tabs, and footer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiquidSidebarHit {
    Back,
    Forward,
    Reload,
    SidebarToggle,
    Split,
    Menu,
    Omnibar,
    Essential(usize),
    Folder(u64),
    LiveFolder(u64),
    LiveItem { folder_id: u64, item_index: usize },
    Tab { index: usize, id: TabId },
    TabClose { index: usize, id: TabId },
    NewTab,
    Settings,
    AskGork,
    Shield,
    Feedback,
    Workspace,
    WorkspaceLabel,
}

const PAINTED_ESSENTIALS: bool = true;
const TAB_CLOSE_HIT_DIP: i32 = 26;

pub fn action_slot_centers(pill: ContentRect) -> [(i32, i32); 6] {
    let cy = pill.y + pill.height / 2;
    // Left: sidebar toggle. Right: back, forward, reload. Remaining slots stay hittable.
    let toggle = pill.x + 13;
    let reload = pill.right() - 13;
    let forward = reload - 26;
    let back = forward - 26;
    [
        (back, cy),
        (forward, cy),
        (reload, cy),
        (toggle, cy),
        (pill.x + pill.width / 2, cy),
        (pill.x + pill.width / 2 + 26, cy),
    ]
}

pub fn rail_icon_layout(
    chrome: ChromeLayout,
    metrics: WindowMetrics,
) -> [(LiquidSidebarHit, ContentRect); 7] {
    let card = chrome.sidebar_card_rect(metrics);
    let rim = chrome.glass_rim_dip();
    let icons = [
        (LiquidSidebarHit::SidebarToggle, 92),
        (LiquidSidebarHit::Back, 128),
        (LiquidSidebarHit::Forward, 160),
        (LiquidSidebarHit::Reload, 192),
        (LiquidSidebarHit::NewTab, 232),
        (LiquidSidebarHit::Settings, metrics.height_dip - rim - 80),
        (LiquidSidebarHit::AskGork, metrics.height_dip - rim - 48),
    ];
    icons.map(|(hit, y)| {
        (
            hit,
            ContentRect {
                x: card.x + 8,
                y,
                width: 32,
                height: 28,
            },
        )
    })
}

pub fn tab_list_max_scroll(session: &BrowserSession, metrics: WindowMetrics) -> i32 {
    let rows = sidebar_rows(session);
    let content_bottom = session
        .chrome
        .new_tab_row_rect(rows.len(), PAINTED_ESSENTIALS)
        .bottom();
    let footer_top = if session.media_tab.is_some() {
        session.chrome.media_player_rect(metrics, true).y
    } else {
        session.chrome.footer_rect(metrics).y
    };
    (content_bottom - footer_top).max(0)
}

pub fn clamp_tab_scroll(scroll: i32, session: &BrowserSession, metrics: WindowMetrics) -> i32 {
    scroll.clamp(0, tab_list_max_scroll(session, metrics))
}

fn scrolled_row_rect(
    chrome: ChromeLayout,
    index: usize,
    indent_dip: i32,
    tab_scroll: i32,
) -> ContentRect {
    let mut row = chrome.sidebar_row_rect(index, PAINTED_ESSENTIALS, indent_dip);
    row.y -= tab_scroll;
    row
}

fn row_visible_above_footer(row: ContentRect, strip_y: i32, footer_top: i32) -> bool {
    row.bottom() > strip_y && row.y < footer_top
}

/// DIP hit-test for the Liquid Glass sidebar, including scroll and rail mode.
pub fn hit_test_liquid_sidebar(
    session: &BrowserSession,
    x: i32,
    y: i32,
    metrics: WindowMetrics,
    tab_scroll: i32,
) -> Option<LiquidSidebarHit> {
    let chrome = session.chrome;
    let sidebar = chrome.sidebar_card_rect(metrics);
    if sidebar.width <= 0 || x > sidebar.right() {
        return None;
    }
    if chrome.sidebar == SidebarMode::Rail {
        for (hit, rect) in rail_icon_layout(chrome, metrics) {
            if rect_contains(rect, x, y) {
                return Some(hit);
            }
        }
        return None;
    }

    let pill = chrome.action_pill_rect(metrics);
    if rect_contains(pill, x, y) {
        let slots = action_slot_centers(pill);
        let mut best = 0usize;
        let mut best_d = i32::MAX;
        for (i, (cx, cy)) in slots.iter().enumerate() {
            let d = (x - cx).abs() + (y - cy).abs();
            if d < best_d {
                best_d = d;
                best = i;
            }
        }
        return Some(match best {
            0 => LiquidSidebarHit::Back,
            1 => LiquidSidebarHit::Forward,
            2 => LiquidSidebarHit::Reload,
            3 => LiquidSidebarHit::SidebarToggle,
            4 => LiquidSidebarHit::Split,
            _ => LiquidSidebarHit::Menu,
        });
    }
    if rect_contains(chrome.omnibar_rect(metrics), x, y) {
        return Some(LiquidSidebarHit::Omnibar);
    }
    for i in 0..6 {
        if rect_contains(chrome.essential_tile_rect(i), x, y) {
            return Some(LiquidSidebarHit::Essential(i));
        }
    }

    let label = chrome.workspace_label_rect(PAINTED_ESSENTIALS);
    if rect_contains(label, x, y.saturating_add(tab_scroll)) || rect_contains(label, x, y) {
        return Some(LiquidSidebarHit::WorkspaceLabel);
    }

    let footer = chrome.footer_rect(metrics);
    let media_top = if session.media_tab.is_some() {
        chrome.media_player_rect(metrics, true).y
    } else {
        footer.y
    };
    if y >= footer.y {
        if x <= footer.x + 46 {
            return Some(LiquidSidebarHit::Settings);
        }
        if x <= footer.x + 82 {
            return Some(LiquidSidebarHit::AskGork);
        }
        if x >= footer.right() - 46 {
            return Some(LiquidSidebarHit::Feedback);
        }
        if x >= footer.right() - 82 {
            return Some(LiquidSidebarHit::Shield);
        }
        return Some(LiquidSidebarHit::Workspace);
    }

    let tab_scroll = clamp_tab_scroll(tab_scroll, session, metrics);
    let strip_y = chrome.vertical_tab_strip_y(PAINTED_ESSENTIALS);
    let rows = sidebar_rows(session);
    for (index, row) in rows.iter().enumerate() {
        let rect = scrolled_row_rect(chrome, index, row.indent_dip(), tab_scroll);
        if !row_visible_above_footer(rect, strip_y, media_top) {
            continue;
        }
        if y >= media_top || !rect_contains(rect, x, y) {
            continue;
        }
        match row {
            SidebarRow::Folder { folder_id, .. } => {
                return Some(LiquidSidebarHit::Folder(*folder_id));
            }
            SidebarRow::Tab { tab_id, .. } => {
                return Some(if x >= rect.right() - TAB_CLOSE_HIT_DIP {
                    LiquidSidebarHit::TabClose { index, id: *tab_id }
                } else {
                    LiquidSidebarHit::Tab { index, id: *tab_id }
                });
            }
            SidebarRow::PinnedDivider => continue,
            SidebarRow::LiveFolder { folder_id, .. } => {
                return Some(LiquidSidebarHit::LiveFolder(*folder_id));
            }
            SidebarRow::LiveItem {
                folder_id,
                item_index,
                ..
            } => {
                return Some(LiquidSidebarHit::LiveItem {
                    folder_id: *folder_id,
                    item_index: *item_index,
                });
            }
        }
    }

    let mut new_tab = chrome.new_tab_row_rect(rows.len(), PAINTED_ESSENTIALS);
    new_tab.y -= tab_scroll;
    if row_visible_above_footer(new_tab, strip_y, footer.y) && rect_contains(new_tab, x, y) {
        return Some(LiquidSidebarHit::NewTab);
    }
    None
}

pub fn drop_target_at(
    session: &BrowserSession,
    x: i32,
    y: i32,
    metrics: WindowMetrics,
    tab_scroll: i32,
) -> Option<crate::tabs::DropTarget> {
    match hit_test_liquid_sidebar(session, x, y, metrics, tab_scroll) {
        Some(LiquidSidebarHit::Essential(index)) => {
            Some(crate::tabs::DropTarget::Essential { index })
        }
        Some(LiquidSidebarHit::Folder(id)) => Some(crate::tabs::DropTarget::Folder { id }),
        Some(LiquidSidebarHit::Tab { id, .. }) => {
            let after = true;
            Some(crate::tabs::DropTarget::Tab { id, after })
        }
        Some(LiquidSidebarHit::NewTab) => Some(crate::tabs::DropTarget::Unpinned),
        _ => {
            for i in 0..6 {
                if rect_contains(session.chrome.essential_tile_rect(i), x, y) {
                    return Some(crate::tabs::DropTarget::EssentialsZone);
                }
            }
            None
        }
    }
}
