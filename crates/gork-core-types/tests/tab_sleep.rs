use std::time::Duration;

use gork_core_types::tab_sleep::SleepingTabSnapshot;
use gork_core_types::{TabSleepEvent, TabSleepPolicy, TabSleepState};

#[test]
fn inactive_tab_sleeps_after_threshold_and_wakes_on_focus() {
    let policy = TabSleepPolicy {
        idle_threshold: Duration::from_secs(10),
    };
    let mut state = TabSleepState::Awake;
    state = policy.transition(state, TabSleepEvent::Blurred);
    assert!(matches!(state, TabSleepState::Idle { .. }));

    state = policy.transition(
        state,
        TabSleepEvent::Tick {
            elapsed: Duration::from_secs(9),
        },
    );
    assert!(!policy.should_unload(state));

    state = policy.transition(
        state,
        TabSleepEvent::Tick {
            elapsed: Duration::from_secs(1),
        },
    );
    assert_eq!(state, TabSleepState::Sleeping);
    assert!(policy.should_unload(state));

    state = policy.transition(state, TabSleepEvent::Focused);
    assert_eq!(state, TabSleepState::Awake);
}

#[test]
fn focused_tab_never_sleeps_on_tick() {
    let policy = TabSleepPolicy {
        idle_threshold: Duration::from_secs(1),
    };
    let state = policy.transition(
        TabSleepState::Awake,
        TabSleepEvent::Tick {
            elapsed: Duration::from_secs(60),
        },
    );
    assert_eq!(state, TabSleepState::Awake);
}

#[test]
fn sleeping_snapshot_preserves_url_title_favicon_and_scroll() {
    let snapshot = SleepingTabSnapshot {
        url: "https://example.com/app".into(),
        title: "Example".into(),
        favicon_png: Some(vec![1, 2, 3]),
        scroll_x: 12.0,
        scroll_y: 480.0,
    };
    assert_eq!(snapshot.url, "https://example.com/app");
    assert_eq!(snapshot.title, "Example");
    assert_eq!(snapshot.favicon_png.as_deref(), Some(&[1, 2, 3][..]));
    assert_eq!(snapshot.scroll_y, 480.0);
}
