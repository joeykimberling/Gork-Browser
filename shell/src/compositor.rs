//! DirectComposition + premultiplied DXGI swap chain for true glass alpha.
//!
//! `ID2D1HwndRenderTarget` ignores per-pixel alpha, so wallpaper never shows
//! through the chrome. This path binds a composition swap chain to the HWND
//! and draws Direct2D into that surface. All COM objects are dropped in
//! `begin_shutdown` while the HWND is still valid.

use windows::core::Interface;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Device, ID2D1DeviceContext, ID2D1Factory1, ID2D1RenderTarget,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_11_0,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

pub struct Compositor {
    hwnd: HWND,
    d3d: ID3D11Device,
    d2d: ID2D1Device,
    context: ID2D1DeviceContext,
    swap: IDXGISwapChain1,
    dcomp: IDCompositionDevice,
    target: IDCompositionTarget,
    visual: IDCompositionVisual,
    width: u32,
    height: u32,
}

impl Compositor {
    pub fn create(
        hwnd: HWND,
        factory: &windows::Win32::Graphics::Direct2D::ID2D1Factory,
    ) -> windows::core::Result<Self> {
        unsafe {
            let d3d = create_d3d_device()?;
            let dxgi: IDXGIDevice = d3d.cast()?;
            let factory1: ID2D1Factory1 = factory.cast()?;
            let d2d = factory1.CreateDevice(&dxgi)?;
            let context = d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            let width = client.right.max(1) as u32;
            let height = client.bottom.max(1) as u32;
            let swap = create_swap_chain(&dxgi, width, height)?;
            bind_target(&context, &swap)?;
            let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            // topmost = FALSE (`DCOMP_HWND_TARGET_TOPMOST`) so child HWNDs
            // (omnibar EDIT, WebKit2 views) composite above the DComp layer.
            let target = dcomp.CreateTargetForHwnd(hwnd, false)?;
            let visual = dcomp.CreateVisual()?;
            visual.SetContent(&swap)?;
            target.SetRoot(&visual)?;
            dcomp.Commit()?;
            Ok(Self {
                hwnd,
                d3d,
                d2d,
                context,
                swap,
                dcomp,
                target,
                visual,
                width,
                height,
            })
        }
    }

    pub fn render_target(&self) -> ID2D1RenderTarget {
        self.context
            .cast()
            .expect("device context is a render target")
    }

    pub fn resize_if_needed(&mut self) -> windows::core::Result<()> {
        unsafe {
            let mut client = RECT::default();
            let _ = GetClientRect(self.hwnd, &mut client);
            let width = client.right.max(1) as u32;
            let height = client.bottom.max(1) as u32;
            if width == self.width && height == self.height {
                return Ok(());
            }
            self.context.SetTarget(None);
            self.swap.ResizeBuffers(
                0,
                width,
                height,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                Default::default(),
            )?;
            bind_target(&self.context, &self.swap)?;
            self.width = width;
            self.height = height;
            Ok(())
        }
    }

    pub fn present(&self) -> windows::core::Result<()> {
        unsafe {
            self.swap.Present(1, Default::default()).ok()?;
            self.dcomp.Commit()?;
            Ok(())
        }
    }

    pub fn begin_shutdown(&mut self) {
        unsafe {
            self.context.SetTarget(None);
            let _ = self.target.SetRoot(None::<&IDCompositionVisual>);
            let _ = self.dcomp.Commit();
        }
    }
}

unsafe fn create_d3d_device() -> windows::core::Result<ID3D11Device> {
    let mut device = None;
    let mut level = D3D_FEATURE_LEVEL::default();
    let hardware = D3D11CreateDevice(
        None,
        D3D_DRIVER_TYPE_HARDWARE,
        None,
        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        Some(&[D3D_FEATURE_LEVEL_11_0]),
        D3D11_SDK_VERSION,
        Some(&mut device),
        Some(&mut level),
        None,
    );
    if hardware.is_ok() {
        if let Some(device) = device {
            return Ok(device);
        }
    }
    device = None;
    D3D11CreateDevice(
        None,
        D3D_DRIVER_TYPE_WARP,
        None,
        D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        Some(&[D3D_FEATURE_LEVEL_11_0]),
        D3D11_SDK_VERSION,
        Some(&mut device),
        Some(&mut level),
        None,
    )?;
    device.ok_or_else(windows::core::Error::empty)
}

unsafe fn create_swap_chain(
    dxgi: &IDXGIDevice,
    width: u32,
    height: u32,
) -> windows::core::Result<IDXGISwapChain1> {
    let adapter = dxgi.GetAdapter()?;
    let factory: IDXGIFactory2 = adapter.GetParent()?;
    let desc = DXGI_SWAP_CHAIN_DESC1 {
        Width: width,
        Height: height,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        Stereo: false.into(),
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 2,
        Scaling: DXGI_SCALING_STRETCH,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
        AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
        Flags: 0,
    };
    factory.CreateSwapChainForComposition(dxgi, &desc, None)
}

unsafe fn bind_target(
    context: &ID2D1DeviceContext,
    swap: &IDXGISwapChain1,
) -> windows::core::Result<()> {
    let surface: IDXGISurface = swap.GetBuffer(0)?;
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        colorContext: std::mem::ManuallyDrop::new(None),
    };
    let bitmap = context.CreateBitmapFromDxgiSurface(&surface, Some(&props))?;
    context.SetTarget(&bitmap);
    Ok(())
}

#[allow(dead_code)]
fn _keep_fields(comp: &Compositor) {
    let _ = (&comp.d3d, &comp.d2d, &comp.visual);
}
