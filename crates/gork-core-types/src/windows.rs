//! Multi-window lifecycle accounting. Closing one window never quits the app
//! until the last top-level window is gone.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowKind {
    Main,
    Private,
    LittleGork,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowRecord {
    pub id: u64,
    pub kind: WindowKind,
    pub private_mode: bool,
    pub container_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WindowRegistry {
    windows: Vec<WindowRecord>,
    next_id: u64,
}

impl WindowRegistry {
    pub fn new() -> Self {
        Self {
            windows: Vec::new(),
            next_id: 1,
        }
    }

    pub fn open(&mut self, kind: WindowKind, private_mode: bool, container_id: &str) -> u64 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        self.windows.push(WindowRecord {
            id,
            kind,
            private_mode,
            container_id: container_id.to_string(),
        });
        id
    }

    pub fn close(&mut self, id: u64) -> CloseOutcome {
        self.windows.retain(|window| window.id != id);
        if self.windows.is_empty() {
            CloseOutcome::Quit
        } else {
            CloseOutcome::Continue
        }
    }

    pub fn len(&self) -> usize {
        self.windows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.windows.is_empty()
    }

    pub fn get(&self, id: u64) -> Option<&WindowRecord> {
        self.windows.iter().find(|window| window.id == id)
    }

    pub fn should_persist(&self, id: u64) -> bool {
        self.get(id)
            .map(|window| !window.private_mode)
            .unwrap_or(false)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseOutcome {
    Continue,
    Quit,
}

/// Promote a Little Gork window into a main window, preserving isolation flags.
pub fn promote_little_gork(record: &WindowRecord) -> WindowRecord {
    WindowRecord {
        id: record.id,
        kind: if record.private_mode {
            WindowKind::Private
        } else {
            WindowKind::Main
        },
        private_mode: record.private_mode,
        container_id: record.container_id.clone(),
    }
}
