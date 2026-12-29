//! What painting takes, for `--measure`. Unless somebody measures, all of it is a look at one flag.
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Instant;

static ON: AtomicBool = AtomicBool::new(false);

/// What has been painted since the last look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    /// How often a view said what there is, how many pieces that were and how many milliseconds it took.
    pub looks: u64,
    pub pieces: u64,
    pub looking: f64,
    /// How often something was painted for it, how many pixels and how long that took.
    pub paints: u64,
    pub pixels: u64,
    pub painting: f64,
}
thread_local! {
    static NOW: Cell<Tally> = const { Cell::new(Tally { looks: 0, pieces: 0, looking: 0.0, paints: 0, pixels: 0, painting: 0.0 }) };
}

/// Count from now on, or no longer.
pub fn count(on: bool) {
    ON.store(on, Relaxed);
}
/// What there was since the last time.
pub fn take() -> Tally {
    NOW.take()
}
/// Something begins, if somebody wants to know.
pub(crate) fn begin() -> Option<Instant> {
    ON.load(Relaxed).then(Instant::now)
}
fn since(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}
pub(crate) fn look(from: Option<Instant>, pieces: usize) {
    if let Some(from) = from {
        let t = NOW.get();
        NOW.set(Tally { looks: t.looks + 1, pieces: t.pieces + pieces as u64, looking: t.looking + since(from), ..t });
    }
}
pub(crate) fn paint(from: Option<Instant>, pixels: u64) {
    if let Some(from) = from {
        let t = NOW.get();
        NOW.set(Tally { paints: t.paints + 1, pixels: t.pixels + pixels, painting: t.painting + since(from), ..t });
    }
}
