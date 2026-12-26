use std::time::Duration;

/// Default idle threshold before an inactive tab is unloaded.
pub const DEFAULT_IDLE_SLEEP: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabSleepState {
    Awake,
    Idle { idle_for: Duration },
    Sleeping,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabSleepEvent {
    Focused,
    Blurred,
    Tick { elapsed: Duration },
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabSleepPolicy {
    pub idle_threshold: Duration,
}

impl Default for TabSleepPolicy {
    fn default() -> Self {
        Self {
            idle_threshold: DEFAULT_IDLE_SLEEP,
        }
    }
}

impl TabSleepPolicy {
    pub fn transition(self, state: TabSleepState, event: TabSleepEvent) -> TabSleepState {
        match (state, event) {
            (_, TabSleepEvent::Closed) => TabSleepState::Sleeping,
            (_, TabSleepEvent::Focused) => TabSleepState::Awake,
            (TabSleepState::Awake, TabSleepEvent::Blurred) => TabSleepState::Idle {
                idle_for: Duration::ZERO,
            },
            (TabSleepState::Idle { idle_for }, TabSleepEvent::Blurred) => {
                TabSleepState::Idle { idle_for }
            }
            (TabSleepState::Sleeping, TabSleepEvent::Blurred) => TabSleepState::Sleeping,
            (TabSleepState::Awake, TabSleepEvent::Tick { .. }) => TabSleepState::Awake,
            (TabSleepState::Idle { idle_for }, TabSleepEvent::Tick { elapsed }) => {
                let idle_for = idle_for.saturating_add(elapsed);
                if idle_for >= self.idle_threshold {
                    TabSleepState::Sleeping
                } else {
                    TabSleepState::Idle { idle_for }
                }
            }
            (TabSleepState::Sleeping, TabSleepEvent::Tick { .. }) => TabSleepState::Sleeping,
        }
    }

    pub fn should_unload(self, state: TabSleepState) -> bool {
        matches!(state, TabSleepState::Sleeping)
    }
}

/// Snapshot preserved across unload so a sleeping tab can wake cleanly.
#[derive(Debug, Clone, PartialEq)]
pub struct SleepingTabSnapshot {
    pub url: String,
    pub title: String,
    pub favicon_png: Option<Vec<u8>>,
    pub scroll_x: f64,
    pub scroll_y: f64,
}
