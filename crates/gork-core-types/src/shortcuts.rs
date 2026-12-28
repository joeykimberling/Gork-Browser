//! Editable keyboard shortcuts with conflict detection and reset-to-defaults.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::atomic_fs::{atomic_write, read_to_string};

pub const SHORTCUTS_FILE: &str = "shortcuts.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShortcutCommand {
    NewWindow,
    NewPrivateWindow,
    Library,
    History,
    Feedback,
    AskSelection,
    NewTab,
    CloseTab,
    Omnibar,
    Reload,
    Find,
    Bookmark,
    Downloads,
    CommandPalette,
    AskGork,
    Passwords,
    Settings,
}

impl ShortcutCommand {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NewWindow => "new_window",
            Self::NewPrivateWindow => "new_private_window",
            Self::Library => "library",
            Self::History => "history",
            Self::Feedback => "feedback",
            Self::AskSelection => "ask_selection",
            Self::NewTab => "new_tab",
            Self::CloseTab => "close_tab",
            Self::Omnibar => "omnibar",
            Self::Reload => "reload",
            Self::Find => "find",
            Self::Bookmark => "bookmark",
            Self::Downloads => "downloads",
            Self::CommandPalette => "command_palette",
            Self::AskGork => "ask_gork",
            Self::Passwords => "passwords",
            Self::Settings => "settings",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "new_window" => Self::NewWindow,
            "new_private_window" => Self::NewPrivateWindow,
            "library" => Self::Library,
            "history" => Self::History,
            "feedback" => Self::Feedback,
            "ask_selection" => Self::AskSelection,
            "new_tab" => Self::NewTab,
            "close_tab" => Self::CloseTab,
            "omnibar" => Self::Omnibar,
            "reload" => Self::Reload,
            "find" => Self::Find,
            "bookmark" => Self::Bookmark,
            "downloads" => Self::Downloads,
            "command_palette" => Self::CommandPalette,
            "ask_gork" => Self::AskGork,
            "passwords" => Self::Passwords,
            "settings" => Self::Settings,
            _ => return None,
        })
    }

    pub fn all() -> &'static [Self] {
        &[
            Self::NewWindow,
            Self::NewPrivateWindow,
            Self::Library,
            Self::History,
            Self::Feedback,
            Self::AskSelection,
            Self::NewTab,
            Self::CloseTab,
            Self::Omnibar,
            Self::Reload,
            Self::Find,
            Self::Bookmark,
            Self::Downloads,
            Self::CommandPalette,
            Self::AskGork,
            Self::Passwords,
            Self::Settings,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyChord {
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
    pub key: String,
}

impl KeyChord {
    pub fn new(ctrl: bool, shift: bool, alt: bool, key: &str) -> Self {
        Self {
            ctrl,
            shift,
            alt,
            key: normalize_key(key),
        }
    }

    pub fn label(&self) -> String {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.shift {
            parts.push("Shift");
        }
        if self.alt {
            parts.push("Alt");
        }
        parts.push(self.key.as_str());
        parts.join("+")
    }

    pub fn parse(label: &str) -> Option<Self> {
        let mut ctrl = false;
        let mut shift = false;
        let mut alt = false;
        let mut key = None;
        for part in label.split('+') {
            match part.trim().to_ascii_lowercase().as_str() {
                "ctrl" | "control" => ctrl = true,
                "shift" => shift = true,
                "alt" => alt = true,
                other if !other.is_empty() => key = Some(normalize_key(other)),
                _ => {}
            }
        }
        Some(Self {
            ctrl,
            shift,
            alt,
            key: key?,
        })
    }
}

fn normalize_key(key: &str) -> String {
    let trimmed = key.trim();
    if trimmed.len() == 1 {
        trimmed.to_ascii_uppercase()
    } else {
        let mut chars = trimmed.chars();
        match chars.next() {
            Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
            None => String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutConflict {
    Duplicate {
        chord: KeyChord,
        commands: Vec<ShortcutCommand>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ShortcutStore {
    #[serde(default)]
    pub bindings: BTreeMap<String, KeyChord>,
}

impl ShortcutStore {
    pub fn defaults() -> Self {
        let mut store = Self::default();
        store.reset_to_defaults();
        store
    }

    pub fn reset_to_defaults(&mut self) {
        self.bindings.clear();
        for (command, chord) in default_bindings() {
            self.bindings.insert(command.as_str().to_string(), chord);
        }
    }

    pub fn chord_for(&self, command: ShortcutCommand) -> Option<&KeyChord> {
        self.bindings.get(command.as_str())
    }

    pub fn command_for(&self, chord: &KeyChord) -> Option<ShortcutCommand> {
        self.bindings.iter().find_map(|(name, bound)| {
            if bound == chord {
                ShortcutCommand::parse(name)
            } else {
                None
            }
        })
    }

    pub fn conflicts(&self) -> Vec<ShortcutConflict> {
        let mut groups: BTreeMap<String, Vec<ShortcutCommand>> = BTreeMap::new();
        for (name, chord) in &self.bindings {
            if let Some(command) = ShortcutCommand::parse(name) {
                groups.entry(chord.label()).or_default().push(command);
            }
        }
        groups
            .into_iter()
            .filter(|(_, commands)| commands.len() > 1)
            .filter_map(|(label, commands)| {
                KeyChord::parse(&label).map(|chord| ShortcutConflict::Duplicate { chord, commands })
            })
            .collect()
    }

    /// Assign a chord. Returns the conflicting command when the chord is taken.
    pub fn try_bind(
        &mut self,
        command: ShortcutCommand,
        chord: KeyChord,
    ) -> Result<(), ShortcutCommand> {
        if let Some(existing) = self.command_for(&chord) {
            if existing != command {
                return Err(existing);
            }
        }
        self.bindings.insert(command.as_str().to_string(), chord);
        Ok(())
    }
}

pub fn default_bindings() -> Vec<(ShortcutCommand, KeyChord)> {
    vec![
        (
            ShortcutCommand::NewWindow,
            KeyChord::new(true, false, false, "N"),
        ),
        (
            ShortcutCommand::NewPrivateWindow,
            KeyChord::new(true, true, false, "N"),
        ),
        (
            ShortcutCommand::Library,
            KeyChord::new(true, true, false, "O"),
        ),
        (
            ShortcutCommand::History,
            KeyChord::new(true, false, false, "H"),
        ),
        (
            ShortcutCommand::Feedback,
            KeyChord::new(true, true, false, "F"),
        ),
        (
            ShortcutCommand::AskSelection,
            KeyChord::new(false, false, true, "G"),
        ),
        (
            ShortcutCommand::NewTab,
            KeyChord::new(true, false, false, "T"),
        ),
        (
            ShortcutCommand::CloseTab,
            KeyChord::new(true, false, false, "W"),
        ),
        (
            ShortcutCommand::Omnibar,
            KeyChord::new(true, false, false, "L"),
        ),
        (
            ShortcutCommand::Reload,
            KeyChord::new(true, false, false, "R"),
        ),
        (
            ShortcutCommand::Find,
            KeyChord::new(true, false, false, "F"),
        ),
        (
            ShortcutCommand::Bookmark,
            KeyChord::new(true, false, false, "D"),
        ),
        (
            ShortcutCommand::Downloads,
            KeyChord::new(true, false, false, "J"),
        ),
        (
            ShortcutCommand::CommandPalette,
            KeyChord::new(true, false, false, "K"),
        ),
        (
            ShortcutCommand::AskGork,
            KeyChord::new(true, true, false, "A"),
        ),
        (
            ShortcutCommand::Passwords,
            KeyChord::new(true, true, false, "P"),
        ),
        (
            ShortcutCommand::Settings,
            KeyChord::new(true, false, false, ","),
        ),
    ]
}

pub fn shortcuts_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join(SHORTCUTS_FILE)
}

pub fn save_shortcuts(user_data_dir: &Path, store: &ShortcutStore) -> io::Result<()> {
    let json = serde_json::to_string_pretty(store).unwrap_or_else(|_| "{}".into());
    atomic_write(&shortcuts_path(user_data_dir), &json)
}

pub fn load_shortcuts(user_data_dir: &Path) -> ShortcutStore {
    let Some(text) = read_to_string(&shortcuts_path(user_data_dir)) else {
        return ShortcutStore::defaults();
    };
    let mut store: ShortcutStore =
        serde_json::from_str(&text).unwrap_or_else(|_| ShortcutStore::defaults());
    if store.bindings.is_empty() {
        store.reset_to_defaults();
        return store;
    }
    for (command, chord) in default_bindings() {
        store
            .bindings
            .entry(command.as_str().to_string())
            .or_insert(chord);
    }
    store
}
