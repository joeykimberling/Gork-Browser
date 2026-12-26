use serde::{Deserialize, Serialize};

use crate::telemetry::find_forbidden_markers;

const REDACTED: &str = "[redacted]";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportKind {
    Feedback,
    Crash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackCategory {
    #[default]
    Bug,
    SiteCompat,
    UiPolish,
    Idea,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvironmentInfo {
    pub app_version: String,
    pub build_sha: String,
    pub windows_version: String,
    pub webkit_version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FeedbackDraft {
    pub category: FeedbackCategory,
    pub summary: String,
    pub details: String,
    pub include_url: bool,
    pub current_url: Option<String>,
    pub include_screenshot: bool,
    pub include_environment: bool,
    pub include_logs: bool,
    pub log_tail: Option<String>,
    pub environment: Option<EnvironmentInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CrashReportDraft {
    pub timestamp: String,
    pub faulting_module: String,
    pub stack_summary: String,
    pub note: String,
    pub include_url: bool,
    pub last_active_url: Option<String>,
    pub environment: Option<EnvironmentInfo>,
}

/// Inspectable JSON payload. Building a payload never transmits it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedbackPayload {
    pub schema_version: u32,
    pub report_type: ReportKind,
    pub category: Option<FeedbackCategory>,
    pub summary: String,
    pub details: String,
    pub app_version: Option<String>,
    pub build_sha: Option<String>,
    pub windows_version: Option<String>,
    pub webkit_version: Option<String>,
    pub active_url: Option<String>,
    pub repro_notes: Option<String>,
    pub log_tail: Option<String>,
    pub crash_timestamp: Option<String>,
    pub faulting_module: Option<String>,
    pub stack_summary: Option<String>,
    pub screenshot_attached: bool,
}

impl FeedbackPayload {
    pub fn to_pretty_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string())
    }
}

/// User intent required before any network send. The payload builder never
/// consults this; the shell must refuse to POST unless `explicit_send` is true.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SendIntent {
    pub explicit_send: bool,
}

impl SendIntent {
    pub const fn preview_only() -> Self {
        Self {
            explicit_send: false,
        }
    }

    pub const fn user_clicked_send() -> Self {
        Self {
            explicit_send: true,
        }
    }

    pub fn may_transmit(self) -> bool {
        self.explicit_send
    }
}

pub fn build_feedback_payload(draft: &FeedbackDraft) -> FeedbackPayload {
    let env = if draft.include_environment {
        draft.environment.as_ref()
    } else {
        None
    };
    FeedbackPayload {
        schema_version: 1,
        report_type: ReportKind::Feedback,
        category: Some(draft.category),
        summary: redact_text(&draft.summary),
        details: redact_text(&draft.details),
        app_version: env.map(|e| e.app_version.clone()),
        build_sha: env.map(|e| e.build_sha.clone()),
        windows_version: env.map(|e| e.windows_version.clone()),
        webkit_version: env.map(|e| e.webkit_version.clone()),
        active_url: if draft.include_url {
            draft.current_url.as_deref().map(redact_text)
        } else {
            None
        },
        repro_notes: Some(redact_text(&draft.details)),
        log_tail: if draft.include_logs {
            draft.log_tail.as_deref().map(redact_text)
        } else {
            None
        },
        crash_timestamp: None,
        faulting_module: None,
        stack_summary: None,
        screenshot_attached: draft.include_screenshot,
    }
}

pub fn build_crash_payload(draft: &CrashReportDraft) -> FeedbackPayload {
    let env = draft.environment.as_ref();
    FeedbackPayload {
        schema_version: 1,
        report_type: ReportKind::Crash,
        category: None,
        summary: "Gork Browser closed unexpectedly.".to_string(),
        details: redact_text(&draft.note),
        app_version: env.map(|e| e.app_version.clone()),
        build_sha: env.map(|e| e.build_sha.clone()),
        windows_version: env.map(|e| e.windows_version.clone()),
        webkit_version: env.map(|e| e.webkit_version.clone()),
        active_url: if draft.include_url {
            draft.last_active_url.as_deref().map(redact_text)
        } else {
            None
        },
        repro_notes: Some(redact_text(&draft.note)),
        log_tail: None,
        crash_timestamp: Some(draft.timestamp.clone()),
        faulting_module: Some(redact_text(&draft.faulting_module)),
        stack_summary: Some(redact_text(&draft.stack_summary)),
        screenshot_attached: false,
    }
}

/// Strip secrets that must never leave the machine in a feedback payload.
pub fn redact_text(input: &str) -> String {
    let mut out = input.to_string();
    out = redact_header_line(&out, "authorization:");
    out = redact_header_line(&out, "cookie:");
    out = redact_header_line(&out, "set-cookie:");
    out = redact_assignment(&out, "password");
    out = redact_assignment(&out, "passwd");
    out
}

fn redact_header_line(input: &str, header: &str) -> String {
    input
        .lines()
        .map(|line| {
            if line.to_ascii_lowercase().starts_with(header) {
                format!("{} {REDACTED}", &line[..header.len()])
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn redact_assignment(input: &str, key: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let mut result = String::new();
    let mut rest = input;
    let mut rest_lower = lower.as_str();
    while let Some(idx) = rest_lower.find(key) {
        result.push_str(&rest[..idx + key.len()]);
        let after = &rest[idx + key.len()..];
        let after_lower = &rest_lower[idx + key.len()..];
        let trimmed = after_lower.trim_start();
        if trimmed.starts_with('=') || trimmed.starts_with(':') {
            result.push_str(&after[..after.len() - trimmed.len() + 1]);
            result.push_str(REDACTED);
            let skip = trimmed
                .find(|c: char| c.is_whitespace() || c == '&' || c == '"' || c == '\'')
                .unwrap_or(trimmed.len());
            rest = &after[after.len() - trimmed.len() + skip..];
            rest_lower = &after_lower[after_lower.len() - trimmed.len() + skip..];
        } else {
            rest = after;
            rest_lower = after_lower;
        }
    }
    result.push_str(rest);
    result
}

pub fn payload_contains_forbidden_telemetry(payload: &FeedbackPayload) -> bool {
    !find_forbidden_markers(&payload.to_pretty_json()).is_empty()
}
