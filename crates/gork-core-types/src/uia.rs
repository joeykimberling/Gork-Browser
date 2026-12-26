/// Stable Win32 UI Automation identifiers required by DESIGN_SPEC v2.1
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
}
