use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::atomic_fs::{atomic_write, read_to_string};
use crate::compact::CompactState;
use crate::tabs::{
    BrowserSession, Essential, SplitLayoutKind, SplitPair, SplitPane, Tab, TabFolder, TabId,
    Workspace,
};

pub const SESSION_VERSION: u32 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SessionTabRecord {
    #[serde(default)]
    pub id: u64,
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub pinned_url: Option<String>,
    #[serde(default)]
    pub unloaded: bool,
    #[serde(default = "default_zoom")]
    pub zoom: u16,
    #[serde(default = "default_container_id")]
    pub container_id: String,
}

fn default_container_id() -> String {
    crate::containers::DEFAULT_CONTAINER_ID.to_string()
}

fn default_zoom() -> u16 {
    100
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SessionSplitRecord {
    pub left: usize,
    pub right: usize,
    #[serde(default = "default_ratio")]
    pub ratio: f32,
    #[serde(default)]
    pub focus_right: bool,
    #[serde(default)]
    pub extra: Vec<usize>,
    #[serde(default = "default_ratio")]
    pub ratio_y: f32,
    #[serde(default)]
    pub layout: String,
    #[serde(default)]
    pub focus_index: usize,
}

fn default_ratio() -> f32 {
    0.5
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SessionFolderRecord {
    #[serde(default)]
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub tab_indices: Vec<usize>,
    #[serde(default)]
    pub tab_ids: Vec<u64>,
    #[serde(default)]
    pub parent_id: Option<u64>,
    #[serde(default)]
    pub child_folder_ids: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SessionEssentialRecord {
    #[serde(default)]
    pub id: u64,
    pub url: String,
    #[serde(default)]
    pub pinned_url: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SessionWorkspaceRecord {
    pub id: u64,
    pub name: String,
    #[serde(default = "default_icon")]
    pub icon: String,
    #[serde(default)]
    pub tabs: Vec<SessionTabRecord>,
    #[serde(default)]
    pub active_tab_id: Option<u64>,
    #[serde(default)]
    pub folders: Vec<SessionFolderRecord>,
    #[serde(default)]
    pub split: Option<SessionSplitRecord>,
}

fn default_icon() -> String {
    "circle".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SessionCompactRecord {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub hide_sidebar: bool,
    #[serde(default = "default_true")]
    pub hide_top_toolbar: bool,
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width_dip: i32,
}

fn default_true() -> bool {
    true
}

fn default_sidebar_width() -> i32 {
    crate::layout::SIDEBAR_EXPANDED_DIP
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SessionSnapshot {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub tabs: Vec<SessionTabRecord>,
    #[serde(default)]
    pub active: usize,
    #[serde(default)]
    pub split: Option<SessionSplitRecord>,
    #[serde(default)]
    pub folders: Vec<SessionFolderRecord>,
    #[serde(default)]
    pub workspaces: Vec<SessionWorkspaceRecord>,
    #[serde(default)]
    pub active_workspace_id: u64,
    #[serde(default)]
    pub essentials: Vec<SessionEssentialRecord>,
    #[serde(default)]
    pub compact: SessionCompactRecord,
}

impl SessionSnapshot {
    pub fn from_session(session: &BrowserSession) -> Self {
        let mut stashed = session.clone();
        stashed.stash_for_persist();
        let active = stashed
            .active
            .and_then(|id| stashed.tabs.iter().position(|t| t.id == id))
            .unwrap_or(0);
        let split = split_record(&stashed);
        let folders = folder_records(&stashed.folders, &stashed.tabs);
        let workspaces = stashed
            .workspaces
            .iter()
            .map(|ws| SessionWorkspaceRecord {
                id: ws.id,
                name: ws.name.clone(),
                icon: ws.icon.clone(),
                tabs: ws.tabs.iter().map(tab_record).collect(),
                active_tab_id: ws.active.map(|id| id.0),
                folders: folder_records(&ws.folders, &ws.tabs),
                split: ws
                    .split
                    .as_ref()
                    .and_then(|pair| split_from_tabs(pair, &ws.tabs)),
            })
            .collect();
        Self {
            version: SESSION_VERSION,
            tabs: stashed.tabs.iter().map(tab_record).collect(),
            active,
            split,
            folders,
            workspaces,
            active_workspace_id: stashed
                .workspaces
                .get(stashed.active_workspace)
                .map(|ws| ws.id)
                .unwrap_or(1),
            essentials: stashed
                .essentials
                .iter()
                .map(|item| SessionEssentialRecord {
                    id: item.id,
                    url: item.url.clone(),
                    pinned_url: if item.pinned_url.is_empty() {
                        item.url.clone()
                    } else {
                        item.pinned_url.clone()
                    },
                    title: item.title.clone(),
                })
                .collect(),
            compact: SessionCompactRecord {
                enabled: stashed.compact.enabled,
                hide_sidebar: stashed.compact.hide_sidebar,
                hide_top_toolbar: stashed.compact.hide_top_toolbar,
                sidebar_width_dip: stashed.chrome.sidebar_width_dip,
            },
        }
    }

    pub fn apply_to(&self, session: &mut BrowserSession) {
        if !self.workspaces.is_empty() {
            apply_v2(self, session);
            return;
        }
        apply_legacy(self, session);
    }
}

fn tab_record(tab: &Tab) -> SessionTabRecord {
    SessionTabRecord {
        id: tab.id.0,
        url: tab.url.clone(),
        title: tab.title.clone(),
        pinned: tab.pinned,
        pinned_url: tab.pinned_url.clone(),
        unloaded: tab.sleeping,
        zoom: (tab.zoom * 100.0).round().clamp(50.0, 300.0) as u16,
        container_id: crate::containers::sanitize_container_id(&tab.container_id)
            .unwrap_or_else(|| crate::containers::DEFAULT_CONTAINER_ID.to_string()),
    }
}

fn folder_records(folders: &[TabFolder], tabs: &[Tab]) -> Vec<SessionFolderRecord> {
    folders
        .iter()
        .map(|folder| SessionFolderRecord {
            id: folder.id,
            name: folder.name.clone(),
            collapsed: folder.collapsed,
            tab_indices: folder
                .tab_ids
                .iter()
                .filter_map(|id| tabs.iter().position(|t| t.id == *id))
                .collect(),
            tab_ids: folder.tab_ids.iter().map(|id| id.0).collect(),
            parent_id: folder.parent_id,
            child_folder_ids: folder.child_folder_ids.clone(),
        })
        .collect()
}

fn split_record(session: &BrowserSession) -> Option<SessionSplitRecord> {
    session
        .split
        .as_ref()
        .and_then(|pair| split_from_tabs(pair, &session.tabs))
}

fn split_from_tabs(pair: &SplitPair, tabs: &[Tab]) -> Option<SessionSplitRecord> {
    let left = tabs.iter().position(|t| t.id == pair.left_tab_id)?;
    let right = tabs.iter().position(|t| t.id == pair.right_tab_id)?;
    let extra = pair
        .extra_tab_ids
        .iter()
        .filter_map(|id| tabs.iter().position(|t| t.id == *id))
        .collect();
    Some(SessionSplitRecord {
        left,
        right,
        ratio: pair.ratio,
        focus_right: pair.focus == SplitPane::Right,
        extra,
        ratio_y: pair.ratio_y,
        layout: pair.layout.as_str().to_string(),
        focus_index: pair.focus.index(),
    })
}

fn restore_tab(record: &SessionTabRecord, fallback_id: u64) -> Tab {
    let id = if record.id == 0 {
        TabId(fallback_id)
    } else {
        TabId(record.id)
    };
    let mut tab = Tab::new(id, record.url.clone());
    tab.title = record.title.clone();
    tab.pinned = record.pinned;
    tab.pinned_url = record.pinned_url.clone().or_else(|| {
        if record.pinned {
            Some(record.url.clone())
        } else {
            None
        }
    });
    tab.sleeping = record.unloaded;
    tab.zoom = crate::tabs::clamp_zoom(f64::from(record.zoom) / 100.0);
    tab.container_id = crate::containers::sanitize_container_id(&record.container_id)
        .unwrap_or_else(|| crate::containers::DEFAULT_CONTAINER_ID.to_string());
    tab
}

fn restore_folders(records: &[SessionFolderRecord], tabs: &[Tab]) -> Vec<TabFolder> {
    records
        .iter()
        .enumerate()
        .map(|(i, folder)| {
            let id = if folder.id == 0 {
                (i as u64) + 1
            } else {
                folder.id
            };
            let mut restored = TabFolder::new(id, folder.name.clone());
            restored.collapsed = folder.collapsed;
            restored.parent_id = folder.parent_id;
            restored.child_folder_ids = folder.child_folder_ids.clone();
            if !folder.tab_ids.is_empty() {
                restored.tab_ids = folder
                    .tab_ids
                    .iter()
                    .filter_map(|id| tabs.iter().find(|t| t.id.0 == *id).map(|t| t.id))
                    .collect();
            } else {
                restored.tab_ids = folder
                    .tab_indices
                    .iter()
                    .filter_map(|index| tabs.get(*index).map(|t| t.id))
                    .collect();
            }
            restored
        })
        .collect()
}

fn restore_split(record: &SessionSplitRecord, tabs: &[Tab]) -> Option<SplitPair> {
    if record.left == record.right {
        return None;
    }
    let left = tabs.get(record.left)?;
    let right = tabs.get(record.right)?;
    let mut pair = SplitPair::new(left.id, right.id)?;
    pair.set_ratio(record.ratio);
    pair.ratio_y = SplitPair::clamp_ratio(record.ratio_y);
    pair.layout = SplitLayoutKind::parse(&record.layout);
    for index in &record.extra {
        if let Some(tab) = tabs.get(*index) {
            pair.add_pane(tab.id);
        }
    }
    pair.layout = SplitLayoutKind::parse(&record.layout);
    pair.focus = if record.focus_index > 0 {
        SplitPane::from_index(record.focus_index)
    } else if record.focus_right {
        SplitPane::Right
    } else {
        SplitPane::Left
    };
    if pair.focus.index() >= pair.pane_count() {
        pair.focus = SplitPane::Left;
    }
    Some(pair)
}

fn apply_legacy(snapshot: &SessionSnapshot, session: &mut BrowserSession) {
    if snapshot.tabs.is_empty() {
        return;
    }
    session.tabs.clear();
    session.active = None;
    session.folders.clear();
    session.split = None;
    session.glance = None;
    for (i, tab) in snapshot.tabs.iter().enumerate() {
        let restored = restore_tab(tab, (i as u64) + 1);
        session.tabs.push(restored);
    }
    if let Some(tab) = session
        .tabs
        .get(snapshot.active.min(session.tabs.len().saturating_sub(1)))
    {
        session.active = Some(tab.id);
    }
    session.restore_folders(restore_folders(&snapshot.folders, &session.tabs));
    if let Some(split) = &snapshot.split {
        session.restore_split(restore_split(split, &session.tabs));
        if let Some(pair) = &session.split {
            session.active = Some(pair.focused_tab());
        }
    }
    session.restore_ids(0, 0, 0);
}

fn apply_v2(snapshot: &SessionSnapshot, session: &mut BrowserSession) {
    let mut workspaces = Vec::new();
    let mut next_fallback_tab = 1u64;
    for record in &snapshot.workspaces {
        let mut tabs: Vec<Tab> = record
            .tabs
            .iter()
            .map(|tab| {
                let fallback = next_fallback_tab;
                next_fallback_tab += 1;
                restore_tab(tab, fallback)
            })
            .collect();
        if tabs.is_empty() {
            tabs.push(Tab::new(TabId(1), "about:blank"));
        }
        let folders = restore_folders(&record.folders, &tabs);
        let split = record
            .split
            .as_ref()
            .and_then(|split| restore_split(split, &tabs));
        let active = record
            .active_tab_id
            .and_then(|id| tabs.iter().find(|tab| tab.id.0 == id).map(|tab| tab.id))
            .or_else(|| tabs.first().map(|tab| tab.id));
        workspaces.push(Workspace::restored(
            record.id,
            record.name.clone(),
            if record.icon.is_empty() {
                "circle".into()
            } else {
                record.icon.clone()
            },
            tabs,
            active,
            folders,
            split,
        ));
    }
    if workspaces.is_empty() {
        return;
    }
    let active_workspace = workspaces
        .iter()
        .position(|ws| ws.id == snapshot.active_workspace_id)
        .unwrap_or(0);
    session.workspaces = workspaces;
    session.active_workspace = active_workspace;
    session.essentials = snapshot
        .essentials
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let mut essential = Essential::unloaded(
                if item.url.is_empty() {
                    item.pinned_url.clone()
                } else {
                    item.url.clone()
                },
                item.title.clone(),
            );
            essential.id = if item.id == 0 {
                (i as u64) + 1
            } else {
                item.id
            };
            if !item.pinned_url.is_empty() {
                essential.pinned_url = item.pinned_url.clone();
            }
            essential
        })
        .collect();
    session.chrome.sidebar_width_dip = snapshot.compact.sidebar_width_dip;
    session.compact = CompactState::default();
    session.compact.hide_sidebar = snapshot.compact.hide_sidebar;
    session.compact.hide_top_toolbar = snapshot.compact.hide_top_toolbar;
    if snapshot.compact.enabled {
        session.enable_compact_mode();
    }
    let index = session.active_workspace;
    session.load_workspace_for_restore(index);
    session.restore_ids(0, 0, 0);
}

pub fn session_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("session.json")
}

pub fn save_session(user_data_dir: &Path, session: &BrowserSession) -> io::Result<()> {
    let json = serde_json::to_string_pretty(&SessionSnapshot::from_session(session))
        .unwrap_or_else(|_| "{}".into());
    atomic_write(&session_path(user_data_dir), &json)
}

pub fn load_session(user_data_dir: &Path) -> Option<SessionSnapshot> {
    let text = read_to_string(&session_path(user_data_dir))?;
    serde_json::from_str(&text).ok()
}

pub fn load_session_or_default(user_data_dir: &Path) -> SessionSnapshot {
    load_session(user_data_dir).unwrap_or_default()
}

pub fn clear_session(user_data_dir: &Path) {
    let _ = std::fs::remove_file(session_path(user_data_dir));
}

/// Restore a previous session unless QA passed an explicit URL on a clean profile
/// that should open that URL as a fresh first tab.
pub fn should_restore_session(
    qa_mode: bool,
    cli_url: Option<&str>,
    user_data_dir: &Path,
    crashed: bool,
) -> bool {
    // QA relaunch cycles force-kill the process, which leaves session.crash.
    // An explicit --qa-mode URL must still open that URL as a fresh first tab.
    if qa_mode && cli_url.is_some() {
        return false;
    }
    if crashed {
        return session_path(user_data_dir).exists();
    }
    session_path(user_data_dir).exists()
}
