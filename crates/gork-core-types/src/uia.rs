/// Stable Win32 UI Automation identifiers required by DESIGN_SPEC v2.4
/// and the Windows CI QA plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationId {
    OmnibarInput,
    VerticalTabStrip,
    HorizontalTabStrip,
    NewTabButton,
    TabLayoutToggle,
    FeedbackButton,
    FeedbackModal,
    FeedbackSendButton,
    CrashRecoveryBanner,
    CrashReportReviewButton,
    FloatingOmnibarModal,
    EssentialsGrid,
    GlassClaritySlider,
    AskGorkDropdown,
    AskGorkInput,
    AskGorkSignInButton,
    PasswordsDropdown,
}

impl AutomationId {
    pub const ALL: &'static [AutomationId] = &[
        Self::OmnibarInput,
        Self::VerticalTabStrip,
        Self::HorizontalTabStrip,
        Self::NewTabButton,
        Self::TabLayoutToggle,
        Self::FeedbackButton,
        Self::FeedbackModal,
        Self::FeedbackSendButton,
        Self::CrashRecoveryBanner,
        Self::CrashReportReviewButton,
        Self::FloatingOmnibarModal,
        Self::EssentialsGrid,
        Self::GlassClaritySlider,
        Self::AskGorkDropdown,
        Self::AskGorkInput,
        Self::AskGorkSignInButton,
        Self::PasswordsDropdown,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OmnibarInput => "OmnibarInput",
            Self::VerticalTabStrip => "VerticalTabStrip",
            Self::HorizontalTabStrip => "HorizontalTabStrip",
            Self::NewTabButton => "NewTabButton",
            Self::TabLayoutToggle => "TabLayoutToggle",
            Self::FeedbackButton => "FeedbackButton",
            Self::FeedbackModal => "FeedbackModal",
            Self::FeedbackSendButton => "FeedbackSendButton",
            Self::CrashRecoveryBanner => "CrashRecoveryBanner",
            Self::CrashReportReviewButton => "CrashReportReviewButton",
            Self::FloatingOmnibarModal => "FloatingOmnibarModal",
            Self::EssentialsGrid => "EssentialsGrid",
            Self::GlassClaritySlider => "GlassClaritySlider",
            Self::AskGorkDropdown => "AskGorkDropdown",
            Self::AskGorkInput => "AskGorkInput",
            Self::AskGorkSignInButton => "AskGorkSignInButton",
            Self::PasswordsDropdown => "PasswordsDropdown",
        }
    }
}

/// Stable Win32 control IDs (`GetDlgCtrlID`) for QA targeting.
pub mod control_id {
    pub const OMNIBAR_INPUT: i32 = 1001;
    pub const VERTICAL_TAB_STRIP: i32 = 1002;
    pub const HORIZONTAL_TAB_STRIP: i32 = 1003;
    pub const NEW_TAB_BUTTON: i32 = 1004;
    pub const TAB_LAYOUT_TOGGLE: i32 = 1005;
    pub const FEEDBACK_BUTTON: i32 = 1006;
    pub const FEEDBACK_MODAL: i32 = 1007;
    pub const FEEDBACK_SEND: i32 = 1008;
    pub const CRASH_RECOVERY_BANNER: i32 = 1009;
    pub const CRASH_REPORT_REVIEW: i32 = 1010;
    pub const BACK_BUTTON: i32 = 1011;
    pub const FORWARD_BUTTON: i32 = 1012;
    pub const RELOAD_BUTTON: i32 = 1013;
    pub const SIDEBAR_TOGGLE: i32 = 1014;
    pub const FLOATING_OMNIBAR: i32 = 1015;
    pub const ESSENTIALS_GRID: i32 = 1016;
    pub const GLASS_CLARITY: i32 = 1017;
    pub const SETTINGS_BUTTON: i32 = 1018;
    pub const FEEDBACK_CANCEL: i32 = 1019;
    pub const FEEDBACK_COPY: i32 = 1020;
    pub const FEEDBACK_SUMMARY: i32 = 1021;
    pub const FEEDBACK_DETAILS: i32 = 1022;
    pub const CRASH_SEND: i32 = 1023;
    pub const CRASH_COPY: i32 = 1024;
    pub const CRASH_DISMISS: i32 = 1025;
    pub const CRASH_NEVER: i32 = 1026;
    pub const PIN_ESSENTIAL: i32 = 1027;
    pub const ADBLOCK_TOGGLE: i32 = 1028;
    pub const ADBLOCK_REFRESH: i32 = 1029;
    pub const ADBLOCK_LIST_URL: i32 = 1030;
    pub const ADBLOCK_STATUS: i32 = 1031;
    pub const ASK_GORK_BUTTON: i32 = 1032;
    pub const ASK_GORK_DROPDOWN: i32 = 1033;
    pub const ASK_GORK_INPUT: i32 = 1034;
    pub const ASK_GORK_SIGN_IN: i32 = 1035;
    pub const ASK_GORK_SUBMIT: i32 = 1036;
    pub const ASK_GORK_SUMMARIZE: i32 = 1037;
    pub const ASK_GORK_MODE_THIS_PAGE: i32 = 1038;
    pub const ASK_GORK_MODE_GENERAL: i32 = 1039;
    pub const ASK_GORK_CONFIRM_SIGN_IN: i32 = 1040;
    pub const PASSWORDS_BUTTON: i32 = 1041;
    pub const PASSWORDS_DROPDOWN: i32 = 1042;
    pub const PASSWORDS_IMPORT_CSV: i32 = 1043;
    pub const PASSWORDS_CLEAR: i32 = 1044;
    pub const PASSWORDS_STATUS: i32 = 1045;
}
