use gork_core_types::uia::AutomationId;
use windows::core::implement;
use windows::core::{IUnknown, BSTR, VARIANT};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Accessibility::{
    IRawElementProviderSimple, IRawElementProviderSimple_Impl, ProviderOptions,
    ProviderOptions_ServerSideProvider, UIA_AutomationIdPropertyId, UIA_ControlTypePropertyId,
    UIA_EditControlTypeId, UIA_NamePropertyId, UIA_PaneControlTypeId, UIA_WindowControlTypeId,
    UiaHostProviderFromHwnd, UiaReturnRawElementProvider, UiaRootObjectId, UIA_PATTERN_ID,
    UIA_PROPERTY_ID,
};

#[implement(IRawElementProviderSimple)]
pub struct UiaProvider {
    hwnd: HWND,
    automation_id: &'static str,
    name: &'static str,
    control_type: i32,
}

impl UiaProvider {
    pub fn new(hwnd: HWND, id: AutomationId, name: &'static str, control_type: i32) -> Self {
        Self {
            hwnd,
            automation_id: id.as_str(),
            name,
            control_type,
        }
    }
}

impl IRawElementProviderSimple_Impl for UiaProvider_Impl {
    fn ProviderOptions(&self) -> windows::core::Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }

    fn GetPatternProvider(&self, _patternid: UIA_PATTERN_ID) -> windows::core::Result<IUnknown> {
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

pub fn handle_getobject(
    hwnd: HWND,
    wparam: WPARAM,
    lparam: LPARAM,
    id: AutomationId,
    name: &'static str,
) -> Option<LRESULT> {
    if lparam.0 as i32 != UiaRootObjectId {
        return None;
    }
    let control_type = match id {
        AutomationId::OmnibarInput | AutomationId::AskGorkInput => UIA_EditControlTypeId.0,
        AutomationId::FeedbackModal
        | AutomationId::CrashRecoveryBanner
        | AutomationId::AskGorkDropdown
        | AutomationId::PasswordsDropdown => UIA_WindowControlTypeId.0,
        _ => UIA_PaneControlTypeId.0,
    };
    let provider: IRawElementProviderSimple = UiaProvider::new(hwnd, id, name, control_type).into();
    Some(unsafe { UiaReturnRawElementProvider(hwnd, wparam, lparam, &provider) })
}
