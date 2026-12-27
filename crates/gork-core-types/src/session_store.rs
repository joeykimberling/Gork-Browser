use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::tabs::{BrowserSession, SplitPair, SplitPane, TabFolder};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SessionTabRecord {
    pub url: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SessionSplitRecord {
    pub left: usize,
    pub right: usize,
    #[serde(default = "default_ratio")]
    pub ratio: f32,
    #[serde(default)]
    pub focus_right: bool,
}

fn default_ratio() -> f32 {
    0.5
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SessionFolderRecord {
    pub name: String,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub tab_indices: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SessionSnapshot {
    pub tabs: Vec<SessionTabRecord>,
    pub active: usize,
    #[serde(default)]
    pub split: Option<SessionSplitRecord>,
    #[serde(default)]
    pub folders: Vec<SessionFolderRecord>,
}

impl SessionSnapshot {
    pub fn from_session(session: &BrowserSession) -> Self {
        let active = session
            .active
            .and_then(|id| session.tabs.iter().position(|t| t.id == id))
            .unwrap_or(0);
        let split = session.split.as_ref().and_then(|pair| {
            let left = session.tabs.iter().position(|t| t.id == pair.left_tab_id)?;
            let right = session
                .tabs
                .iter()
                .position(|t| t.id == pair.right_tab_id)?;
            Some(SessionSplitRecord {
                left,
                right,
                ratio: pair.ratio,
                focus_right: pair.focus == SplitPane::Right,
            })
        });
        let folders = session
            .folders
            .iter()
            .map(|folder| SessionFolderRecord {
                name: folder.name.clone(),
                collapsed: folder.collapsed,
                tab_indices: folder
                    .tab_ids
                    .iter()
                    .filter_map(|id| session.tabs.iter().position(|t| t.id == *id))
                    .collect(),
            })
            .collect();
        Self {
            tabs: session
                .tabs
                .iter()
                .map(|t| SessionTabRecord {
                    url: t.url.clone(),
                    title: t.title.clone(),
                })
                .collect(),
            active,
            split,
            folders,
        }
    }

    pub fn apply_to(&self, session: &mut BrowserSession) {
        if self.tabs.is_empty() {
            return;
        }
        session.tabs.clear();
        session.active = None;
        session.folders.clear();
        session.split = None;
        session.glance = None;
        for tab in &self.tabs {
            session.open_tab(tab.url.clone());
            if let Some(active) = session.active_tab_mut() {
                active.title = tab.title.clone();
            }
        }
        if let Some(tab) = session.tabs.get(self.active.min(session.tabs.len() - 1)) {
            session.active = Some(tab.id);
        }
        let mut folders = Vec::new();
        for (i, folder) in self.folders.iter().enumerate() {
            let mut restored = TabFolder::new((i as u64) + 1, folder.name.clone());
            restored.collapsed = folder.collapsed;
            restored.tab_ids = folder
                .tab_indices
                .iter()
                .filter_map(|index| session.tabs.get(*index).map(|t| t.id))
                .collect();
            folders.push(restored);
        }
        session.restore_folders(folders);
        if let Some(split) = &self.split {
            if split.left != split.right {
                if let (Some(left), Some(right)) =
                    (session.tabs.get(split.left), session.tabs.get(split.right))
                {
                    if let Some(mut pair) = SplitPair::new(left.id, right.id) {
                        pair.set_ratio(split.ratio);
                        pair.focus = if split.focus_right {
                            SplitPane::Right
                        } else {
                            SplitPane::Left
                        };
                        let focused = pair.focused_tab();
                        session.restore_split(Some(pair));
                        session.active = Some(focused);
                    }
                }
            }
        }
    }
}

pub fn session_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("session.json")
}

pub fn save_session(user_data_dir: &Path, session: &BrowserSession) -> io::Result<()> {
    fs::create_dir_all(user_data_dir)?;
    let json = serde_json::to_string_pretty(&SessionSnapshot::from_session(session))
        .unwrap_or_else(|_| "{}".into());
    fs::write(session_path(user_data_dir), json)
}

pub fn load_session(user_data_dir: &Path) -> Option<SessionSnapshot> {
    let text = fs::read_to_string(session_path(user_data_dir)).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn clear_session(user_data_dir: &Path) {
    let _ = fs::remove_file(session_path(user_data_dir));
}
