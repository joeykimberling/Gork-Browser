//! Ask Gork state, prompt construction, and the Grok sign-in gate.
//!
//! This module is platform-independent: it never opens sockets, never stores
//! passwords, and never attaches page context unless the user is in This Page
//! mode and has explicitly submitted.

use serde::{Deserialize, Serialize};

/// Hard cap for extracted page text attached to a This Page prompt.
pub const ASK_GORK_MAX_PAGE_CHARS: usize = 16_384;
/// Bound on the active tab title copied into a This Page prompt.
pub const ASK_GORK_MAX_TITLE_CHARS: usize = 512;
/// Bound on the active tab URL copied into a This Page prompt.
pub const ASK_GORK_MAX_URL_CHARS: usize = 2_048;
/// Bound on the free-text question the user types.
pub const ASK_GORK_MAX_QUESTION_CHARS: usize = 4_096;

pub const GROK_SIGN_IN_URL: &str = "https://grok.com";
pub const ASK_GORK_SESSION_FILE: &str = "ask_gork_session.json";

/// Sentinel callback id for the dedicated Grok session view.
pub const ASK_GORK_CALLBACK_TAB_ID: u64 = u64::MAX - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AskGorkMode {
    /// Summarization and Q&A grounded in the active tab.
    #[default]
    ThisPage,
    /// Open Q&A with no page context attached.
    General,
}

impl AskGorkMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::ThisPage => "This Page",
            Self::General => "General",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::ThisPage => Self::General,
            Self::General => Self::ThisPage,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GrokAuthState {
    #[default]
    SignedOut,
    SignedIn,
}

impl GrokAuthState {
    pub const fn is_signed_in(self) -> bool {
        matches!(self, Self::SignedIn)
    }
}

/// Local-only Grok session flag. Never stores passwords or tokens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct GrokSessionRecord {
    #[serde(default)]
    pub signed_in: bool,
}

impl GrokSessionRecord {
    pub fn auth_state(&self) -> GrokAuthState {
        if self.signed_in {
            GrokAuthState::SignedIn
        } else {
            GrokAuthState::SignedOut
        }
    }

    pub fn from_auth(auth: GrokAuthState) -> Self {
        Self {
            signed_in: auth.is_signed_in(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PageContext {
    pub title: String,
    pub url: String,
    pub excerpt: String,
}

impl PageContext {
    pub fn bounded(title: &str, url: &str, excerpt: &str) -> Self {
        Self {
            title: truncate_chars(title, ASK_GORK_MAX_TITLE_CHARS),
            url: truncate_chars(url, ASK_GORK_MAX_URL_CHARS),
            excerpt: truncate_chars(excerpt, ASK_GORK_MAX_PAGE_CHARS),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskGorkSubmitKind {
    Question,
    SummarizePage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AskGorkSubmitError {
    SignedOut,
    EmptyQuestion,
    SummarizeRequiresThisPage,
}

impl AskGorkSubmitError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::SignedOut => "Sign in to Grok before sending a prompt.",
            Self::EmptyQuestion => "Type a question before submitting.",
            Self::SummarizeRequiresThisPage => "Summarize Page is available in This Page mode.",
        }
    }
}

/// User-visible Ask Gork dropdown state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskGorkState {
    pub open: bool,
    pub mode: AskGorkMode,
    pub auth: GrokAuthState,
    pub question: String,
    pub page: Option<PageContext>,
    pub last_prompt: Option<String>,
    pub status: String,
}

impl Default for AskGorkState {
    fn default() -> Self {
        Self {
            open: false,
            mode: AskGorkMode::ThisPage,
            auth: GrokAuthState::SignedOut,
            question: String::new(),
            page: None,
            last_prompt: None,
            status: signed_out_status(),
        }
    }
}

impl AskGorkState {
    pub fn open_dropdown(&mut self) {
        self.open = true;
        self.refresh_status();
    }

    pub fn dismiss(&mut self) {
        self.open = false;
        self.question.clear();
        self.last_prompt = None;
        self.refresh_status();
    }

    pub fn set_mode(&mut self, mode: AskGorkMode) {
        self.mode = mode;
        if mode == AskGorkMode::General {
            self.page = None;
        }
        self.refresh_status();
    }

    pub fn set_question(&mut self, question: impl Into<String>) {
        self.question = truncate_chars(&question.into(), ASK_GORK_MAX_QUESTION_CHARS);
    }

    pub fn set_auth(&mut self, auth: GrokAuthState) {
        self.auth = auth;
        self.refresh_status();
    }

    pub fn mark_signed_in(&mut self) {
        self.set_auth(GrokAuthState::SignedIn);
    }

    pub fn mark_signed_out(&mut self) {
        self.set_auth(GrokAuthState::SignedOut);
        self.last_prompt = None;
    }

    /// Attach extracted page context. Ignored in General mode.
    pub fn attach_page_context(&mut self, title: &str, url: &str, excerpt: &str) {
        if self.mode != AskGorkMode::ThisPage {
            self.page = None;
            return;
        }
        self.page = Some(PageContext::bounded(title, url, excerpt));
    }

    pub fn should_extract_page_context(&self) -> bool {
        self.open && self.mode == AskGorkMode::ThisPage
    }

    pub fn try_submit_question(&mut self) -> Result<String, AskGorkSubmitError> {
        self.build_submission(AskGorkSubmitKind::Question)
    }

    pub fn try_summarize_page(&mut self) -> Result<String, AskGorkSubmitError> {
        self.build_submission(AskGorkSubmitKind::SummarizePage)
    }

    fn build_submission(&mut self, kind: AskGorkSubmitKind) -> Result<String, AskGorkSubmitError> {
        if !self.auth.is_signed_in() {
            return Err(AskGorkSubmitError::SignedOut);
        }
        let prompt = match kind {
            AskGorkSubmitKind::Question => {
                let question = self.question.trim();
                if question.is_empty() {
                    return Err(AskGorkSubmitError::EmptyQuestion);
                }
                build_question_prompt(self.mode, question, self.page.as_ref())
            }
            AskGorkSubmitKind::SummarizePage => {
                if self.mode != AskGorkMode::ThisPage {
                    return Err(AskGorkSubmitError::SummarizeRequiresThisPage);
                }
                build_summarize_prompt(self.page.as_ref())
            }
        };
        self.last_prompt = Some(prompt.clone());
        self.status = "Prompt sent to the Grok session.".into();
        Ok(prompt)
    }

    fn refresh_status(&mut self) {
        self.status = if self.auth.is_signed_in() {
            match self.mode {
                AskGorkMode::ThisPage => {
                    "This Page — questions stay grounded in the active tab.".into()
                }
                AskGorkMode::General => "General — no page context is attached.".into(),
            }
        } else {
            signed_out_status()
        };
    }
}

pub fn signed_out_status() -> String {
    "Sign in to Grok to use Ask Gork.".into()
}

/// Build a Q&A prompt. General mode never includes title, URL, or excerpt.
pub fn build_question_prompt(
    mode: AskGorkMode,
    question: &str,
    page: Option<&PageContext>,
) -> String {
    let question = truncate_chars(question.trim(), ASK_GORK_MAX_QUESTION_CHARS);
    match mode {
        AskGorkMode::General => question,
        AskGorkMode::ThisPage => {
            let empty = PageContext::default();
            let page = page.unwrap_or(&empty);
            format!(
                "Answer the question using only the current page context.\nTitle: {}\nURL: {}\nPage excerpt:\n{}\n\nQuestion: {}",
                truncate_chars(&page.title, ASK_GORK_MAX_TITLE_CHARS),
                truncate_chars(&page.url, ASK_GORK_MAX_URL_CHARS),
                truncate_chars(&page.excerpt, ASK_GORK_MAX_PAGE_CHARS),
                question
            )
        }
    }
}

/// Build the This Page "Summarize Page" prompt.
pub fn build_summarize_prompt(page: Option<&PageContext>) -> String {
    let empty = PageContext::default();
    let page = page.unwrap_or(&empty);
    format!(
        "Summarize this page clearly and concisely.\nTitle: {}\nURL: {}\nPage excerpt:\n{}",
        truncate_chars(&page.title, ASK_GORK_MAX_TITLE_CHARS),
        truncate_chars(&page.url, ASK_GORK_MAX_URL_CHARS),
        truncate_chars(&page.excerpt, ASK_GORK_MAX_PAGE_CHARS)
    )
}

/// Truncate on Unicode scalar values so a cut never splits a `char`.
pub fn truncate_chars(input: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    match input.char_indices().nth(max_chars) {
        Some((idx, _)) => input[..idx].to_string(),
        None => input.to_string(),
    }
}

pub fn session_record_json(auth: GrokAuthState) -> String {
    serde_json::to_string(&GrokSessionRecord::from_auth(auth)).unwrap_or_else(|_| "{}".into())
}

pub fn parse_session_record(json: &str) -> GrokSessionRecord {
    serde_json::from_str(json).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_switch_clears_page_context_in_general() {
        let mut state = AskGorkState::default();
        state.open_dropdown();
        state.attach_page_context("Docs", "https://example.com", "Hello page");
        assert!(state.page.is_some());
        state.set_mode(AskGorkMode::General);
        assert_eq!(state.mode, AskGorkMode::General);
        assert!(state.page.is_none());
        state.attach_page_context("Docs", "https://example.com", "Hello page");
        assert!(state.page.is_none());
        state.set_mode(AskGorkMode::ThisPage);
        assert_eq!(state.mode.label(), "This Page");
    }

    #[test]
    fn general_prompt_never_includes_page_context() {
        let page = PageContext::bounded("Secret Title", "https://secret.example", "secret body");
        let prompt = build_question_prompt(AskGorkMode::General, "What is 2+2?", Some(&page));
        assert_eq!(prompt, "What is 2+2?");
        assert!(!prompt.contains("Secret Title"));
        assert!(!prompt.contains("https://secret.example"));
        assert!(!prompt.contains("secret body"));
        assert!(!prompt.contains("Title:"));
        assert!(!prompt.contains("URL:"));
        assert!(!prompt.contains("Page excerpt"));
    }

    #[test]
    fn this_page_prompt_includes_bounded_title_url_excerpt() {
        let page = PageContext::bounded("Docs", "https://example.com/docs", "Visible text");
        let prompt = build_question_prompt(AskGorkMode::ThisPage, "What is this?", Some(&page));
        assert!(prompt.contains("Title: Docs"));
        assert!(prompt.contains("URL: https://example.com/docs"));
        assert!(prompt.contains("Visible text"));
        assert!(prompt.contains("Question: What is this?"));
    }

    #[test]
    fn summarize_page_prompt_uses_extracted_context() {
        let page = PageContext::bounded("News", "https://example.com/news", "Lead paragraph");
        let prompt = build_summarize_prompt(Some(&page));
        assert!(prompt.starts_with("Summarize this page"));
        assert!(prompt.contains("Title: News"));
        assert!(prompt.contains("URL: https://example.com/news"));
        assert!(prompt.contains("Lead paragraph"));
        assert!(!prompt.contains("Question:"));
    }

    #[test]
    fn sign_in_gate_blocks_submit_and_summarize_while_signed_out() {
        let mut state = AskGorkState::default();
        state.open_dropdown();
        state.attach_page_context("Docs", "https://example.com", "Body");
        state.set_question("Summarize?");
        assert_eq!(
            state.try_submit_question(),
            Err(AskGorkSubmitError::SignedOut)
        );
        assert_eq!(
            state.try_summarize_page(),
            Err(AskGorkSubmitError::SignedOut)
        );
        assert!(state.last_prompt.is_none());
    }

    #[test]
    fn signed_in_submit_builds_prompt_only_after_explicit_call() {
        let mut state = AskGorkState::default();
        state.open_dropdown();
        state.mark_signed_in();
        state.attach_page_context("Docs", "https://example.com", "Body");
        state.set_question("What is this page?");
        let prompt = state.try_submit_question().expect("signed-in submit");
        assert!(prompt.contains("What is this page?"));
        assert_eq!(state.last_prompt.as_deref(), Some(prompt.as_str()));
    }

    #[test]
    fn session_record_never_persists_passwords() {
        let json = session_record_json(GrokAuthState::SignedIn);
        assert!(json.contains("signed_in"));
        assert!(!json.to_ascii_lowercase().contains("password"));
        assert!(!json.to_ascii_lowercase().contains("passwd"));
        assert!(!json.to_ascii_lowercase().contains("secret"));
        let parsed = parse_session_record(&json);
        assert!(parsed.signed_in);
        let signed_out = parse_session_record(r#"{"signed_in":false,"password":"nope"}"#);
        assert!(!signed_out.signed_in);
    }

    #[test]
    fn truncation_is_bounded_and_char_safe() {
        let excerpt = "α".repeat(ASK_GORK_MAX_PAGE_CHARS + 25);
        let page = PageContext::bounded("t", "https://example.com", &excerpt);
        assert_eq!(page.excerpt.chars().count(), ASK_GORK_MAX_PAGE_CHARS);
        assert!(page.excerpt.is_char_boundary(page.excerpt.len()));
        assert_eq!(truncate_chars("abcdef", 3), "abc");
        assert_eq!(truncate_chars("你好世界", 2), "你好");
        assert_eq!(truncate_chars("abc", 0), "");
    }

    #[test]
    fn extraction_is_this_page_only() {
        let mut state = AskGorkState::default();
        assert!(!state.should_extract_page_context());
        state.open_dropdown();
        assert!(state.should_extract_page_context());
        state.set_mode(AskGorkMode::General);
        assert!(!state.should_extract_page_context());
    }
}
