//! The line around the window in front, where the one of Windows is not enough: that is one pixel wide, and nothing shines
//! through it. Ours is on a window of its own, right above the other one, which lets every click through.
use crate::win;
use smooth_compose::glass::fade;
use smooth_compose::parts::Frame;
use smooth_compose::Gfx;
use smooth_core::color::Color;
use smooth_core::{rect, Rect};
use smooth_platform::{tiles, util};
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;

/// What it looks like. The colour is as translucent as the line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub colour: Color,
    /// In device-independent pixels.
    pub width: f32,
}
/// What the line goes around: the window, what is seen of it on the desktop, and the scale of its screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Around {
    pub win: isize,
    pub seen: [i32; 4],
    pub scale: f32,
}

/// The corners of a window in Windows 11.
const ROUND: f32 = 8.0;

/// So thick it is on this screen.
pub fn thick(width: f32, scale: f32) -> f32 {
    (width * scale).round().max(1.0)
}
/// Where its outer edge is, and how round that is. Of what is seen of the window it covers the outermost pixel, which is
/// where the line of Windows is, so nothing jumps when one takes the place of the other.
fn outside([x, y, w, h]: [i32; 4], width: f32, scale: f32) -> (Rect, f32) {
    let out = thick(width, scale) - 1.0;
    (rect(x as f32, y as f32, w as f32, h as f32).inset(-out, -out), (ROUND * scale).round() + out)
}

pub struct Ring {
    show: isize,
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    area: [i32; 4],
    now: Option<(Frame, Around, Line)>,
    /// Those that fade away.
    gone: Vec<Frame>,
}
impl Drop for Ring {
    fn drop(&mut self) {
        win::destroy(self.show);
    }
}
impl Ring {
    pub fn new(gfx: &Rc<Gfx>) -> Result<Ring> {
        // All screens at once, as a window can be on two of them.
        let area = util::desktop();
        let show = win::clear(area)?;
        let make = || -> Result<_> {
            let c = &gfx.compositor;
            let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(util::hwnd(show), false)? };
            let root = c.CreateContainerVisual()?;
            target.SetRoot(&root)?;
            Ok((target, root))
        };
        let (target, root) = make().inspect_err(|_| win::destroy(show))?;
        Ok(Ring { show, gfx: gfx.clone(), _target: target, root, area, now: None, gone: vec![] })
    }
    /// The window it goes around.
    pub fn win(&self) -> Option<isize> {
        self.now.as_ref().map(|n| n.1.win)
    }
    /// Go around this window, or around none. It is at once where the window is, and fades in around another.
    pub fn go(&mut self, to: Option<(Around, Line)>, time: Duration) -> Result<()> {
        let same = |n: &(Frame, Around, Line)| to.is_some_and(|(a, l)| n.1.win == a.win && n.1.scale == a.scale && n.2 == l);
        if !self.now.as_ref().is_some_and(same) {
            if let Some((f, ..)) = self.now.take() {
                fade(&f.visual, None, 0.0, time, Duration::ZERO)?;
                self.gone.push(f);
            }
        }
        let Some((a, line)) = to else { return Ok(()) };
        self.cover()?;
        let (r, round) = outside(a.seen, line.width, a.scale);
        let r = r.offset(-self.area[0] as f32, -self.area[1] as f32);
        if self.now.is_none() {
            let f = Frame::new(&self.gfx, (self.area[2] as f32, self.area[3] as f32), thick(line.width, a.scale), line.colour)?;
            self.root.Children()?.InsertAtTop(&f.visual)?;
            f.go(r, round, None, time)?;
            self.now = Some((f, a, line));
            win::visible(self.show, true);
        } else if let Some((f, was, _)) = &mut self.now {
            f.go(r, round, None, Duration::ZERO)?;
            *was = a;
        }
        tiles::above(self.show, a.win);
        Ok(())
    }
    /// The screens may have changed.
    fn cover(&mut self) -> Result<()> {
        let area = util::desktop();
        if area == self.area {
            return Ok(());
        }
        self.area = area;
        win::place(self.show, area[0], area[1], area[2], area[3]);
        let all = self.now.iter().map(|n| &n.0).chain(&self.gone);
        all.into_iter().try_for_each(|f| f.spread((area[2] as f32, area[3] as f32)))
    }
    /// What has faded away need not be there any more, and without a line neither need its window.
    pub fn rest(&mut self) {
        if let Ok(c) = self.root.Children() {
            self.gone.drain(..).for_each(|f| drop(c.Remove(&f.visual)));
        }
        if self.now.is_none() {
            win::visible(self.show, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_line_begins_where_that_of_windows_is() {
        let at = |width, scale| {
            let (r, q) = outside([100, 50, 800, 600], width, scale);
            ([r.x, r.y, r.right(), r.bottom()], q)
        };
        assert_eq!(at(1.0, 1.0), ([100.0, 50.0, 900.0, 650.0], 8.0), "the same pixel");
        assert_eq!(at(3.0, 1.0), ([98.0, 48.0, 902.0, 652.0], 10.0));
        assert_eq!(at(2.0, 1.5), ([98.0, 48.0, 902.0, 652.0], 14.0), "as thick for the eye on every screen");
        assert_eq!(thick(1.0, 0.4), 1.0, "never less than a pixel");
    }
}
