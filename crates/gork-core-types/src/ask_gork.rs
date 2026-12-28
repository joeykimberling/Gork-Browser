//! Ask Gork state, prompt construction, and the Grok sign-in gate.
//!
//! This module is platform-independent: it never opens sockets, never stores
//! passwords, and never attaches page context unless the user is in This Page
//! mode and has explicitly submitted.

use percent_encoding::{utf8_percent_encode, AsciiSet, CONTROLS};
use serde::{Deserialize, Serialize};

use std::collections::HashMap;

use crate::layout::ContentRect;
use crate::tabs::{BrowserSession, TabId};

/// Hard cap for extracted page text attached to a This Page prompt.
pub const ASK_GORK_MAX_PAGE_CHARS: usize = 16_384;
/// Bound on the active tab title copied into a This Page prompt.
pub const ASK_GORK_MAX_TITLE_CHARS: usize = 512;
/// Bound on the active tab URL copied into a This Page prompt.
pub const ASK_GORK_MAX_URL_CHARS: usize = 2_048;
/// Bound on the free-text question the user types.
pub const ASK_GORK_MAX_QUESTION_CHARS: usize = 4_096;
/// Bound on selected page text attached as quoted context.
pub const ASK_GORK_MAX_SELECTION_CHARS: usize = 4_096;
/// Last N conversation turns kept per tab, in memory only.
pub const ASK_GORK_HISTORY_TURN_CAP: usize = 20;

pub const GROK_SIGN_IN_URL: &str = "https://grok.com";
pub const GROK_QUERY_URL_MAX_BYTES: usize = 1_800;
pub const ASK_GORK_SESSION_FILE: &str = "ask_gork_session.json";

const GROK_QUERY_ENCODE: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'&')
    .add(b'+')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'`')
    .add(b'{')
    .add(b'}');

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
    pub selection: Option<String>,
    pub streaming: bool,
    pub response: String,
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
            selection: None,
            streaming: false,
            response: String::new(),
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
        self.selection = None;
        self.streaming = false;
        self.refresh_status();
    }

    pub fn attach_selection(&mut self, selected: &str) {
        let quoted = format_selection_context(selected);
        if quoted.is_empty() {
            self.selection = None;
        } else {
            self.selection = Some(quoted);
        }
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
                build_question_prompt_with_selection(
                    self.mode,
                    question,
                    self.page.as_ref(),
                    self.selection.as_deref(),
                )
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

/// Quote selected page text for Ask Gork. Empty selections produce no context.
pub fn format_selection_context(selected: &str) -> String {
    let trimmed = selected.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    format!(
        "Selected text:\n\"{}\"",
        truncate_chars(trimmed, ASK_GORK_MAX_SELECTION_CHARS)
    )
}

pub fn build_question_prompt_with_selection(
    mode: AskGorkMode,
    question: &str,
    page: Option<&PageContext>,
    selection: Option<&str>,
) -> String {
    let mut prompt = build_question_prompt(mode, question, page);
    if let Some(selection) = selection {
        let quoted = if selection.starts_with("Selected text:") {
            selection.to_string()
        } else {
            format_selection_context(selection)
        };
        if !quoted.is_empty() {
            prompt.push_str("\n\n");
            prompt.push_str(&quoted);
        }
    }
    prompt
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskMessage {
    pub role: String,
    pub content: String,
}

/// In-memory Ask Gork history keyed by tab. Never written to disk.
#[derive(Debug, Clone, Default)]
pub struct AskGorkMemory {
    by_tab: HashMap<u64, Vec<AskMessage>>,
}

impl AskGorkMemory {
    pub fn history(&self, tab_id: TabId) -> &[AskMessage] {
        self.by_tab.get(&tab_id.0).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn push_turn(&mut self, tab_id: TabId, user: &str, assistant: &str) {
        let entry = self.by_tab.entry(tab_id.0).or_default();
        entry.push(AskMessage {
            role: "user".into(),
            content: user.to_string(),
        });
        entry.push(AskMessage {
            role: "assistant".into(),
            content: assistant.to_string(),
        });
        let cap = ASK_GORK_HISTORY_TURN_CAP * 2;
        if entry.len() > cap {
            let drop = entry.len() - cap;
            entry.drain(0..drop);
        }
    }

    pub fn clear_tab(&mut self, tab_id: TabId) {
        self.by_tab.remove(&tab_id.0);
    }

    pub fn clear_tabs(&mut self, tab_ids: impl IntoIterator<Item = TabId>) {
        for tab_id in tab_ids {
            self.clear_tab(tab_id);
        }
    }

    pub fn clear_all(&mut self) {
        self.by_tab.clear();
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SseParser {
    buffer: String,
}

impl SseParser {
    pub fn push(&mut self, chunk: &str) -> Vec<String> {
        self.buffer.push_str(chunk);
        let mut deltas = Vec::new();
        while let Some(index) = self.buffer.find('\n') {
            let mut line = self.buffer[..index].to_string();
            self.buffer.drain(..=index);
            if line.ends_with('\r') {
                line.pop();
            }
            if let Some(delta) = sse_line_delta(&line) {
                deltas.push(delta);
            }
        }
        deltas
    }

    pub fn finish(&mut self) -> Vec<String> {
        if self.buffer.is_empty() {
            return Vec::new();
        }
        let line = std::mem::take(&mut self.buffer);
        sse_line_delta(line.trim_end_matches('\r'))
            .into_iter()
            .collect()
    }
}

/// Reassembles UTF-8 split across transport chunks. Incomplete trailing bytes
/// stay buffered until the next chunk completes the character.
#[derive(Debug, Default)]
pub struct Utf8ChunkDecoder {
    pending: Vec<u8>,
}

impl Utf8ChunkDecoder {
    pub fn push(&mut self, chunk: &[u8]) -> String {
        self.pending.extend_from_slice(chunk);
        let mut out = String::new();
        loop {
            match std::str::from_utf8(&self.pending) {
                Ok(text) => {
                    out.push_str(text);
                    self.pending.clear();
                    break;
                }
                Err(err) => {
                    let valid = err.valid_up_to();
                    if valid > 0 {
                        out.push_str(std::str::from_utf8(&self.pending[..valid]).unwrap_or(""));
                    }
                    match err.error_len() {
                        Some(len) => {
                            self.pending.drain(..valid + len);
                        }
                        None => {
                            self.pending.drain(..valid);
                            break;
                        }
                    }
                }
            }
        }
        out
    }
}

pub fn ask_gork_apply_script(state: &AskGorkState, history: &[AskMessage], dark: bool) -> String {
    let mode = match state.mode {
        AskGorkMode::General => "general",
        AskGorkMode::ThisPage => "this-page",
    };
    let payload = serde_json::json!({
        "dark": dark,
        "signedIn": state.auth.is_signed_in(),
        "mode": mode,
        "question": state.question,
        "status": state.status,
        "response": state.response,
        "selection": state.selection.clone().unwrap_or_default(),
        "history": history,
        "streaming": state.streaming,
    });
    format!(
        "window.gorkAskApply && window.gorkAskApply({});",
        serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into())
    )
}

pub fn sse_line_delta(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with(':') {
        return None;
    }
    let payload = trimmed.strip_prefix("data:")?.trim();
    if payload.is_empty() || payload == "[DONE]" {
        return None;
    }
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(payload) {
        if let Some(text) = value
            .pointer("/choices/0/delta/content")
            .and_then(|v| v.as_str())
        {
            return Some(text.to_string());
        }
        if let Some(text) = value.get("delta").and_then(|v| v.as_str()) {
            return Some(text.to_string());
        }
        if let Some(text) = value.get("content").and_then(|v| v.as_str()) {
            return Some(text.to_string());
        }
        if let Some(text) = value.get("text").and_then(|v| v.as_str()) {
            return Some(text.to_string());
        }
    }
    Some(payload.to_string())
}

/// Extract assistant text from a non-streaming JSON body.
pub fn parse_non_streaming_response(body: &str) -> String {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(text) = value
            .pointer("/choices/0/message/content")
            .and_then(|v| v.as_str())
        {
            return text.to_string();
        }
        if let Some(text) = value.get("content").and_then(|v| v.as_str()) {
            return text.to_string();
        }
        if let Some(text) = value.get("text").and_then(|v| v.as_str()) {
            return text.to_string();
        }
    }
    body.to_string()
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

/// Build a Grok navigation URL for a fresh tab. Short prompts use `?q=`;
/// anything that would exceed the safe URL length falls back to grok.com.
pub fn grok_prompt_url(prompt: &str) -> String {
    let encoded = utf8_percent_encode(prompt, GROK_QUERY_ENCODE).to_string();
    let url = format!("{GROK_SIGN_IN_URL}/?q={encoded}");
    if url.len() <= GROK_QUERY_URL_MAX_BYTES {
        url
    } else {
        GROK_SIGN_IN_URL.to_string()
    }
}

pub fn url_is_grok(url: &str) -> bool {
    let trimmed = url.trim();
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(trimmed);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    host.eq_ignore_ascii_case("grok.com") || host.eq_ignore_ascii_case("www.grok.com")
}

pub fn find_grok_tab(session: &BrowserSession) -> Option<TabId> {
    session
        .tabs
        .iter()
        .find(|tab| url_is_grok(&tab.url))
        .map(|tab| tab.id)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrokHandoffPlan {
    /// Focus an existing grok.com tab and do not reload it.
    Reuse { tab_id: TabId },
    /// Open a fresh Grok tab at this URL.
    Open { url: String },
}

pub fn plan_grok_handoff(session: &BrowserSession, prompt: &str) -> GrokHandoffPlan {
    if let Some(tab_id) = find_grok_tab(session) {
        GrokHandoffPlan::Reuse { tab_id }
    } else {
        GrokHandoffPlan::Open {
            url: grok_prompt_url(prompt),
        }
    }
}

pub fn grok_handoff_status(plan: &GrokHandoffPlan) -> &'static str {
    match plan {
        GrokHandoffPlan::Reuse { .. } => "Focused Grok tab and copied prompt to clipboard",
        GrokHandoffPlan::Open { .. } => "Opened Grok tab and copied prompt to clipboard",
    }
}

/// Status shown when Windows clipboard copy fails after Ask Gork submit.
pub const ASK_GORK_CLIPBOARD_ERROR: &str =
    "Could not copy the prompt to the clipboard. The dropdown stayed open.";

/// Outcome of Ask Gork submit after the clipboard copy attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AskGorkDispatchResult {
    /// Clipboard copy failed; keep the dropdown open and show the error.
    ClipboardFailed,
    /// Prompt copied; focus or open the Grok tab, then dismiss the dropdown.
    HandedOff,
}

pub fn ask_gork_dispatch_after_clipboard(copied: bool) -> AskGorkDispatchResult {
    if copied {
        AskGorkDispatchResult::HandedOff
    } else {
        AskGorkDispatchResult::ClipboardFailed
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AskGorkButtonRects {
    pub summarize: Option<ContentRect>,
    pub sign_in: Option<ContentRect>,
    pub confirm_sign_in: Option<ContentRect>,
    pub submit: Option<ContentRect>,
}

fn dip_rect(x: i32, y: i32, width: i32, height: i32) -> ContentRect {
    ContentRect {
        x,
        y,
        width,
        height,
    }
}

fn rects_overlap(a: ContentRect, b: ContentRect) -> bool {
    a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y
}

/// DIP layout for Ask Gork action buttons. Hidden buttons are `None`.
pub fn ask_gork_button_rects(
    signed_in: bool,
    mode: AskGorkMode,
    show_session: bool,
) -> AskGorkButtonRects {
    let summarize = if signed_in && mode == AskGorkMode::ThisPage {
        Some(dip_rect(16, 78, 150, 28))
    } else {
        None
    };
    let sign_in = if !signed_in && !show_session {
        Some(dip_rect(16, 78, 168, 28))
    } else {
        None
    };
    let confirm_sign_in = if !signed_in && show_session {
        Some(dip_rect(16, 78, 150, 28))
    } else {
        None
    };
    let submit = if signed_in {
        Some(dip_rect(268, 116, 96, 28))
    } else {
        None
    };
    AskGorkButtonRects {
        summarize,
        sign_in,
        confirm_sign_in,
        submit,
    }
}

pub fn ask_gork_visible_button_overlap(rects: AskGorkButtonRects) -> bool {
    let visible: Vec<ContentRect> = [
        rects.summarize,
        rects.sign_in,
        rects.confirm_sign_in,
        rects.submit,
    ]
    .into_iter()
    .flatten()
    .collect();
    for (i, left) in visible.iter().enumerate() {
        for right in visible.iter().skip(i + 1) {
            if rects_overlap(*left, *right) {
                return true;
            }
        }
    }
    false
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
    fn grok_prompt_url_encodes_short_prompts_and_falls_back_when_long() {
        assert_eq!(grok_prompt_url("Hello"), "https://grok.com/?q=Hello");
        assert!(grok_prompt_url("a b").contains("%20"));
        let long = "x".repeat(GROK_QUERY_URL_MAX_BYTES);
        assert_eq!(grok_prompt_url(&long), GROK_SIGN_IN_URL);
    }

    #[test]
    fn grok_handoff_reuses_existing_tab_without_reload() {
        let mut session = BrowserSession::default();
        session.tabs[0].url = "https://kagi.com".into();
        let opened = plan_grok_handoff(&session, "Hello");
        assert_eq!(
            opened,
            GrokHandoffPlan::Open {
                url: "https://grok.com/?q=Hello".into()
            }
        );
        let grok = session.open_tab("https://grok.com/chat");
        let reused = plan_grok_handoff(&session, "Hello");
        assert_eq!(reused, GrokHandoffPlan::Reuse { tab_id: grok });
        assert_eq!(
            grok_handoff_status(&reused),
            "Focused Grok tab and copied prompt to clipboard"
        );
        assert_eq!(
            grok_handoff_status(&opened),
            "Opened Grok tab and copied prompt to clipboard"
        );
    }

    #[test]
    fn clipboard_failure_keeps_dropdown_and_success_hands_off() {
        assert_eq!(
            ask_gork_dispatch_after_clipboard(false),
            AskGorkDispatchResult::ClipboardFailed
        );
        assert_eq!(
            ask_gork_dispatch_after_clipboard(true),
            AskGorkDispatchResult::HandedOff
        );
        assert!(ASK_GORK_CLIPBOARD_ERROR.contains("clipboard"));
    }

    #[test]
    fn ask_gork_action_buttons_never_overlap() {
        for signed_in in [false, true] {
            for mode in [AskGorkMode::ThisPage, AskGorkMode::General] {
                for show_session in [false, true] {
                    let rects = ask_gork_button_rects(signed_in, mode, show_session);
                    assert!(
                        !ask_gork_visible_button_overlap(rects),
                        "overlap signed_in={signed_in} mode={mode:?} session={show_session}"
                    );
                    if !signed_in && mode == AskGorkMode::ThisPage {
                        assert!(rects.summarize.is_none());
                    }
                }
            }
        }
    }

    #[test]
    fn sse_parser_emits_incremental_deltas() {
        let mut parser = SseParser::default();
        let first = parser.push("data: {\"choices\":[{\"delta\":{\"content\":\"Hel\"}}]}\n");
        assert_eq!(first, vec!["Hel".to_string()]);
        let second =
            parser.push("data: {\"choices\":[{\"delta\":{\"content\":\"lo\"}}]}\n\ndata: [DONE]\n");
        assert_eq!(second, vec!["lo".to_string()]);
        assert!(parser.finish().is_empty());
        assert_eq!(
            parse_non_streaming_response(r#"{"choices":[{"message":{"content":"Hi"}}]}"#),
            "Hi"
        );
    }

    #[test]
    fn per_tab_history_is_isolated_and_cleared() {
        let mut memory = AskGorkMemory::default();
        let a = TabId(1);
        let b = TabId(2);
        memory.push_turn(a, "one", "alpha");
        memory.push_turn(b, "two", "beta");
        assert_eq!(memory.history(a).len(), 2);
        assert_eq!(memory.history(b)[1].content, "beta");
        memory.clear_tab(a);
        assert!(memory.history(a).is_empty());
        assert_eq!(memory.history(b).len(), 2);
        for i in 0..25 {
            memory.push_turn(b, &format!("q{i}"), &format!("a{i}"));
        }
        assert_eq!(memory.history(b).len(), ASK_GORK_HISTORY_TURN_CAP * 2);
        memory.clear_tab(b);
        assert!(memory.history(b).is_empty());
    }

    #[test]
    fn selection_context_is_quoted_and_bounded() {
        let quoted = format_selection_context("  hello world  ");
        assert_eq!(quoted, "Selected text:\n\"hello world\"");
        assert!(format_selection_context("   ").is_empty());
        let prompt = build_question_prompt_with_selection(
            AskGorkMode::General,
            "What is this?",
            None,
            Some("picked"),
        );
        assert!(prompt.contains("What is this?"));
        assert!(prompt.contains("Selected text:"));
        assert!(prompt.contains("picked"));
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
