use gork_core_types::{
    build_crash_payload, build_feedback_payload, redact_text, CrashReportDraft, EnvironmentInfo,
    FeedbackCategory, FeedbackDraft, ReportKind, SendIntent,
};

fn env() -> EnvironmentInfo {
    EnvironmentInfo {
        app_version: "0.1.0".into(),
        build_sha: "deadbeef".into(),
        windows_version: "Windows 11".into(),
        webkit_version: "PORT=Win stub".into(),
    }
}

#[test]
fn payload_preview_does_not_authorize_send() {
    let draft = FeedbackDraft {
        category: FeedbackCategory::Bug,
        summary: "Omnibar clips".into(),
        details: "At 150% DPI".into(),
        include_environment: true,
        environment: Some(env()),
        current_url: Some("https://example.com".into()),
        ..FeedbackDraft::default()
    };
    let payload = build_feedback_payload(&draft);
    assert_eq!(payload.schema_version, 1);
    assert_eq!(payload.report_type, ReportKind::Feedback);
    assert!(
        payload.active_url.is_none(),
        "URL is opt-in and off by default"
    );
    assert!(!SendIntent::preview_only().may_transmit());
    assert!(SendIntent::user_clicked_send().may_transmit());
    let preview = payload.to_pretty_json();
    assert!(preview.contains("\"schema_version\": 1"));
    assert!(preview.contains("Omnibar clips"));
}

#[test]
fn optional_url_is_included_only_when_checked() {
    let mut draft = FeedbackDraft {
        summary: "broken".into(),
        include_url: true,
        current_url: Some("https://example.com/page".into()),
        ..FeedbackDraft::default()
    };
    let payload = build_feedback_payload(&draft);
    assert_eq!(
        payload.active_url.as_deref(),
        Some("https://example.com/page")
    );

    draft.include_url = false;
    assert!(build_feedback_payload(&draft).active_url.is_none());
}

#[test]
fn redacts_cookies_authorization_and_passwords() {
    let raw = "Cookie: sid=secret\nAuthorization: Bearer abc\npassword=hunter2\nnote=ok";
    let redacted = redact_text(raw);
    assert!(!redacted.contains("secret"));
    assert!(!redacted.contains("Bearer abc"));
    assert!(!redacted.contains("hunter2"));
    assert!(redacted.contains("note=ok"));
}

#[test]
fn crash_payload_omits_url_unless_opted_in() {
    let draft = CrashReportDraft {
        timestamp: "2026-12-26T00:00:00Z".into(),
        faulting_module: "gork_backend.dll".into(),
        stack_summary: "frame0".into(),
        note: "clicked reload".into(),
        include_url: false,
        last_active_url: Some("https://private.example/mail".into()),
        environment: Some(env()),
    };
    let payload = build_crash_payload(&draft);
    assert_eq!(payload.report_type, ReportKind::Crash);
    assert!(payload.active_url.is_none());
    assert_eq!(payload.faulting_module.as_deref(), Some("gork_backend.dll"));
}
