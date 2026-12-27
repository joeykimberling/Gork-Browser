use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::tabs::BrowserSession;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SessionTabRecord {
    pub url: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SessionSnapshot {
    pub tabs: Vec<SessionTabRecord>,
    pub active: usize,
}

impl SessionSnapshot {
    pub fn from_session(session: &BrowserSession) -> Self {
        let active = session
            .active
            .and_then(|id| session.tabs.iter().position(|t| t.id == id))
            .unwrap_or(0);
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
        }
    }

    pub fn apply_to(&self, session: &mut BrowserSession) {
        if self.tabs.is_empty() {
            return;
        }
        session.tabs.clear();
        session.active = None;
        for tab in &self.tabs {
            session.open_tab(tab.url.clone());
            if let Some(active) = session.active_tab_mut() {
                active.title = tab.title.clone();
            }
        }
        if let Some(tab) = session.tabs.get(self.active.min(session.tabs.len() - 1)) {
            session.active = Some(tab.id);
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
