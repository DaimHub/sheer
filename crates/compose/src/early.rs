//! What takes longest at the start is made by Windows: something to paint with, and typefaces. Both are begun on threads of their
//! own as soon as the program runs, while the main thread looks after everything else.
use crate::gfx::{d3d_device, factory};
use crate::painter::{self, collection, ICONS};
use std::thread::{Builder, JoinHandle};
use windows::core::*;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows_numerics::Vector2;

pub(crate) struct Machine {
    pub factory: ID2D1Factory1,
    pub d3d: ID3D11Device,
    pub device: ID2D1Device,
}
pub(crate) struct Letters {
    pub dwrite: IDWriteFactory,
    pub brought: Option<IDWriteFontCollection1>,
}

type Work<T> = std::io::Result<JoinHandle<Result<T>>>;
/// Whoever took it on has failed, or was never there: do it here and now.
fn ready<T>(w: Work<T>, make: impl FnOnce() -> Result<T>) -> Result<T> {
    w.ok().and_then(|t| t.join().ok()).unwrap_or(Err(E_FAIL.into())).or_else(|_| make())
}

pub struct Early {
    machine: Work<Machine>,
    letters: Work<Letters>,
}
impl Early {
    /// `files`: the typefaces that come with the program.
    pub fn begin(files: &'static [&'static [u8]]) -> Early {
        let machine = Builder::new().name("graphics".into()).spawn(|| {
            let m = Machine::new()?;
            // The first line that is painted takes ten times as long as any after it.
            let _ = m.try_out();
            Ok(m)
        });
        let letters = Builder::new().name("letters".into()).spawn(move || {
            let l = Letters::new(files)?;
            let _ = l.try_out();
            Ok(l)
        });
        Early { machine, letters }
    }
    pub(crate) fn finish(self) -> Result<(Machine, Letters)> {
        Ok((ready(self.machine, Machine::new)?, ready(self.letters, || Letters::new(&[]))?))
    }
}

impl Machine {
    pub fn new() -> Result<Machine> {
        let (factory, d3d) = (factory()?, d3d_device()?);
        let device = unsafe { factory.CreateDevice(&d3d.cast::<IDXGIDevice>()?)? };
        Ok(Machine { factory, d3d, device })
    }
    /// Paint something nobody sees.
    fn try_out(&self) -> Result<()> {
        unsafe {
            let dc = self.device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let how = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
                ..Default::default()
            };
            let to = dc.CreateBitmap(D2D_SIZE_U { width: 64, height: 32 }, None, 0, &how)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let text = write.CreateTextLayout(&[48, 49], &format(&write, None, h!("Segoe UI"))?, 60.0, 30.0)?;
            let brush = dc.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, None)?;
            let r = D2D_RECT_F { left: 4.0, top: 4.0, right: 60.0, bottom: 28.0 };
            dc.SetTarget(&to);
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            dc.BeginDraw();
            dc.Clear(None);
            dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: 8.0, radiusY: 8.0 }, &brush);
            dc.DrawTextLayout(Vector2 { X: 4.0, Y: 4.0 }, &text, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
            let r = dc.EndDraw(None, None);
            dc.SetTarget(None);
            r
        }
    }
}

fn format(write: &IDWriteFactory, from: Option<&IDWriteFontCollection>, name: &HSTRING) -> Result<IDWriteTextFormat> {
    unsafe { write.CreateTextFormat(name, from, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 13.0, h!("")) }
}

impl Letters {
    pub fn new(files: &[&[u8]]) -> Result<Letters> {
        let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        // Without it there is still that of Windows.
        let brought = if files.is_empty() { None } else { collection(&dwrite, files).ok() };
        Ok(Letters { dwrite, brought })
    }
    /// Have the typefaces read that every picture needs.
    fn try_out(&self) -> Result<()> {
        let own = self.brought.as_ref().and_then(|b| b.cast::<IDWriteFontCollection>().ok());
        for (from, name, text) in [(own.as_ref(), h!("Inter"), "0"), (None, &painter::system().0, "0"), (None, &HSTRING::from(ICONS), "\u{e701}")] {
            let mut m = DWRITE_TEXT_METRICS::default();
            unsafe { self.dwrite.CreateTextLayout(&text.encode_utf16().collect::<Vec<_>>(), &format(&self.dwrite, from, name)?, 100.0, 30.0)?.GetMetrics(&mut m)? };
        }
        Ok(())
    }
}
