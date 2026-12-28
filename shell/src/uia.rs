use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use gork_core_types::uia::AutomationId;
use gork_core_types::{may_return_uia_provider, HwndTeardownPhase};
use windows::core::implement;
use windows::core::w;
use windows::core::{IUnknown, BSTR, VARIANT};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{
    IInvokeProvider, IInvokeProvider_Impl, IRawElementProviderSimple,
    IRawElementProviderSimple_Impl, ProviderOptions, ProviderOptions_ServerSideProvider,
    UIA_AutomationIdPropertyId, UIA_ButtonControlTypeId, UIA_ControlTypePropertyId,
    UIA_EditControlTypeId, UIA_InvokePatternId, UIA_NamePropertyId, UIA_PaneControlTypeId,
    UIA_WindowControlTypeId, UiaDisconnectAllProviders, UiaHostProviderFromHwnd,
    UiaReturnRawElementProvider, UiaRootObjectId, UIA_PATTERN_ID, UIA_PROPERTY_ID,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, GetDlgCtrlID, GetParent, PostMessageW,
    RegisterClassW, SendMessageW, SetWindowLongPtrW, BN_CLICKED, CS_HREDRAW, CS_VREDRAW,
    GWLP_WNDPROC, HMENU, WM_COMMAND, WM_GETOBJECT, WM_KEYDOWN, WM_LBUTTONUP, WM_NCDESTROY,
    WNDCLASSW, WNDPROC, WS_CHILD, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT, WS_VISIBLE,
};

pub const WM_OMNIBAR_EDIT_KEY: u32 = 0x8053;

pub const FEEDBACK_BUTTON_CLASS: windows::core::PCWSTR = w!("GorkFeedbackButton");

static UIA_IDS: Mutex<Option<HashMap<isize, AutomationId>>> = Mutex::new(None);
static PREV_PROCS: Mutex<Option<HashMap<isize, isize>>> = Mutex::new(None);
static UIA_SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);

#[implement(IRawElementProviderSimple, IInvokeProvider)]
pub struct UiaProvider {
    hwnd: HWND,
    automation_id: &'static str,
    name: &'static str,
    control_type: i32,
    invoke_command: bool,
}

impl UiaProvider {
    pub fn new(hwnd: HWND, id: AutomationId, name: &'static str, control_type: i32) -> Self {
        Self {
            hwnd,
            automation_id: id.as_str(),
            name,
            control_type,
            invoke_command: matches!(
                id,
                AutomationId::FeedbackButton
                    | AutomationId::FeedbackSendButton
                    | AutomationId::CrashReportReviewButton
                    | AutomationId::NewTabButton
                    | AutomationId::TabLayoutToggle
            ),
        }
    }
}

impl IRawElementProviderSimple_Impl for UiaProvider_Impl {
    fn ProviderOptions(&self) -> windows::core::Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }

    fn GetPatternProvider(&self, patternid: UIA_PATTERN_ID) -> windows::core::Result<IUnknown> {
        if self.invoke_command && patternid == UIA_InvokePatternId {
            let provider: IInvokeProvider = UiaProvider::new(
                self.hwnd,
                automation_from_str(self.automation_id),
                self.name,
                self.control_type,
            )
            .into();
            return Ok(provider.into());
        }
        Err(windows::core::Error::empty())
    }

    fn GetPropertyValue(&self, propertyid: UIA_PROPERTY_ID) -> windows::core::Result<VARIANT> {
        if propertyid == UIA_AutomationIdPropertyId {
            return Ok(VARIANT::from(BSTR::from(self.automation_id)));
        }
        if propertyid == UIA_NamePropertyId {
            return Ok(VARIANT::from(BSTR::from(self.name)));
        }
        if propertyid == UIA_ControlTypePropertyId {
            return Ok(VARIANT::from(self.control_type));
        }
        Ok(VARIANT::default())
    }

    fn HostRawElementProvider(&self) -> windows::core::Result<IRawElementProviderSimple> {
        unsafe { UiaHostProviderFromHwnd(self.hwnd) }
    }
}

impl IInvokeProvider_Impl for UiaProvider_Impl {
    fn Invoke(&self) -> windows::core::Result<()> {
        unsafe {
            let parent = GetParent(self.hwnd).unwrap_or_default();
            if parent.0.is_null() {
                return Ok(());
            }
            let id = GetDlgCtrlID(self.hwnd) as u32;
            let wparam = WPARAM((id & 0xFFFF) as usize | ((BN_CLICKED as usize) << 16));
            let _ = PostMessageW(parent, WM_COMMAND, wparam, LPARAM(self.hwnd.0 as isize));
        }
        Ok(())
    }
}

fn automation_from_str(id: &str) -> AutomationId {
    AutomationId::ALL
        .iter()
        .copied()
        .find(|candidate| candidate.as_str() == id)
        .unwrap_or(AutomationId::FeedbackButton)
}

fn control_type_for(id: AutomationId) -> i32 {
    match id {
        AutomationId::OmnibarInput | AutomationId::AskGorkInput => UIA_EditControlTypeId.0,
        AutomationId::FeedbackModal
        | AutomationId::CrashRecoveryBanner
        | AutomationId::AskGorkDropdown
        | AutomationId::PasswordsDropdown => UIA_WindowControlTypeId.0,
        AutomationId::FeedbackButton
        | AutomationId::FeedbackSendButton
        | AutomationId::CrashReportReviewButton
        | AutomationId::NewTabButton
        | AutomationId::TabLayoutToggle => UIA_ButtonControlTypeId.0,
        AutomationId::VerticalTabStrip
        | AutomationId::HorizontalTabStrip
        | AutomationId::FloatingOmnibarModal
        | AutomationId::EssentialsGrid
        | AutomationId::GlassClaritySlider
        | AutomationId::AskGorkSignInButton => UIA_PaneControlTypeId.0,
    }
}

pub fn begin_shutdown() {
    UIA_SHUTTING_DOWN.store(true, Ordering::SeqCst);
}

pub fn shutting_down() -> bool {
    UIA_SHUTTING_DOWN.load(Ordering::SeqCst)
}

/// Microsoft: call from `WM_DESTROY` so UIA drops the raised-event map entry.
pub unsafe fn notify_provider_removed(hwnd: HWND) {
    if hwnd.0.is_null() {
        return;
    }
    let _ = UiaReturnRawElementProvider(hwnd, WPARAM(0), LPARAM(0), None);
}

/// Call after the message loop, never from a `SendMessage` handler.
pub unsafe fn disconnect_all_providers() {
    if gork_core_types::may_disconnect_all_uia_providers(HwndTeardownPhase::AfterLoop) {
        let _ = UiaDisconnectAllProviders();
    }
}

pub fn handle_getobject(
    hwnd: HWND,
    wparam: WPARAM,
    lparam: LPARAM,
    id: AutomationId,
    name: &'static str,
) -> Option<LRESULT> {
    let phase = if shutting_down() {
        HwndTeardownPhase::Close
    } else {
        HwndTeardownPhase::Running
    };
    if !may_return_uia_provider(phase) {
        return None;
    }
    if lparam.0 as i32 != UiaRootObjectId {
        return None;
    }
    let provider: IRawElementProviderSimple =
        UiaProvider::new(hwnd, id, name, control_type_for(id)).into();
    Some(unsafe { UiaReturnRawElementProvider(hwnd, wparam, lparam, &provider) })
}

pub fn attach_automation_id(hwnd: HWND, id: AutomationId) {
    if hwnd.0.is_null() {
        return;
    }
    unsafe {
        {
            let mut map = UIA_IDS.lock().unwrap_or_else(|e| e.into_inner());
            map.get_or_insert_with(HashMap::new)
                .insert(hwnd.0 as isize, id);
        }
        let prev = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, uia_subclass_proc as *const () as isize);
        let mut procs = PREV_PROCS.lock().unwrap_or_else(|e| e.into_inner());
        procs
            .get_or_insert_with(HashMap::new)
            .insert(hwnd.0 as isize, prev);
    }
}

pub unsafe fn register_feedback_button_class() {
    let class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(feedback_button_proc),
        hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
        lpszClassName: FEEDBACK_BUTTON_CLASS,
        ..Default::default()
    };
    let _ = RegisterClassW(&class);
}

pub unsafe fn create_feedback_button(parent: HWND, id: i32) -> windows::core::Result<HWND> {
    register_feedback_button_class();
    CreateWindowExW(
        WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
        FEEDBACK_BUTTON_CLASS,
        w!("Feedback"),
        WS_CHILD | WS_VISIBLE,
        0,
        0,
        24,
        24,
        parent,
        HMENU(id as isize as *mut core::ffi::c_void),
        None,
        None,
    )
}

unsafe extern "system" fn feedback_button_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_GETOBJECT {
        if let Some(result) = handle_getobject(
            hwnd,
            wparam,
            lparam,
            AutomationId::FeedbackButton,
            "Feedback",
        ) {
            return result;
        }
    }
    if msg == WM_LBUTTONUP {
        if let Ok(parent) = GetParent(hwnd) {
            let id = GetDlgCtrlID(hwnd) as u32;
            let wparam = WPARAM((id & 0xFFFF) as usize | ((BN_CLICKED as usize) << 16));
            let _ = PostMessageW(parent, WM_COMMAND, wparam, LPARAM(hwnd.0 as isize));
        }
        return LRESULT(0);
    }
    if msg == WM_NCDESTROY {
        notify_provider_removed(hwnd);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn uia_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_GETOBJECT {
        let id = UIA_IDS.lock().ok().and_then(|map| {
            map.as_ref()
                .and_then(|m| m.get(&(hwnd.0 as isize)).copied())
        });
        if let Some(id) = id {
            if let Some(result) = handle_getobject(hwnd, wparam, lparam, id, id.as_str()) {
                return result;
            }
        }
    }
    if msg == WM_KEYDOWN {
        let id = UIA_IDS.lock().ok().and_then(|map| {
            map.as_ref()
                .and_then(|m| m.get(&(hwnd.0 as isize)).copied())
        });
        if id == Some(AutomationId::OmnibarInput) {
            let vk = wparam.0 as u16;
            if matches!(vk, 0x26 | 0x28 | 0x1B | 0x0D) {
                if let Ok(parent) = GetParent(hwnd) {
                    let handled = SendMessageW(parent, WM_OMNIBAR_EDIT_KEY, wparam, lparam);
                    if handled.0 != 0 {
                        return LRESULT(0);
                    }
                }
            }
        }
    }
    if msg == WM_NCDESTROY {
        notify_provider_removed(hwnd);
        if let Ok(mut ids) = UIA_IDS.lock() {
            if let Some(map) = ids.as_mut() {
                map.remove(&(hwnd.0 as isize));
            }
        }
        let prev = PREV_PROCS
            .lock()
            .ok()
            .and_then(|mut map| map.as_mut().and_then(|m| m.remove(&(hwnd.0 as isize))));
        if let Some(prev) = prev {
            if prev != 0 {
                let _ = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, prev);
                let proc: WNDPROC = std::mem::transmute(prev);
                return CallWindowProcW(proc, hwnd, msg, wparam, lparam);
            }
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let prev = PREV_PROCS
        .lock()
        .ok()
        .and_then(|map| {
            map.as_ref()
                .and_then(|m| m.get(&(hwnd.0 as isize)).copied())
        })
        .unwrap_or(0);
    if prev != 0 {
        let proc: WNDPROC = std::mem::transmute(prev);
        CallWindowProcW(proc, hwnd, msg, wparam, lparam)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}
