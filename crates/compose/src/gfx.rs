//! Devices shared by the whole process, and surfaces to paint on.
use crate::early::{Early, Letters, Machine};
use crate::painter::{Painter, Shared};
use crate::scene::Scene;
use crate::tally;
use smooth_shapes::damage::{bare, damage, Mark, Px};
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use windows::core::*;
use windows::Foundation::Size;
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::Win32::Foundation::{HMODULE, POINT, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::WinRT::Composition::*;
use windows::UI::Composition::*;
use windows_numerics::Vector2;

pub struct Gfx {
    pub compositor: Compositor,
    pub factory: ID2D1Factory1,
    device: RefCell<ID2D1Device>,
    d3d: RefCell<ID3D11Device>,
    surfaces: CompositionGraphicsDevice,
    pub shared: Rc<Shared>,
    /// The number of the graphics device. When it is replaced every surface must be painted again.
    generation: Cell<u64>,
    /// Something could not be painted, whether or not somebody has asked how it went.
    failed: Cell<bool>,
}

/// Painting happens on the processor: a page is a few milliseconds of work, once, and every
/// movement after that belongs to the system compositor. A device on the graphics card paints no
/// faster and costs some 80 MB of driver memory, a dozen threads, and on laptops an awake card.
pub(crate) fn d3d_device() -> Result<ID3D11Device> {
    unsafe {
        let mut dev = None;
        let mut last = Error::empty();
        for kind in [D3D_DRIVER_TYPE_WARP, D3D_DRIVER_TYPE_HARDWARE] {
            match D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, None) {
                Ok(()) => break,
                Err(e) => last = e,
            }
        }
        dev.ok_or(last)
    }
}

/// The number of a device. No other has the same, whether it takes the place of one or belongs to another `Gfx`: what has been made for one can
/// not be painted with on any other, and pictures are kept for longer than either.
fn another() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Relaxed) + 1
}

/// Whoever has it, only one thread at a time paints.
pub(crate) fn factory() -> Result<ID2D1Factory1> {
    unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
}

impl Shared {
    /// See `Gfx::scene`. Without anything to show it on.
    pub fn scene(&self, size: (f32, f32), scale: f32, seen: Rect, draw: impl FnOnce(&mut Painter)) -> Scene {
        let (from, said) = (tally::begin(), RefCell::default());
        draw(&mut Painter::new(&said, self, scale, size, seen));
        let s = Scene { pieces: said.into_inner().pieces, scale };
        tally::look(from, s.pieces());
        s
    }
}
impl Gfx {
    /// The calling thread needs a dispatcher queue.
    pub fn new() -> Result<Rc<Gfx>> {
        Self::made(Compositor::new()?, (Machine::new()?, Letters::new(&[])?))
    }
    /// With what other threads have begun to make in the meantime.
    pub fn after(early: Early) -> Result<Rc<Gfx>> {
        Self::made(Compositor::new()?, early.finish()?)
    }
    fn made(compositor: Compositor, (m, letters): (Machine, Letters)) -> Result<Rc<Gfx>> {
        let surfaces = unsafe { compositor.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&m.device)? };
        let shared = Rc::new(Shared::new(&m.factory, letters)?);
        Ok(Rc::new(Gfx { compositor, shared, factory: m.factory, device: RefCell::new(m.device), d3d: RefCell::new(m.d3d), surfaces, generation: Cell::new(another()), failed: Cell::default() }))
    }
    /// Only what is needed to measure text.
    pub fn fonts() -> Result<Shared> {
        Shared::new(&factory()?, Letters::new(&[])?)
    }
    pub fn generation(&self) -> u64 {
        self.generation.get()
    }
    /// Something could not be painted since this was last asked for.
    pub fn failed(&self) -> bool {
        self.failed.take()
    }
    /// Call when the display changes or painting fails. Returns true when everything must be repainted.
    pub fn recover(&self) -> bool {
        unsafe { self.d3d.borrow().GetDeviceRemovedReason() }.is_err() && self.renew()
    }
    /// Another device, whatever the one there is says about itself: painting may fail for good on one that is said to be well.
    /// Returns true when there is one. Everything must be repainted then.
    pub fn renew(&self) -> bool {
        let made = (|| -> Result<()> {
            let d3d = d3d_device()?;
            unsafe {
                let device = self.factory.CreateDevice(&d3d.cast::<IDXGIDevice>()?)?;
                self.surfaces.cast::<ICompositionGraphicsDeviceInterop>()?.SetRenderingDevice(&device)?;
                *self.d3d.borrow_mut() = d3d;
                *self.device.borrow_mut() = device;
            }
            Ok(())
        })();
        if made.is_ok() {
            self.generation.set(another());
        }
        made.is_ok()
    }
    /// Give back memory kept for speed; called when nothing is open.
    pub fn trim(&self) {
        unsafe {
            self.device.borrow().ClearResources(0);
            if let Ok(d) = self.d3d.borrow().cast::<IDXGIDevice3>() {
                d.Trim();
            }
        }
    }
    pub fn layer(self: &Rc<Self>) -> Result<Layer> {
        Ok(Layer {
            visual: self.compositor.CreateSpriteVisual()?,
            brush: self.compositor.CreateSurfaceBrush()?,
            gfx: self.clone(),
            surface: RefCell::new(None),
            size: Cell::new((0, 0)),
            painted: Cell::new(0),
            room: Cell::default(),
            exact: Cell::default(),
            marks: Default::default(),
        })
    }
    /// What there is on an area of this size, as far as it is in `seen`.
    pub fn scene(&self, size: (f32, f32), scale: f32, seen: Rect, draw: impl FnOnce(&mut Painter)) -> Scene {
        self.shared.scene(size, scale, seen, draw)
    }
    /// Paint into memory instead of on screen. Pixels are premultiplied BGRA.
    pub fn offscreen(&self, w: u32, h: u32, scale: f32, draw: impl FnOnce(&mut Painter)) -> Result<Vec<u8>> {
        let size = (w as f32 / scale, h as f32 / scale);
        let scene = self.scene(size, scale, rect(0.0, 0.0, size.0, size.1), draw);
        self.memory(w, h, |dc| scene.play(self, dc, &Px::new(0, 0, w as i32, h as i32), (0, 0)))
    }
    fn memory(&self, w: u32, h: u32, draw: impl FnOnce(&ID2D1DeviceContext)) -> Result<Vec<u8>> {
        unsafe {
            let dc = self.device.borrow().CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let format = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };
            let mut props = D2D1_BITMAP_PROPERTIES1 { pixelFormat: format, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET, ..Default::default() };
            let size = D2D_SIZE_U { width: w, height: h };
            let target = dc.CreateBitmap(size, None, 0, &props)?;
            props.bitmapOptions = D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW;
            let read = dc.CreateBitmap(size, None, 0, &props)?;
            dc.SetTarget(&target);
            dc.BeginDraw();
            draw(&dc);
            dc.EndDraw(None, None)?;
            read.CopyFromBitmap(None, &target, None)?;
            let m = read.Map(D2D1_MAP_OPTIONS_READ)?;
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h as usize {
                out.extend_from_slice(std::slice::from_raw_parts(m.bits.add(y * m.pitch as usize), w as usize * 4));
            }
            read.Unmap()?;
            Ok(out)
        }
    }
    /// How many bytes are wrong when only what differs is painted to get from one scene to another, and how many pixels that
    /// were. For checks: there may be none.
    pub fn mend(&self, (w, h): (i32, i32), old: &Scene, new: &Scene) -> Result<(usize, i64)> {
        let (all, at) = (Px::new(0, 0, w, h), (13, 7));
        let parts = damage(&old.marks(&all), &new.marks(&all), &[]);
        // It lies somewhere on something larger, as it does with Windows.
        let (tw, th) = (w as u32 + 26, h as u32 + 14);
        let mended = self.memory(tw, th, |dc| {
            old.play(self, dc, &all, at);
            parts.iter().for_each(|p| new.play(self, dc, p, (at.0 + p.l, at.1 + p.t)));
        })?;
        let whole = self.memory(tw, th, |dc| new.play(self, dc, &all, at))?;
        Ok((mended.iter().zip(&whole).filter(|(a, b)| a != b).count(), parts.iter().map(Px::area).sum()))
    }
}

/// A piece of painted content: one visual, one surface.
pub struct Layer {
    pub visual: SpriteVisual,
    brush: CompositionSurfaceBrush,
    gfx: Rc<Gfx>,
    surface: RefCell<Option<CompositionDrawingSurface>>,
    size: Cell<(i32, i32)>,
    /// How large the surface is. It does not shrink, so that going back and forth between two sizes paints only what differs.
    room: Cell<(i32, i32)>,
    /// All of the surface is to be seen, stretched to the size of the visual.
    exact: Cell<bool>,
    painted: Cell<u64>,
    /// What is on it.
    marks: RefCell<Vec<Mark>>,
}

impl Layer {
    /// Paint `w`×`h` DIPs at `scale`. The surface is reused while the size stays the same.
    pub fn paint(&self, w: f32, h: f32, scale: f32, draw: impl FnOnce(&mut Painter)) -> Result<()> {
        self.show(&self.gfx.scene((w, h), scale, rect(0.0, 0.0, w, h), draw), 0, w, h)
    }
    /// Show the part of a scene that is `w`×`h` DIPs large and begins `top` pixels down. Only what is not there yet is painted.
    pub fn show(&self, scene: &Scene, top: i32, w: f32, h: f32) -> Result<()> {
        self.bring(scene, top, w, h).inspect_err(|_| self.gfx.failed.set(true))
    }
    fn bring(&self, scene: &Scene, top: i32, w: f32, h: f32) -> Result<()> {
        let (px, was, room) = (((w * scene.scale).ceil().max(1.0) as i32, (h * scene.scale).ceil().max(1.0) as i32), self.size.get(), self.room.get());
        let all = Px::new(0, 0, px.0, px.1);
        let mut slot = self.surface.borrow_mut();
        let fits = if self.exact.get() { px == room } else { px.0 <= room.0 && px.1 <= room.1 };
        let fresh = slot.is_none() || !fits || self.stale();
        let marks = scene.marks(&all.offset(0, top));
        let parts = if fresh {
            vec![]
        } else {
            let parts: Vec<Px> = damage(&self.marks.borrow(), &marks, &bare(was, px)).iter().map(|p| p.both(&all)).filter(|p| !p.none()).collect();
            // A little more is cheaper than to begin several times.
            if parts.iter().map(Px::area).sum::<i64>() * 4 > all.area() * 3 {
                vec![all]
            } else {
                parts
            }
        };
        if !fresh && parts.is_empty() && was == px {
            return Ok(());
        }
        // Until all of it is done nobody knows what is there.
        self.painted.set(0);
        let new = if self.exact.get() || fits { px } else { (px.0.max(room.0), px.1.max(room.1)) };
        if slot.is_none() {
            let s = self.gfx.surfaces.CreateDrawingSurface(Size { Width: new.0 as f32, Height: new.1 as f32 }, DirectXPixelFormat::B8G8R8A8UIntNormalized, DirectXAlphaMode::Premultiplied)?;
            self.brush.SetSurface(&s)?;
            self.brush.SetStretch(if self.exact.get() { CompositionStretch::Fill } else { CompositionStretch::None })?;
            self.brush.SetHorizontalAlignmentRatio(0.0)?;
            self.brush.SetVerticalAlignmentRatio(0.0)?;
            self.visual.SetBrush(&self.brush)?;
            self.room.set(new);
            *slot = Some(s);
        }
        let interop: ICompositionDrawingSurfaceInterop = slot.as_ref().unwrap().cast()?;
        if !fits && self.room.get() != new {
            unsafe { interop.Resize(windows::Win32::Foundation::SIZE { cx: new.0, cy: new.1 })? }
            self.room.set(new);
        }
        if was != px {
            self.size.set(px);
            self.visual.SetSize(Vector2 { X: px.0 as f32, Y: px.1 as f32 })?;
        }
        // The first time all of a surface has to be painted, also what is not to be seen yet.
        let room = Px::new(0, 0, self.room.get().0, self.room.get().1);
        for p in if fresh { vec![room] } else { parts } {
            let (from, mut at, area) = (tally::begin(), POINT::default(), RECT { left: p.l, top: p.t, right: p.r, bottom: p.b });
            unsafe {
                let dc: ID2D1DeviceContext = interop.BeginDraw((p != room).then_some(&area as *const _), &mut at)?;
                scene.play(&self.gfx, &dc, &p.offset(0, top), (at.x, at.y));
                interop.EndDraw()?;
            }
            tally::paint(from, p.area() as u64);
        }
        *self.marks.borrow_mut() = marks;
        self.painted.set(self.gfx.generation());
        Ok(())
    }
    /// Pixels that scale with the visual, for things that get magnified.
    pub fn stretch(&self) -> Result<()> {
        self.exact.set(true);
        self.brush.SetStretch(CompositionStretch::Fill)
    }
    /// The device was replaced since this was painted.
    pub fn stale(&self) -> bool {
        self.painted.get() != self.gfx.generation()
    }
    /// The same is painted on both. For checks.
    pub fn same(&self, other: &Layer) -> bool {
        self.size == other.size && *self.marks.borrow() == *other.marks.borrow()
    }
    /// How many pixels it has.
    pub fn area(&self) -> u64 {
        let (w, h) = self.room.get();
        w as u64 * h as u64
    }
    pub fn brush(&self) -> &CompositionSurfaceBrush {
        &self.brush
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::painter::Bitmap;
    use crate::stage::{breathe, play};
    use smooth_shapes::color::Color;

    /// A picture may be kept for as long as the program runs, and what was made of it for one device is of no use to the next, whether that has
    /// taken its place or is somebody else's.
    #[test]
    fn a_picture_can_be_shown_on_every_device() {
        thread_local!(static KEPT: RefCell<Vec<Rc<Bitmap>>> = const { RefCell::new(vec![]) });
        for turn in 0..7_u32 {
            play(move |gfx| {
                let mut kept = KEPT.take();
                let mut n = turn + 7;
                let mut lot = |below: u32| {
                    n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                    (n >> 16) % below
                };
                for _ in 0..6 {
                    let (w, h, c) = (1 + lot(40), 1 + lot(40), [lot(256) as u8, lot(256) as u8, lot(256) as u8, 255]);
                    kept.push(Bitmap::new(w, h, c.repeat((w * h) as usize)));
                }
                // Its device is the first one of some, and the second or the third of others.
                for again in 0..=turn % 3 {
                    assert!(again == 0 || gfx.renew());
                    for b in &kept {
                        let size = (b.w as f32, b.h as f32);
                        let px = gfx.offscreen(b.w, b.h, 1.0, |p| p.image(b, rect(0.0, 0.0, size.0, size.1), 0.0, 1.0)).unwrap();
                        let middle = ((b.h / 2 * b.w + b.w / 2) * 4) as usize;
                        assert!(px[middle..][..4].iter().zip(&b.bgra).all(|(is, was)| is.abs_diff(*was) < 3), "{size:?}, turn {turn}: {:?} and not {:?}", &px[middle..][..4], &b.bgra[..4]);
                        let owner = unsafe { b.on(gfx, &gfx.device.borrow().CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE).unwrap()).unwrap().GetFactory() }.unwrap();
                        assert_eq!(owner.cast::<IUnknown>(), gfx.factory.cast::<IUnknown>(), "{size:?} was made for somebody else, turn {turn}");
                    }
                }
                KEPT.set(kept);
            });
        }
    }
    /// Whatever has become of the old one, and whether or not it says so.
    #[test]
    fn another_device_paints_everything_again() {
        play(|gfx| {
            let mut n = 7_u32;
            let mut lot = |below: u32| {
                n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (n >> 16) % below
            };
            let sizes: Vec<(f32, f32)> = (0..24).map(|_| (1.0 + lot(700) as f32, 1.0 + lot(300) as f32)).collect();
            let layers: Vec<Layer> = sizes.iter().map(|_| gfx.layer().unwrap()).collect();
            tally::count(true);
            // How many pixels it takes until all of them are as they should be.
            let paint = || {
                tally::take();
                for (i, (l, (w, h))) in layers.iter().zip(&sizes).enumerate() {
                    l.paint(*w, *h, 1.5, |p| p.fill(rect(0.0, 0.0, *w, *h), 3.0, Color { r: 1.0, g: i as f32 / 24.0, b: 0.0, a: 1.0 })).unwrap();
                }
                tally::take().pixels
            };
            let all = paint();
            for round in 0..4 {
                // The program may need another one in the middle of its work, or at any time after that.
                if round % 2 > 0 {
                    breathe();
                }
                assert_eq!(paint(), 0, "nothing has changed");
                assert!(!gfx.recover() && !layers.iter().any(Layer::stale), "the device is well");
                assert!(gfx.renew() && layers.iter().all(Layer::stale));
                assert_eq!(paint(), all);
            }
            // This is more than most can paint. Where it does not work that is noticed, even if nobody asks how it went.
            assert!(!gfx.failed());
            let long = gfx.layer().unwrap();
            let fails = long.paint(40_000.0, 10.0, 1.0, |_| {}).is_err();
            assert_eq!([long.stale(), gfx.failed(), gfx.failed()], [fails, fails, false]);
        });
    }
}
