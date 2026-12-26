use windows::core::{Interface, Result};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::{E_POINTER, HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11Texture2D, D3D11_BOX, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
    DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE, DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM,
    DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIFactory2, IDXGISwapChain1, DXGI_PRESENT, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};

use crate::media::PictureQueue;

const OPAQUE_BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

pub(crate) fn drawing_device() -> Result<ID3D11Device> {
    let create = |driver: D3D_DRIVER_TYPE| {
        let mut device = None;
        unsafe {
            D3D11CreateDevice(
                None,
                driver,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )
        }?;
        device.ok_or_else(|| E_POINTER.into())
    };
    create(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| create(D3D_DRIVER_TYPE_WARP))
}

pub(crate) fn picture_chain(
    device: &ID3D11Device,
    (width, height): (u32, u32),
    format: DXGI_FORMAT,
    alpha: DXGI_ALPHA_MODE,
) -> Result<IDXGISwapChain1> {
    let description = DXGI_SWAP_CHAIN_DESC1 {
        Width: width,
        Height: height,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 3,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
        AlphaMode: alpha,
        ..Default::default()
    };
    unsafe {
        let factory: IDXGIFactory2 = device.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
        factory.CreateSwapChainForComposition(device, &description, None)
    }
}

pub(super) struct AppPicture<'a> {
    pub(super) premultiplied_bgra: &'a [u8],
    pub(super) size: (u32, u32),
    pub(super) offset: (u32, u32),
    pub(super) window: (u32, u32),
}

pub(super) struct Composition {
    composer: IDCompositionDevice,
    target: IDCompositionTarget,
    device: ID3D11Device,
    app: Option<(IDXGISwapChain1, (u32, u32))>,
}

impl Composition {
    pub(super) fn new(window: isize) -> Result<Self> {
        let device = drawing_device()?;
        unsafe {
            let composer: IDCompositionDevice =
                DCompositionCreateDevice(&device.cast::<IDXGIDevice>()?)?;
            let target = composer.CreateTargetForHwnd(HWND(window as _), true)?;
            Ok(Self {
                composer,
                target,
                device,
                app: None,
            })
        }
    }

    pub(super) fn show<'a>(
        &mut self,
        videos: impl Iterator<Item = (&'a PictureQueue, [f32; 4])>,
        app: &AppPicture<'_>,
    ) -> Result<()> {
        unsafe {
            let root = self.composer.CreateVisual()?;
            for (queue, [left, top, width, height]) in videos {
                let video = self.add_on_top(&root, &queue.chain)?;
                video.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR)?;
                video.SetTransform2(&Matrix3x2 {
                    M11: width / queue.size.0 as f32,
                    M12: 0.0,
                    M21: 0.0,
                    M22: height / queue.size.1 as f32,
                    M31: left,
                    M32: top,
                })?;
            }
            let chain = self.present_app(app)?;
            self.add_on_top(&root, &chain)?;
            self.target.SetRoot(&root)?;
            self.composer.Commit()
        }
    }

    unsafe fn add_on_top(
        &self,
        root: &IDCompositionVisual,
        content: &IDXGISwapChain1,
    ) -> Result<IDCompositionVisual> {
        let visual = self.composer.CreateVisual()?;
        visual.SetContent(content)?;
        root.AddVisual(&visual, false, None)?;
        Ok(visual)
    }

    unsafe fn present_app(&mut self, app: &AppPicture<'_>) -> Result<IDXGISwapChain1> {
        let chain = match self.app.take() {
            Some((chain, size)) if size == app.window => chain,
            _ => picture_chain(
                &self.device,
                app.window,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )?,
        };
        let buffer: ID3D11Texture2D = chain.GetBuffer(0)?;
        let context = self.device.GetImmediateContext()?;
        if app.size != app.window {
            let mut view = None;
            self.device
                .CreateRenderTargetView(&buffer, None, Some(&mut view))?;
            context.ClearRenderTargetView(view.as_ref(), &OPAQUE_BLACK);
        }
        let area = D3D11_BOX {
            left: app.offset.0,
            top: app.offset.1,
            front: 0,
            right: app.offset.0 + app.size.0,
            bottom: app.offset.1 + app.size.1,
            back: 1,
        };
        context.UpdateSubresource(
            &buffer,
            0,
            Some(&area),
            app.premultiplied_bgra.as_ptr().cast(),
            app.size.0 * 4,
            0,
        );
        chain.Present(0, DXGI_PRESENT(0)).ok()?;
        self.app = Some((chain.clone(), app.window));
        Ok(chain)
    }
}
