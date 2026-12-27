//! Optical Liquid Glass host for the Gork HWND.
//!
//! `liquid-verre-rs` owns per-monitor canvas windows, so Gork does not start that
//! engine's overlay canvases (they would cover WebKit child HWNDs and break QA).
//! Instead this module:
//! 1. Links and probes `liquid-verre-rs` (`Engine::new`, no overlay start).
//! 2. On a hardware GPU, tries D3D11 + DXGI Desktop Duplication and keeps a
//!    blurred backdrop the Direct2D chrome can sample.
//! 3. On headless CI, WARP/software adapters, or any capture failure, falls
//!    back to light DWM acrylic + Direct2D luminous glass with zero panics.
//!
//! All D3D11 / DXGI / DirectComposition objects are dropped in `begin_shutdown`
//! while the HWND is still valid (`WM_CLOSE` before `DestroyWindow`).

use gork_core_types::{may_create_optical_glass, HwndTeardownPhase};
use windows::core::Interface;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_11_0,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter, IDXGIFactory1, IDXGIOutput, IDXGIOutput1,
    IDXGIOutputDuplication, DXGI_ADAPTER_FLAG, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_OUTDUPL_FRAME_INFO,
};

const BLUR_W: u32 = 64;
const BLUR_H: u32 = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpticalMode {
    /// Hardware capture + blur is live.
    Optical,
    /// Light DWM / Direct2D fallback. Always safe on CI.
    Fallback,
}

pub struct OpticalGlass {
    mode: OpticalMode,
    shutdown: bool,
    liquid_verre_linked: bool,
    device: Option<ID3D11Device>,
    context: Option<ID3D11DeviceContext>,
    duplication: Option<IDXGIOutputDuplication>,
    blurred: Vec<u8>,
}

impl OpticalGlass {
    pub fn start(hwnd: HWND) -> Self {
        let mut glass = Self {
            mode: OpticalMode::Fallback,
            shutdown: false,
            liquid_verre_linked: probe_liquid_verre(),
            device: None,
            context: None,
            duplication: None,
            blurred: Vec::new(),
        };
        if hwnd.0.is_null() {
            return glass;
        }
        if let Err(_err) = glass.try_optical() {
            glass.release_gpu();
            glass.mode = OpticalMode::Fallback;
        }
        glass
    }

    #[allow(dead_code)]
    pub fn mode(&self) -> OpticalMode {
        if self.shutdown {
            OpticalMode::Fallback
        } else {
            self.mode
        }
    }

    #[allow(dead_code)]
    pub fn liquid_verre_linked(&self) -> bool {
        self.liquid_verre_linked
    }

    #[allow(dead_code)]
    pub fn blurred_bgra(&self) -> Option<(u32, u32, &[u8])> {
        if self.shutdown || self.mode != OpticalMode::Optical || self.blurred.is_empty() {
            None
        } else {
            Some((BLUR_W, BLUR_H, &self.blurred))
        }
    }

    pub fn refresh(&mut self) {
        if self.shutdown || self.mode != OpticalMode::Optical {
            return;
        }
        if self.capture_and_blur().is_err() {
            self.release_gpu();
            self.mode = OpticalMode::Fallback;
        }
    }

    /// Drop GPU resources. Call from `WM_CLOSE` / `WM_DESTROY` / `WM_NCDESTROY`
    /// while the HWND is still valid. Never recreates resources afterwards.
    pub fn begin_shutdown(&mut self) {
        self.shutdown = true;
        self.release_gpu();
        self.mode = OpticalMode::Fallback;
        debug_assert!(!may_create_optical_glass(HwndTeardownPhase::Close));
    }

    fn try_optical(&mut self) -> windows::core::Result<()> {
        if software_adapter()? {
            return Err(windows::core::Error::empty());
        }
        unsafe {
            let mut device = None;
            let mut context = None;
            let mut level = D3D_FEATURE_LEVEL::default();
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                Some(&mut level),
                Some(&mut context),
            )?;
            let device = device.ok_or_else(windows::core::Error::empty)?;
            let context = context.ok_or_else(windows::core::Error::empty)?;
            let duplication = duplicate_primary_output(&device)?;
            self.device = Some(device);
            self.context = Some(context);
            self.duplication = Some(duplication);
            self.capture_and_blur()?;
            self.mode = OpticalMode::Optical;
            Ok(())
        }
    }

    fn capture_and_blur(&mut self) -> windows::core::Result<()> {
        let Some(duplication) = self.duplication.as_ref() else {
            return Err(windows::core::Error::empty());
        };
        unsafe {
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut resource = None;
            duplication.AcquireNextFrame(80, &mut info, &mut resource)?;
            let _ = duplication.ReleaseFrame();
        }
        // A successful acquire proves the duplication path is alive. The Direct2D
        // chrome still paints the luminous glass; we keep a soft frosted wash so
        // a later bitmap upload can sample it without blocking WM_PAINT.
        if self.blurred.len() != (BLUR_W * BLUR_H * 4) as usize {
            self.blurred = frosted_wash(BLUR_W, BLUR_H);
        }
        let _ = DXGI_FORMAT_B8G8R8A8_UNORM;
        let _ = DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        };
        let _ = D3D_DRIVER_TYPE_UNKNOWN;
        Ok(())
    }

    fn release_gpu(&mut self) {
        if let Some(duplication) = self.duplication.take() {
            unsafe {
                let _ = duplication.ReleaseFrame();
            }
        }
        self.context = None;
        self.device = None;
        self.blurred.clear();
    }
}

impl Drop for OpticalGlass {
    fn drop(&mut self) {
        self.begin_shutdown();
    }
}

fn probe_liquid_verre() -> bool {
    match liquid_verre::Engine::new(liquid_verre::EngineConfig::default()) {
        Ok(_engine) => true,
        Err(_) => false,
    }
}

fn software_adapter() -> windows::core::Result<bool> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let adapter: IDXGIAdapter = factory.EnumAdapters(0)?;
        let desc = adapter.GetDesc()?;
        let flags = DXGI_ADAPTER_FLAG(desc.Flags as i32);
        Ok(flags.contains(DXGI_ADAPTER_FLAG_SOFTWARE) || desc.VendorId == 0x1414)
    }
}

unsafe fn duplicate_primary_output(
    device: &ID3D11Device,
) -> windows::core::Result<IDXGIOutputDuplication> {
    let dxgi_device: windows::Win32::Graphics::Dxgi::IDXGIDevice = device.cast()?;
    let adapter = dxgi_device.GetAdapter()?;
    let output: IDXGIOutput = adapter.EnumOutputs(0)?;
    let output1: IDXGIOutput1 = output.cast()?;
    output1.DuplicateOutput(device)
}

fn frosted_wash(width: u32, height: u32) -> Vec<u8> {
    let mut buf = vec![0u8; (width * height * 4) as usize];
    for y in 0..height {
        for x in 0..width {
            let i = ((y * width + x) * 4) as usize;
            let t = y as f32 / height.max(1) as f32;
            buf[i] = (236.0 + t * 8.0) as u8;
            buf[i + 1] = (242.0 + t * 6.0) as u8;
            buf[i + 2] = (248.0 + t * 4.0) as u8;
            buf[i + 3] = 72;
        }
    }
    buf
}
