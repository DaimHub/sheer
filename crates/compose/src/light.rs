//! The light under the pointer. Every part of a page has one, and nothing there lights up in any other way, so what one button does all
//! of them do. It comes up where there was none, glides to what lies beside that, and takes on its size and its corners. Where
//! something lies further away, or on top, or takes a light of another colour, it goes out in the one place while it comes up in
//! the other. All of this runs on one spring, so nothing lights up, goes dark or gets somewhere else at once. Sizes are physical
//! pixels.
use crate::gfx::Gfx;
use crate::glass::{drive_after, ui_color};
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::Vector2;

/// Where a beam is, how large and how round, and how much of it shows.
const NAMES: [&HSTRING; 6] = [h!("px"), h!("py"), h!("w"), h!("h"), h!("r"), h!("a")];
const SHOWS: usize = 5;
/// Nobody sees less of it than that.
const DARK: f32 = 0.02;

/// How thick the outline is, 0 for a light that fills its place, and its colour.
pub type Look = (f32, Color);

/// Light in one place. The compositor makes it of six numbers and moves each of them by itself.
struct Beam {
    visual: ShapeVisual,
    shape: CompositionSpriteShape,
    props: CompositionPropertySet,
    values: [Animated; 6],
    /// What it is on, and how round that is.
    on: (Rect, f32),
    look: Look,
}

impl Beam {
    fn new(gfx: &Gfx, area: (f32, f32)) -> Result<Beam> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        NAMES.iter().try_for_each(|n| props.InsertScalar(n, 0.0))?;
        let (visual, geo) = (c.CreateShapeVisual()?, c.CreateRoundedRectangleGeometry()?);
        let follow = |o: CompositionObject, name: &HSTRING, by: &HSTRING| {
            let x = c.CreateExpressionAnimationWithExpression(by)?;
            x.SetReferenceParameter(h!("p"), &props)?;
            o.StartAnimation(name, &x)
        };
        follow(geo.cast()?, h!("Offset"), h!("Vector2(p.px, p.py)"))?;
        follow(geo.cast()?, h!("Size"), h!("Vector2(Max(p.w, 0), Max(p.h, 0))"))?;
        follow(geo.cast()?, h!("CornerRadius"), h!("Vector2(Max(p.r, 0), Max(p.r, 0))"))?;
        follow(visual.cast()?, h!("Opacity"), h!("Max(p.a, 0)"))?;
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        visual.Shapes()?.Append(&shape)?;
        let b = Beam { visual, shape, props, values: [Animated::new(0.0); 6], on: Default::default(), look: (0.0, Color::WHITE.alpha(0.0)) };
        b.spread(area)?;
        Ok(b)
    }
    fn spread(&self, area: (f32, f32)) -> Result<()> {
        self.visual.SetSize(Vector2 { X: area.0, Y: area.1 })
    }
    fn dress(&mut self, gfx: &Gfx, look: Look) -> Result<()> {
        if self.look == look {
            return Ok(());
        }
        self.look = look;
        let ((line, col), none) = (look, None::<&CompositionBrush>);
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        if line > 0.0 {
            self.shape.SetStrokeThickness(line)?;
            self.shape.SetStrokeBrush(&b)?;
            self.shape.SetFillBrush(none)
        } else {
            self.shape.SetFillBrush(&b)?;
            self.shape.SetStrokeBrush(none)
        }
    }
    fn seen(&self, now: Instant) -> bool {
        self.values[SHOWS].value(now) > DARK
    }
    /// Not on its way out.
    fn lit(&self) -> bool {
        self.values[SHOWS].target() > 0.0
    }
    /// Send one of its numbers on its way, `after` a while, or put it there. One that is on its way there already goes on.
    fn send(&mut self, i: usize, to: f32, on: Option<Spring>, after: Duration, now: Instant) -> Result<()> {
        let v = &mut self.values[i];
        if v.target() == to && (on.is_some() || v.settled(now)) {
            return Ok(());
        }
        drive_after(&self.props, NAMES[i], v, to, on, after, now)
    }
    /// Take the shape of what it is on, drawn in by `by`.
    fn fit(&mut self, by: f32, on: Option<Spring>, now: Instant) -> Result<()> {
        let line = self.look.0;
        let (r, q) = (self.on.0.inset(line / 2.0 + by, line / 2.0 + by), self.on.1 - line / 2.0);
        let q = q.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        [r.x, r.y, r.w, r.h, q].into_iter().enumerate().try_for_each(|(i, v)| self.send(i, v, on, Duration::ZERO, now))
    }
    /// What it is on has got another place without having moved, so it has not moved either.
    fn shift(&mut self, by: (f32, f32), now: Instant) -> Result<()> {
        self.on.0 = self.on.0.offset(by.0, by.1);
        for (i, by) in [by.0, by.1].into_iter().enumerate().filter(|b| b.1 != 0.0) {
            let v = &mut self.values[i];
            v.shift(by);
            let (to, on) = (v.target(), (!v.settled(now)).then_some(v.spring));
            drive_after(&self.props, NAMES[i], v, to, on, Duration::ZERO, now)?;
        }
        Ok(())
    }
}

pub struct Light {
    /// It belongs above what is painted. There is nothing in it before somebody points at something.
    pub visual: ContainerVisual,
    /// How large that is what it can be on.
    area: Cell<(f32, f32)>,
    /// One that is lit, and those that have not gone out yet, or are used again. So there are no more of them than places somebody can
    /// point at within a moment.
    beams: RefCell<Vec<Beam>>,
    /// The one that is lit, or was the last to be.
    at: Cell<usize>,
}

impl Light {
    pub fn new(gfx: &Gfx, area: (f32, f32)) -> Result<Light> {
        Ok(Light { visual: gfx.compositor.CreateContainerVisual()?, area: Cell::new(area), beams: RefCell::default(), at: Cell::new(0) })
    }
    /// Shine on this, which has corners as round as `q`. Things no further apart than `near` are never too far from each other for it
    /// to glide from one to the other.
    #[allow(clippy::too_many_arguments)]
    pub fn go(&self, gfx: &Gfx, r: Rect, q: f32, look: Look, near: f32, on: Option<Spring>, now: Instant) -> Result<()> {
        let mut all = self.beams.borrow_mut();
        let glides = |b: &&mut Beam| b.seen(now) && b.look == look && (b.on.0 == r || b.on.0.beside(&r, near));
        if all.get_mut(self.at.get()).filter(glides).is_none() {
            if let Some(b) = all.get_mut(self.at.get()) {
                b.send(SHOWS, 0.0, on, Duration::ZERO, now)?;
            }
            // One that is only just going out there comes back. Any other one is dark, and comes up from nothing.
            let back = all.iter().position(|b| b.on.0 == r && b.look == look && b.seen(now));
            let i = back.or_else(|| all.iter().position(|b| !b.seen(now))).unwrap_or(all.len());
            if i == all.len() {
                let b = Beam::new(gfx, self.area.get())?;
                self.visual.Children()?.InsertAtTop(&b.visual)?;
                all.push(b);
            }
            if back.is_none() {
                let b = &mut all[i];
                b.values[SHOWS].set(0.0);
                b.on = (r, q);
                b.dress(gfx, look)?;
                b.fit(0.0, None, now)?;
            }
            self.at.set(i);
        }
        let b = &mut all[self.at.get()];
        // Under a finger it stays drawn in.
        if b.on != (r, q) {
            b.on = (r, q);
            b.fit(0.0, on, now)?;
        }
        b.send(SHOWS, 1.0, on, Duration::ZERO, now)
    }
    /// Go out, `after` a while.
    pub fn leave(&self, on: Option<Spring>, after: Duration, now: Instant) -> Result<()> {
        self.beams.borrow_mut().iter_mut().try_for_each(|b| b.send(SHOWS, 0.0, on, after, now))
    }
    /// Draw in by `by` under a finger, and out again with 0.
    pub fn squeeze(&self, by: f32, on: Option<Spring>, now: Instant) -> Result<()> {
        let (mut all, at) = (self.beams.borrow_mut(), self.at.get());
        all.iter_mut().enumerate().filter(|(i, b)| on.is_some() && (by == 0.0 || *i == at && b.lit())).try_for_each(|(_, b)| b.fit(by, on, now))
    }
    /// What it can be on is larger now, or smaller, and all that is there has got a place `by` further on.
    pub fn spread(&self, area: (f32, f32), by: (f32, f32), now: Instant) -> Result<()> {
        self.area.set(area);
        self.beams.borrow_mut().iter_mut().try_for_each(|b| {
            b.spread(area)?;
            b.shift(by, now)
        })
    }
    /// Go on with what `old` has lit, on what has taken the place of that. This one has not been on anything yet.
    pub fn take_over(&self, old: &Light) -> Result<()> {
        let kids = self.visual.Children()?;
        for b in old.beams.borrow().iter() {
            old.visual.Children()?.Remove(&b.visual)?;
            kids.InsertAtTop(&b.visual)?;
            b.spread(self.area.get())?;
        }
        self.at.set(old.at.get());
        self.beams.replace(old.beams.take());
        Ok(())
    }
    /// Put it once more where it belongs, wherever it has got to.
    pub fn settle(&self, now: Instant) -> Result<()> {
        for b in self.beams.borrow_mut().iter_mut() {
            for (v, name) in b.values.iter_mut().zip(NAMES).filter(|(v, _)| v.settled(now)) {
                let to = v.target();
                drive_after(&b.props, name, v, to, None, Duration::ZERO, now)?;
            }
        }
        Ok(())
    }
    /// What there is of it at that moment: each place, how round it is there, and how much of it shows.
    pub fn seen(&self, now: Instant) -> Vec<(Rect, f32, f32)> {
        let all = self.beams.borrow();
        all.iter().map(|b| b.values.map(|v| v.value(now))).map(|[x, y, w, h, q, o]| (rect(x, y, w, h), q, o)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::CoIncrementMTAUsage;
    use windows::Win32::System::WinRT::*;

    /// A page grows under the light, is built anew or gets other colours, and somebody clicks: none of that can be seen of it, apart from what
    /// was meant to be.
    #[test]
    fn it_goes_on_whatever_happens_to_its_page() {
        // Windows would unload the compositor under other tests that still draw.
        let _ = unsafe { CoIncrementMTAUsage() };
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        let gfx = Gfx::new().unwrap();
        let (fill, line) = ((0.0, Color::WHITE), (3.0, Color::WHITE));
        let (spring, start) = (Some(Spring::new(32.0, 1.0)), Instant::now());
        let after = |ms| start + Duration::from_millis(ms);
        let near = |a: (Rect, f32, f32), b: (Rect, f32, f32)| {
            let all = |(r, q, o): (Rect, f32, f32)| [r.x, r.y, r.w, r.h, q, o];
            assert!(all(a).into_iter().zip(all(b)).all(|(a, b)| (a - b).abs() < 0.01), "{a:?} is not {b:?}");
        };
        let (a, b) = (rect(100.0, 4.0, 60.0, 24.0), rect(162.0, 4.0, 200.0, 24.0));
        let light = Light::new(&gfx, (400.0, 32.0)).unwrap();
        let go = |l: &Light, r, look, on, ms| l.go(&gfx, r, 12.0, look, 64.0, on, after(ms)).unwrap();
        go(&light, a, fill, spring, 0);
        assert_eq!(light.seen(start)[0].2, 0.0, "it comes up from nothing");
        near(light.seen(after(400))[0], (a, 12.0, 1.0));

        // On its way to the next one the page grows, and that is somewhere else on it now.
        go(&light, b, fill, spring, 400);
        let half = light.seen(after(440))[0];
        assert!(half.0.x > a.x && half.0.x < b.x && half.0.w > a.w && half.0.w < b.w && half.2 > 0.999, "{half:?}");
        light.spread((500.0, 32.0), (50.0, 7.0), after(440)).unwrap();
        near(light.seen(after(440))[0], (half.0.offset(50.0, 7.0), half.1, half.2));
        let b = b.offset(50.0, 7.0);
        light.settle(after(450)).unwrap();
        near(light.seen(after(900))[0], (b, 12.0, 1.0));

        // It gives way to a finger, stays like that as long as it is on the same thing, and comes back.
        light.squeeze(2.0, spring, after(900)).unwrap();
        go(&light, b, fill, spring, 950);
        near(light.seen(after(1400))[0], (b.inset(2.0, 2.0), 10.0, 1.0));
        light.squeeze(0.0, spring, after(1400)).unwrap();
        near(light.seen(after(1900))[0], (b, 12.0, 1.0));

        // A new page takes the place of this one, and has other colours: one light gives way to the other. An outline lies within what
        // it is around.
        let next = Light::new(&gfx, (500.0, 32.0)).unwrap();
        next.take_over(&light).unwrap();
        assert!(light.seen(after(1900)).is_empty());
        near(next.seen(after(1900))[0], (b, 12.0, 1.0));
        go(&next, b, line, spring, 1900);
        let [old, new] = [0, 1].map(|i| next.seen(after(1900))[i]);
        assert!(old.2 > 0.999 && new.2 == 0.0, "{old:?} {new:?}");
        let [old, new] = [0, 1].map(|i| next.seen(after(2300))[i]);
        assert_eq!(old.2, 0.0);
        near(new, (b.inset(1.5, 1.5), 10.5, 1.0));
        // Back again before it has gone, it is the same one that comes back.
        go(&next, b, fill, spring, 2400);
        go(&next, b, line, spring, 2430);
        assert_eq!(next.seen(after(2430)).len(), 2);
        near(next.seen(after(2900))[1], (b.inset(1.5, 1.5), 10.5, 1.0));

        // It stays on over a gap, and goes out where there is nothing any more.
        next.leave(spring, Duration::from_millis(45), after(3000)).unwrap();
        assert!(next.seen(after(3044))[1].2 > 0.999 && next.seen(after(3080))[1].2 < 0.8 && next.seen(after(3500))[1].2 == 0.0);
        // Where nothing is to move it is there at once.
        go(&next, a, fill, None, 4000);
        near(next.seen(after(4000))[0], (a, 12.0, 1.0));
        assert_eq!(next.seen(after(4000)).len(), 2);
    }
}
