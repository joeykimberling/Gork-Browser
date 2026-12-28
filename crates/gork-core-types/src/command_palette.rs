//! Local command palette ranking. Queries never leave the machine.

use crate::tabs::BrowserSession;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteKind {
    Command,
    Workspace,
    Tab,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteAction {
    NewTab,
    CloseTab,
    ReopenClosedTab,
    UnloadTab,
    UnloadOtherTabs,
    ToggleCompactMode,
    SplitVertical,
    SplitHorizontal,
    SplitGrid,
    SwapPanes,
    Unsplit,
    CopyCurrentUrl,
    ToggleBookmark,
    OpenDownloads,
    OpenSettings,
    OpenShield,
    AskGork,
    SendFeedback,
    ToggleMuteActiveTab,
    PictureInPicture,
    SwitchWorkspace(usize),
    CreateWorkspace,
    RenameWorkspace,
    JumpTab { tab_id: u64, workspace_index: usize },
    NewPersonalTab,
    NewWorkTab,
    NewShoppingTab,
    NewPrivateWindow,
    AskGorkAboutSelection,
    OpenLibrary,
    OpenHistory,
    NewWindow,
    OpenBoosts,
    OpenShortcuts,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteItem {
    pub kind: PaletteKind,
    pub title: String,
    pub subtitle: String,
    pub action: PaletteAction,
    pub score: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommandPaletteState {
    pub query: String,
    pub items: Vec<PaletteItem>,
    pub selected: usize,
    pub open: bool,
}

impl CommandPaletteState {
    pub fn refresh(&mut self, query: &str, session: &BrowserSession) {
        self.query = query.to_string();
        let mut items = palette_items(session);
        if !query.trim().is_empty() {
            items.retain_mut(|item| {
                if let Some(score) =
                    fuzzy_score(query, &item.title).or_else(|| fuzzy_score(query, &item.subtitle))
                {
                    item.score = score;
                    true
                } else {
                    false
                }
            });
            items.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.title.cmp(&b.title)));
        }
        self.items = items;
        self.selected = 0;
        self.open = true;
    }

    pub fn move_selection(&mut self, delta: isize) {
        if self.items.is_empty() {
            self.selected = 0;
            return;
        }
        let len = self.items.len() as isize;
        self.selected = (self.selected as isize + delta).rem_euclid(len) as usize;
    }

    pub fn selected_item(&self) -> Option<&PaletteItem> {
        self.items.get(self.selected)
    }

    pub fn dismiss(&mut self) {
        self.open = false;
        self.items.clear();
        self.selected = 0;
        self.query.clear();
    }
}

/// Prefix matches outrank subsequence matches. Returns `None` when `query` is not found.
pub fn fuzzy_score(query: &str, candidate: &str) -> Option<i32> {
    let q: Vec<char> = query
        .chars()
        .flat_map(|c| c.to_lowercase())
        .filter(|c| !c.is_whitespace())
        .collect();
    if q.is_empty() {
        return Some(1);
    }
    let c: Vec<char> = candidate.chars().flat_map(|ch| ch.to_lowercase()).collect();
    if c.is_empty() {
        return None;
    }
    let cand: String = c.iter().collect();
    let query_s: String = q.iter().collect();
    if cand.starts_with(&query_s) {
        return Some(1_000 + query_s.len() as i32);
    }
    if cand.contains(&query_s) {
        return Some(700 + query_s.len() as i32);
    }
    let mut qi = 0usize;
    let mut last = None;
    let mut gaps = 0i32;
    let mut consecutive = 0i32;
    for (i, ch) in c.iter().enumerate() {
        if qi < q.len() && *ch == q[qi] {
            if let Some(prev) = last {
                if i == prev + 1 {
                    consecutive += 1;
                } else {
                    gaps += (i - prev) as i32;
                }
            }
            last = Some(i);
            qi += 1;
        }
    }
    if qi == q.len() {
        Some(300 + consecutive * 8 - gaps)
    } else {
        None
    }
}

fn command(title: &str, subtitle: &str, action: PaletteAction) -> PaletteItem {
    PaletteItem {
        kind: PaletteKind::Command,
        title: title.into(),
        subtitle: subtitle.into(),
        action,
        score: 0,
    }
}

pub fn palette_items(session: &BrowserSession) -> Vec<PaletteItem> {
    let mut items = vec![
        command("New Tab", "Ctrl+T", PaletteAction::NewTab),
        command(
            "New Personal Tab",
            "Open a tab in the Personal container",
            PaletteAction::NewPersonalTab,
        ),
        command(
            "New Work Tab",
            "Open a tab in the Work container",
            PaletteAction::NewWorkTab,
        ),
        command(
            "New Shopping Tab",
            "Open a tab in the Shopping container",
            PaletteAction::NewShoppingTab,
        ),
        command("New Window", "Ctrl+N", PaletteAction::NewWindow),
        command(
            "New Private Window",
            "Ctrl+Shift+N",
            PaletteAction::NewPrivateWindow,
        ),
        command("Library", "Ctrl+Shift+O", PaletteAction::OpenLibrary),
        command("History", "Ctrl+H", PaletteAction::OpenHistory),
        command(
            "Boosts",
            "Per-site CSS and optional JS",
            PaletteAction::OpenBoosts,
        ),
        command(
            "Keyboard Shortcuts",
            "Edit keybindings",
            PaletteAction::OpenShortcuts,
        ),
        command("Close Tab", "Ctrl+W", PaletteAction::CloseTab),
        command(
            "Reopen Closed Tab",
            "Ctrl+Shift+T",
            PaletteAction::ReopenClosedTab,
        ),
        command(
            "Unload Tab",
            "Sleep the active tab",
            PaletteAction::UnloadTab,
        ),
        command(
            "Unload Other Tabs",
            "Sleep background tabs",
            PaletteAction::UnloadOtherTabs,
        ),
        command(
            "Toggle Compact Mode",
            "Ctrl+B",
            PaletteAction::ToggleCompactMode,
        ),
        command(
            "Split View Vertical",
            "Ctrl+Alt+V",
            PaletteAction::SplitVertical,
        ),
        command(
            "Split View Horizontal",
            "Ctrl+Alt+H",
            PaletteAction::SplitHorizontal,
        ),
        command(
            "Split View 2x2 Grid",
            "Ctrl+Alt+G",
            PaletteAction::SplitGrid,
        ),
        command(
            "Swap Panes",
            "Swap the first two Split View panes",
            PaletteAction::SwapPanes,
        ),
        command("Unsplit", "Ctrl+Alt+U", PaletteAction::Unsplit),
        command(
            "Copy Current URL",
            "Ctrl+Shift+C",
            PaletteAction::CopyCurrentUrl,
        ),
        command("Toggle Bookmark", "Ctrl+D", PaletteAction::ToggleBookmark),
        command("Open Downloads", "Ctrl+J", PaletteAction::OpenDownloads),
        command(
            "Open Settings",
            "Browser settings",
            PaletteAction::OpenSettings,
        ),
        command(
            "Shield",
            "Adblock and tracker protection for this tab",
            PaletteAction::OpenShield,
        ),
        command("Ask Gork", "Ctrl+Shift+A", PaletteAction::AskGork),
        command(
            "Ask Gork about selection",
            "Alt+G",
            PaletteAction::AskGorkAboutSelection,
        ),
        command("Send Feedback", "Ctrl+Shift+F", PaletteAction::SendFeedback),
        command(
            "Mute/Unmute Active Tab",
            "Toggle tab audio",
            PaletteAction::ToggleMuteActiveTab,
        ),
        command(
            "Picture-in-Picture",
            "Float the active video",
            PaletteAction::PictureInPicture,
        ),
        command(
            "Create New Workspace",
            "Add a workspace",
            PaletteAction::CreateWorkspace,
        ),
        command(
            "Rename Current Workspace",
            session.workspace_name(),
            PaletteAction::RenameWorkspace,
        ),
    ];
    for (index, workspace) in session.workspaces.iter().enumerate() {
        items.push(PaletteItem {
            kind: PaletteKind::Workspace,
            title: format!("Switch to {}", workspace.name),
            subtitle: workspace.icon.clone(),
            action: PaletteAction::SwitchWorkspace(index),
            score: 0,
        });
        let tabs = if index == session.active_workspace {
            session.tabs.as_slice()
        } else {
            workspace.tabs.as_slice()
        };
        for tab in tabs {
            items.push(PaletteItem {
                kind: PaletteKind::Tab,
                title: if tab.title.is_empty() {
                    tab.url.clone()
                } else {
                    tab.title.clone()
                },
                subtitle: format!("{} · {}", workspace.name, tab.url),
                action: PaletteAction::JumpTab {
                    tab_id: tab.id.0,
                    workspace_index: index,
                },
                score: 0,
            });
        }
    }
    items
}
