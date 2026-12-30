//! Springs that can be interrupted at any moment without a jump, and the motion
//! tokens the shell is built from. No OS code.

use std::time::{Duration, Instant};

/// A mass-1 spring. `omega` is the undamped angular frequency in rad/s, `zeta` the damping ratio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub omega: f32,
    pub zeta: f32,
}

impl Spring {
    pub const fn new(omega: f32, zeta: f32) -> Self {
        Self { omega, zeta }
    }

    /// What Windows calls the period of a spring animation. Despite the name it is not the time of
    /// one oscillation but the inverse of the angular frequency (measured, not documented).
    pub fn period(&self) -> Duration {
        Duration::from_secs_f32(1.0 / self.omega)
    }

    /// Position and velocity `t` seconds after starting at `x0` with velocity `v0`.
    pub fn sample(&self, x0: f32, v0: f32, target: f32, t: f32) -> (f32, f32) {
        let (w, z, d) = (self.omega, self.zeta, x0 - target);
        if t <= 0.0 {
            return (x0, v0);
        }
        if (z - 1.0).abs() < 1e-3 {
            let c = v0 + w * d;
            let e = (-w * t).exp();
            return (target + (d + c * t) * e, (c - w * (d + c * t)) * e);
        }
        if z < 1.0 {
            let wd = w * (1.0 - z * z).sqrt();
            let e = (-z * w * t).exp();
            let b = (v0 + z * w * d) / wd;
            let (s, c) = (wd * t).sin_cos();
            let x = e * (d * c + b * s);
            let v = -z * w * x + e * wd * (b * c - d * s);
            return (target + x, v);
        }
        let q = w * (z * z - 1.0).sqrt();
        let (r1, r2) = (-z * w + q, -z * w - q);
        let c2 = (v0 - r1 * d) / (r2 - r1);
        let c1 = d - c2;
        let (e1, e2) = ((r1 * t).exp(), (r2 * t).exp());
        (target + c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
    }

    /// Time after which it stays within `eps` of what it has to go, however fast it was to begin with: of the distance, and of
    /// the way it would swing without one.
    pub fn settle(&self, eps: f32) -> f32 {
        let (w, z) = (self.omega, self.zeta);
        if (z - 1.0).abs() < 1e-3 {
            // (1 + x)·e⁻ˣ = eps. It creeps up to its target for longer than e⁻ˣ alone would.
            let x = (0..8).fold(-eps.ln(), |x, _| ((1.0 + x) / eps).ln());
            return x / w;
        }
        let q = (z * z - 1.0).abs().sqrt();
        let (most, decay) = if z < 1.0 { ((1.0 + 1.0 / (q * q)).sqrt(), z) } else { (1.0 + 1.0 / q, z - q) };
        (most / eps).ln() / (decay * w)
    }

    pub fn overshoot(&self) -> f32 {
        if self.zeta >= 1.0 {
            0.0
        } else {
            (-self.zeta * std::f32::consts::PI / (1.0 - self.zeta * self.zeta).sqrt()).exp()
        }
    }
}

/// A value on a spring. Mirrors what the compositor runs, so a new target can start
/// from the exact position and velocity on screen.
#[derive(Clone, Copy, Debug)]
pub struct Animated {
    pub spring: Spring,
    from: f32,
    velocity: f32,
    target: f32,
    start: Instant,
    instant: bool,
}

impl Animated {
    pub fn new(value: f32) -> Self {
        Self { spring: Spring::new(15.0, 1.0), from: value, velocity: 0.0, target: value, start: Instant::now(), instant: true }
    }
    pub fn target(&self) -> f32 {
        self.target
    }
    /// Where it set out.
    pub fn from(&self) -> f32 {
        self.from
    }
    pub fn at(&self, now: Instant) -> (f32, f32) {
        if self.instant {
            return (self.target, 0.0);
        }
        let t = now.saturating_duration_since(self.start).as_secs_f32();
        if t > self.spring.settle(0.0005) {
            return (self.target, 0.0);
        }
        self.spring.sample(self.from, self.velocity, self.target, t)
    }
    pub fn value(&self, now: Instant) -> f32 {
        self.at(now).0
    }
    /// How long until it is within `eps` of its target and stays there.
    pub fn left(&self, now: Instant, eps: f32) -> Duration {
        if self.settled(now) {
            return Duration::ZERO;
        }
        let gone = now.saturating_duration_since(self.start).as_secs_f32();
        const STEP: f32 = 0.004;
        let steps = ((self.spring.settle(0.0005) - gone) / STEP).max(0.0) as u32;
        let far = |i: &u32| (self.spring.sample(self.from, self.velocity, self.target, gone + *i as f32 * STEP).0 - self.target).abs() > eps;
        (0..=steps).rev().find(far).map_or(Duration::ZERO, |i| Duration::from_secs_f32((i + 1) as f32 * STEP))
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.instant || now.saturating_duration_since(self.start).as_secs_f32() > self.spring.settle(0.0005)
    }
    pub fn set(&mut self, value: f32) {
        *self = Self { target: value, from: value, velocity: 0.0, instant: true, ..*self };
    }
    /// All of its way lies somewhere else now, and it goes on there.
    pub fn shift(&mut self, by: f32) {
        self.from += by;
        self.target += by;
    }
    /// Head for `target`, keeping position and velocity. Returns the starting velocity.
    pub fn go(&mut self, now: Instant, target: f32, spring: Option<Spring>) -> f32 {
        let Some(spring) = spring else {
            self.set(target);
            return 0.0;
        };
        let (x, v) = self.at(now);
        *self = Self { spring, from: x, velocity: v, target, start: now, instant: (x - target).abs() < 1e-4 && v.abs() < 1e-3 };
        v
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Style {
    #[default]
    Springy,
    Calm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Speed {
    Relaxed,
    #[default]
    Normal,
    Snappy,
}

/// Every duration and spring in the shell comes from here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Motion {
    pub style: Style,
    pub speed: Speed,
    /// No animations are wanted: everything arrives at once.
    pub reduced: bool,
}

impl Motion {
    fn k(&self) -> f32 {
        match self.speed {
            Speed::Relaxed => 0.72,
            Speed::Normal => 1.0,
            Speed::Snappy => 1.4,
        }
    }
    fn spring(&self, omega: f32, zeta: f32) -> Option<Spring> {
        if self.reduced {
            return None;
        }
        let zeta = if self.style == Style::Calm { 1.0 } else { zeta };
        Some(Spring::new(omega * self.k(), zeta))
    }
    fn time(&self, ms: f32) -> Duration {
        if self.reduced {
            Duration::ZERO
        } else {
            Duration::from_secs_f32(ms / 1000.0 / self.k())
        }
    }
    /// The pill growing into a panel, what opens at the status bar, others making room. It stops where it should, like everything
    /// that glass does: all that is on it would go too far with it and come back, and that reads as one movement too many.
    pub fn panel(&self) -> Option<Spring> {
        self.spring(20.0, 1.0)
    }
    /// The same for what the pointer is waiting for: a menu, the windows of an app, a tip, the outline of the place a window is to have.
    pub fn hurry(&self) -> Option<Spring> {
        self.spring(28.0, 1.0)
    }
    /// Shrinking back.
    pub fn retreat(&self) -> Option<Spring> {
        self.spring(19.0, 1.0)
    }
    /// How long something can be seen that closes up to nothing on that.
    pub fn vanishing(&self) -> Duration {
        self.time(320.0)
    }
    /// Selection rings, dragged things finding their place, icon magnification.
    pub fn follow(&self) -> Option<Spring> {
        self.spring(22.0, 0.82)
    }
    /// Windows on their way to another place. They never go too far, or two of them would lie on each other for a moment.
    pub fn glide(&self) -> Option<Spring> {
        self.spring(15.0, 1.0)
    }
    /// One line of a song giving way to the next: slow enough to be seen, done long before the one after it.
    pub fn verse(&self) -> (Option<Spring>, Duration) {
        (self.spring(11.0, 0.85), self.time(240.0))
    }
    pub fn content_in(&self) -> Duration {
        self.time(150.0)
    }
    pub fn content_out(&self) -> Duration {
        self.time(80.0)
    }
    pub fn popover(&self) -> Duration {
        self.time(140.0)
    }
    /// What floats going back into the button it came from.
    pub fn fold(&self) -> Duration {
        self.time(210.0)
    }
    /// Coming over the edge of the screen. `near` is 1 at the pointer and falls to 0 far from it:
    /// what is close is the fastest, so the bar looks fullest where the pointer is.
    pub fn emerge(&self, near: f32) -> Option<Spring> {
        self.spring(31.0 + 9.0 * near, 1.0)
    }
    /// Going back over it.
    pub fn sink(&self) -> Option<Spring> {
        self.spring(18.0, 1.0)
    }
    /// How long that can be seen.
    pub fn sinking(&self) -> Duration {
        self.time(260.0)
    }
    /// When the wave that starts at the pointer gets `far` away from it.
    pub fn wave(&self, far: f32) -> Duration {
        self.time((far / 8.0).clamp(0.0, 120.0))
    }
    /// An icon that was let go, or has just appeared. It is small and has nothing on it that would swing along.
    pub fn bounce(&self) -> Option<Spring> {
        self.spring(25.0, 0.42)
    }
    /// What hangs on the pointer swings back.
    pub fn swing(&self) -> Option<Spring> {
        self.spring(13.0, 0.5)
    }
    /// One hop of an icon, from the ground to the ground.
    pub fn hop(&self) -> Duration {
        if self.style == Style::Calm {
            Duration::ZERO
        } else {
            self.time(520.0)
        }
    }
    /// Light spreading from a click.
    pub fn bloom(&self) -> Duration {
        self.time(420.0)
    }
    /// A picture on its way across the screen; not at all for those who like it calm.
    pub fn flight(&self) -> Duration {
        if self.style == Style::Calm {
            Duration::ZERO
        } else {
            self.time(560.0)
        }
    }
    /// What answers the pointer: the light under it, and what gives way to a finger. It never goes too far, or the light would
    /// flicker and reach over its button.
    pub fn feedback(&self) -> Option<Spring> {
        self.spring(32.0, 1.0)
    }
    /// How long the light stays when the pointer is on nothing. It may only be crossing the gap between two buttons.
    pub fn linger(&self) -> Duration {
        self.time(45.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrives_and_overshoots_as_configured() {
        let s = Spring::new(15.0, 0.7);
        let peak = (0..2000).map(|i| s.sample(0.0, 0.0, 1.0, i as f32 / 1000.0).0).fold(0.0, f32::max);
        assert!((peak - 1.0 - s.overshoot()).abs() < 1e-3);
        assert!((s.sample(0.0, 0.0, 1.0, 3.0).0 - 1.0).abs() < 1e-4);
    }

    #[test]
    fn leaving_can_be_seen() {
        for speed in [Speed::Relaxed, Speed::Normal, Speed::Snappy] {
            let m = Motion { speed, ..Default::default() };
            let gone = |part: f32| m.sink().unwrap().sample(0.0, 0.0, 1.0, m.sinking().as_secs_f32() * part).0;
            assert!(gone(0.2) < 0.4 && gone(1.0) > 0.9, "{speed:?}: {} {}", gone(0.2), gone(1.0));
        }
    }

    #[test]
    fn what_closes_up_can_be_seen_doing_so() {
        for speed in [Speed::Relaxed, Speed::Normal, Speed::Snappy] {
            for style in [Style::Springy, Style::Calm] {
                let m = Motion { speed, style, ..Default::default() };
                let left = |part: f32| m.retreat().unwrap().sample(1.0, 0.0, 0.0, m.vanishing().as_secs_f32() * part).0;
                assert!(left(0.2) > 0.6 && left(0.5) > 0.15, "{speed:?}: {} {}", left(0.2), left(0.5));
                assert!((0..=100).all(|i| left(i as f32 / 100.0) >= 0.0) && left(1.0) < 0.05, "{speed:?}: {}", left(1.0));
            }
        }
    }

    #[test]
    fn it_is_there_when_it_says_so() {
        let t0 = Instant::now();
        for z in [0.5, 0.78, 1.0, 1.6] {
            let mut a = Animated::new(0.0);
            assert_eq!(a.left(t0, 1.0), Duration::ZERO);
            a.go(t0, 300.0, Some(Spring::new(21.0, z)));
            let there = a.left(t0, 1.0);
            assert!((a.value(t0 + there - Duration::from_millis(4)) - 300.0).abs() > 1.0, "{z}: not sooner");
            for ms in (0..1000).step_by(5) {
                assert!((a.value(t0 + there + Duration::from_millis(ms)) - 300.0).abs() <= 1.0, "{z}: and it stays");
            }
            let later = a.left(t0 + there / 2, 1.0);
            assert!(later.abs_diff(there / 2) <= Duration::from_millis(5), "{z}: {later:?} of {there:?}");
        }
    }
    #[test]
    fn velocity_is_the_derivative() {
        for z in [0.5, 0.8, 1.0, 1.6] {
            let s = Spring::new(12.0, z);
            let h = 1e-3;
            for t in [0.05f32, 0.2, 0.5] {
                let d = (s.sample(3.0, -4.0, 8.0, t + h).0 - s.sample(3.0, -4.0, 8.0, t - h).0) / (2.0 * h);
                assert!((d - s.sample(3.0, -4.0, 8.0, t).1).abs() < 0.05, "zeta {z} t {t}");
            }
        }
    }

    #[test]
    fn interrupting_does_not_jump() {
        let t0 = Instant::now();
        let mut a = Animated::new(0.0);
        a.go(t0, 100.0, Some(Spring::new(15.0, 0.75)));
        let mid = t0 + Duration::from_millis(90);
        let (x, v) = a.at(mid);
        a.go(mid, 20.0, Some(Spring::new(19.0, 1.0)));
        let (x2, v2) = a.at(mid);
        assert!((x - x2).abs() < 1e-3 && (v - v2).abs() < 1e-2 && v > 0.0);
    }

    /// Whatever is opened, closed and turned round in the middle of it, in every style and at every speed: nothing jumps, nothing
    /// changes its speed all of a sudden, nothing goes further than it should, and in the end it is exactly there.
    #[test]
    fn however_often_it_is_interrupted() {
        let mut lot = 0x2545_F491_4F6C_DD1Du64;
        let mut any = |from: f32, to: f32| {
            lot ^= lot << 13;
            lot ^= lot >> 7;
            lot ^= lot << 17;
            from + (to - from) * ((lot >> 40) as f32 / (1u64 << 24) as f32)
        };
        for i in 0..1500 {
            let m = Motion { style: [Style::Springy, Style::Calm][i % 2], speed: [Speed::Relaxed, Speed::Normal, Speed::Snappy][i % 3], reduced: false };
            let springs = [m.panel(), m.hurry(), m.retreat(), m.follow(), m.glide(), m.emerge(any(0.0, 1.0)), m.sink(), m.bounce(), m.swing(), m.feedback()].map(Option::unwrap);
            // Pixels, or a part between 0 and 1.
            let size = if i % 5 == 0 { 1.0 } else { any(10.0, 2000.0) };
            let (mut now, mut a) = (Instant::now(), Animated::new(any(-size, size)));
            let (mut furthest, mut fastest) = (size, 0f32);
            for turn in 0..1 + i % 7 {
                let spring = springs[any(0.0, 9.99) as usize];
                let (x, v) = a.at(now);
                a.go(now, any(-size, size), Some(spring));
                let (x2, v2) = a.at(now);
                assert!((x - x2).abs() <= size * 1e-4 && (v - v2).abs() <= size * 0.02, "{i}.{turn}: {x} {v} becomes {x2} {v2}");
                // As far as it could swing from here, and as fast as it could get.
                let sway = (x - a.target()).abs() + v.abs() / spring.omega;
                furthest = furthest.max(a.target().abs() + sway * 1.5);
                fastest = fastest.max(sway * spring.omega * 2.0);
                let calm = v == 0.0 && spring.zeta >= 1.0;
                let mut last = x;
                for _ in 0..any(1.0, 300.0) as u32 {
                    now += Duration::from_millis(2);
                    let (x, v) = a.at(now);
                    assert!((x - last).abs() <= fastest * 0.002 + sway * 0.0006, "{i}.{turn}: from {last} to {x} at once");
                    assert!(x.abs() <= furthest && v.is_finite(), "{i}.{turn}: {x} is out of bounds");
                    assert!(!calm || (x - a.target()) * (last - a.target()) >= -sway * 1e-4, "{i}.{turn}: it went too far");
                    last = x;
                }
            }
            let (left, mut last) = (a.left(now, 0.0), a.value(now));
            while !a.settled(now) {
                now += Duration::from_millis(1);
                let x = a.value(now);
                assert!((x - last).abs() <= fastest * 0.001 + size * 0.002, "{i}: the last step from {last} to {x}");
                last = x;
            }
            assert!(a.at(now) == (a.target(), 0.0), "{i}: it is not there");
            assert!(left < Duration::from_secs(4), "{i}: it takes {left:?}");
        }
    }

    #[test]
    fn it_ends_where_nobody_sees_it() {
        for z in [0.3, 0.42, 0.78, 0.95, 0.9985, 1.0, 1.05, 1.6] {
            let s = Spring::new(19.0, z);
            for (d, v) in [(1000f32, 0f32), (0.0, 20_000.0), (700.0, 9000.0), (700.0, -9000.0)] {
                let end = s.settle(0.0005);
                let most = d + v.abs() / s.omega;
                for ms in 0..400 {
                    let x = s.sample(d, v, 0.0, end + ms as f32 / 1000.0).0;
                    assert!(x.abs() <= most * 0.00051, "{z}: {x} is left of {d} and {v}");
                }
            }
        }
    }

    #[test]
    fn reduced_motion_is_instant() {
        let m = Motion { reduced: true, ..Default::default() };
        assert!(m.panel().is_none() && m.content_in().is_zero());
        let mut a = Animated::new(0.0);
        a.go(Instant::now(), 5.0, m.panel());
        assert_eq!(a.value(Instant::now()), 5.0);
    }

    #[test]
    fn the_wave_starts_at_the_pointer() {
        let m = Motion::default();
        assert!(m.wave(0.0).is_zero() && m.wave(-5.0).is_zero());
        assert!(m.wave(100.0) < m.wave(300.0) && m.wave(1e6) <= Duration::from_millis(121));
        assert!(m.emerge(1.0).unwrap().omega > m.emerge(0.0).unwrap().omega);
    }

    /// Whatever moves glass gets there without ever having been too far, not even by a part of a pixel.
    #[test]
    fn glass_stops_where_it_should() {
        for speed in [Speed::Relaxed, Speed::Normal, Speed::Snappy] {
            for style in [Style::Springy, Style::Calm] {
                let m = Motion { speed, style, ..Default::default() };
                let all = [m.panel(), m.hurry(), m.retreat(), m.emerge(0.0), m.emerge(0.4), m.emerge(1.0), m.sink(), m.feedback()];
                for s in all.map(Option::unwrap) {
                    let mut last = 0.0;
                    for ms in 0..1500 {
                        let x = s.sample(0.0, 0.0, 2000.0, ms as f32 / 1000.0).0;
                        assert!(x >= last - 0.001 && x <= 2000.001, "{style:?} {speed:?} {s:?}: {last}, then {x}");
                        last = x;
                    }
                    assert!(last > 1999.9, "{style:?} {speed:?} {s:?}: {last}");
                }
            }
        }
    }

    #[test]
    fn calm_never_overshoots() {
        let m = Motion { style: Style::Calm, ..Default::default() };
        assert!([m.follow(), m.bounce(), m.swing()].iter().flatten().all(|s| s.overshoot() == 0.0));
        assert!(m.hop().is_zero());
    }
}
