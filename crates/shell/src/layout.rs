//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Bar, Edge, Hide, Island, Perch, Zone};
use smooth_core::layout::{closes, fit_apps, grow, rows, Item, Placed, Seat};
use smooth_core::{rect, Between, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
/// How far panels stay from the edges of the screen at least.
const MARGIN: f32 = 8.0;
/// Whether that is something on the status bar. What belongs to it hangs down from there.
fn hangs(ctx: Ctx, from: Rect) -> bool {
    from.cy() < ctx.over
}
/// How deep the strip is that is kept free for the bar.
pub fn strip(st: &State) -> f32 {
    st.cfg.bar.distance + bar::ROW_H + 4.0
}
/// How far the islands move towards the edge to lie in the middle of the strip, when that is one piece of glass.
pub fn sink(st: &State) -> f32 {
    ((st.cfg.bar.distance - 4.0) / 2.0).round()
}

/// Whether the islands go from right to left, as the taskbar of Windows does in such a language. An upright bar stays on the
/// side where the user has put it.
pub fn mirrored(st: &State) -> bool {
    st.rtl && !st.edge().upright()
}

/// Which of the three rows an island is in. At the end of the one in the middle, the button for the desktop goes to the corner,
/// where Windows has its own, and the others stay in the middle.
fn zone(st: &State, i: Island) -> Option<Zone> {
    let bar = &st.cfg.bar;
    if i == Island::ShowDesktop && bar.right.is_empty() && bar.order.last() == Some(&i) {
        Some(Zone::Right)
    } else {
        bar.zone(i)
    }
}

/// Is an island there only as long as it has something to show?
fn passing(i: Island) -> bool {
    matches!(i, Island::Tray | Island::Phone | Island::Discord | Island::Status)
}
/// It has nothing to show any more, so it is about to be taken off the bar.
pub fn over(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> bool {
    passing(i) && st.edge().turn(bar::size(st, sh, ctx, i)).0 == 0.0
}

/// Who is on the bar, and how long each of them is. The apps take what the others leave. `open`: an island that has turned into
/// a panel of that width. Fills in `ctx.apps`.
fn crew(st: &State, sh: &Shared, ctx: &mut Ctx, open: Option<(Island, f32)>) -> Vec<Item<Island>> {
    let (cfg, edge) = (&st.cfg.bar, st.edge());
    let all = edge.turn(ctx.free()).0;
    let order: Vec<_> = st.islands_on(ctx.monitor).collect();
    let at = |i: Island| order.iter().position(|o| *o == i).unwrap_or(0);
    let is_open = |i: Island| open.is_some_and(|o| o.0 == i);
    let start = open.filter(|o| o.0 == Island::Apps).map_or(0.0, |o| o.1);
    let long = |ctx: Ctx, i: Island| open.filter(|o| o.0 == i).map_or_else(|| edge.turn(bar::size(st, sh, ctx, i)).0, |o| o.1);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { long(*ctx, *i) } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed, phones are switched off, or nobody
    // talks in Discord. An island that has turned into a panel stays, whatever happens to what it stands for.
    items.retain(|i| !passing(i.kind) || i.w > 0.0 || is_open(i.kind));
    // The sign of Start, or what stands for all apps, and the bin.
    let always = if cfg.recycle_bin { 2.0 } else { 1.0 } * bar::SLOT;
    let (n, titles) = (st.tasks_on(ctx.monitor).len(), bar::titles(st, *ctx).1);
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let (least, room) = (10.0 + always, all - cfg.distance * 2.0 - others - titles);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least.max(start) {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from them go first. What only is to be clicked goes after
        // all that is to be read.
        let rank = |i: Island| (!matches!(i, Island::Tray | Island::Desktops | Island::ShowDesktop), at(i).abs_diff(at(Island::Apps)));
        let Some(out) = items.iter().map(|i| i.kind).filter(|i| !i.fixed() && !is_open(*i)).max_by_key(|i| rank(*i)) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = long(*ctx, Island::Apps);
    }
    // In the order in which they stand.
    Bar::ZONES.iter().flat_map(|z| items.iter().filter(|i| zone(st, i.kind) == Some(*z)).copied().collect::<Vec<_>>()).collect()
}

/// Which point of an island stays where it is when it turns into a panel: 0 is where it begins, 1 where it ends. A panel from the
/// side opens away from the apps, and one from an end of the bar towards the middle.
pub fn resting(st: &State, i: Island) -> f32 {
    let at = |k| st.cfg.bar.order.iter().position(|o| *o == k);
    match zone(st, i) {
        Some(Zone::Left) => 0.0,
        Some(Zone::Right) => 1.0,
        _ if zone(st, Island::Apps) != Some(Zone::Middle) => 0.5,
        _ => match at(i).cmp(&at(Island::Apps)) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        },
    }
}
/// The same on the screen, where the bar may begin on the right.
pub fn hinge(st: &State, i: Island) -> f32 {
    let at = resting(st, i);
    if mirrored(st) {
        1.0 - at
    } else {
        at
    }
}

/// Places in units of the interface, on a screen of `w`×`h` such units, in the order one reads, or from top to bottom. Fills
/// in `ctx.apps`. `grown`: an island that has turned into a panel of that size; the others make room for it. Beside an
/// upright bar there is room enough without that.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let (edge, margin) = (st.edge(), st.cfg.bar.distance);
    let (width, grown) = (edge.turn(ctx.free()).0, grown.filter(|_| !edge.upright()));
    // How many apps there are is found out on the way.
    let before = grown.filter(|g| g.0 != Island::Apps).map(|(i, _)| (i, bar::size(st, sh, *ctx, i).0));
    let items = crew(st, sh, ctx, before);
    let part = |z| items.iter().filter(|i| zone(st, i.kind) == Some(z)).copied().collect::<Vec<_>>();
    let [left, middle, right] = Bar::ZONES.map(part);
    let mut placed = rows([&left, &middle, &right], width, GAP, margin);
    if let Some((i, s)) = grown {
        let items = crew(st, sh, ctx, Some((i, s.0)));
        placed = grow(&placed, &items, i, resting(st, i), (margin, width - margin), GAP);
    }
    let place = |p: Placed<Island>| {
        let deep = match grown {
            Some((i, s)) if i == p.kind => s.1.min((ctx.free().1 - margin - MARGIN).max(1.0)),
            _ if p.kind == Island::Status && !edge.upright() => bar::status_height(st, ctx.monitor),
            _ => bar::H,
        };
        // Panels grow away from the edge.
        (p.kind, ctx.place(edge, Seat { at: p.x, len: p.w, off: margin + (bar::ROW_H - bar::H) / 2.0, deep }))
    };
    let mut out: Vec<_> = placed.into_iter().map(place).collect();
    if mirrored(st) {
        // Up to here all counts from where the bar begins, which is the right end.
        out.iter_mut().for_each(|p| p.1 = p.1.mirror(ctx.w));
    }
    out
}
/// Are there apps the bar of a screen has no room for?
pub fn more_apps(st: &State, sh: &Shared, mut ctx: Ctx) -> bool {
    islands(st, sh, &mut ctx, None);
    st.tasks_on(ctx.monitor).len() > ctx.apps
}
/// Islands that are switched on and find no room on a screen. One that has nothing to show does not count.
pub fn no_room(st: &State, sh: &Shared, mut ctx: Ctx) -> Vec<Island> {
    let there = islands(st, sh, &mut ctx, None);
    let empty = |i: Island| i != Island::Apps && st.edge().turn(bar::size(st, sh, ctx, i)).0 == 0.0;
    st.islands_on(ctx.monitor).filter(|i| !empty(*i) && !there.iter().any(|t| t.0 == *i)).collect()
}
/// Where along the bar the island of the date goes when it comes out without the others: into the middle, or to its end.
pub fn alone(st: &State, ctx: Ctx, len: f32) -> f32 {
    let whole = st.edge().turn(ctx.free()).0;
    let (near, far) = (st.cfg.bar.distance, (whole - st.cfg.bar.distance - len).floor());
    match zone(st, Island::Status) {
        Some(Zone::Left) => [near, far][mirrored(st) as usize],
        Some(Zone::Right) => [far, near][mirrored(st) as usize],
        _ => ((whole - len) / 2.0).round(),
    }
}

/// Let an island stay at `x` though another one of its row has grown, as far as the row has room for that.
pub fn hold(st: &State, ctx: Ctx, places: &mut [(Island, Rect)], i: Island, x: f32) {
    let same = |p: &&(Island, Rect)| zone(st, p.0) == zone(st, i);
    let Some(new) = places.iter().find(|p| p.0 == i).map(|p| p.1.x) else { return };
    let (left, right) = places.iter().filter(same).map(|p| p.1).fold((f32::MAX, f32::MIN), |a, r| (a.0.min(r.x), a.1.max(r.right())));
    let margin = st.cfg.bar.distance;
    let others = || places.iter().filter(|p| !same(p)).map(|p| p.1);
    let from = others().filter(|r| r.x < left).map(|r| r.right() + GAP).fold(margin, f32::max);
    let to = others().filter(|r| r.x > left).map(|r| r.x - GAP).fold(ctx.w - margin, f32::min);
    let dx = (x - new).max((from - left).min(0.0)).min((to - right).max(0.0));
    places.iter_mut().filter(|p| zone(st, p.0) == zone(st, i)).for_each(|p| p.1.x += dx);
}

/// The point along the bar at which an island closes up when it goes, as a part of its length. `was`: where all of them were, `now`:
/// where those go who stay.
pub fn vanishing(st: &State, ctx: Ctx, was: &[(Island, Rect)], now: &[(Island, Rect)], i: Island) -> f32 {
    let along = |&(kind, r): &(Island, Rect)| {
        let s = ctx.seat(st.edge(), r);
        Placed { kind, x: s.at, w: s.len }
    };
    let [was, now] = [was, now].map(|v| v.iter().map(along).collect::<Vec<_>>());
    closes(&was, &now, i, GAP)
}

/// How far from the edge a floating panel starts. Keeps the whole row clear, even when a notification makes the island of the date
/// taller.
fn inset(st: &State, monitor: isize) -> f32 {
    let date = if st.edge().upright() { bar::H } else { bar::status_height(st, monitor) };
    st.cfg.bar.distance + bar::ROW_H.max((bar::ROW_H - bar::H) / 2.0 + date) + if st.cfg.bar.magnify { 16.0 } else { 10.0 }
}
/// How tall a panel of an island can be.
pub fn room(st: &State, ctx: Ctx) -> f32 {
    // Beside an upright bar it has all of the height.
    let over_the_bar = st.cfg.bar.floating_panels && !st.edge().upright();
    ctx.free().1 - if over_the_bar { inset(st, ctx.monitor) + MARGIN } else { 24.0 }
}
/// As close to that place as the edges of the screen allow, and what lies along its top.
fn within(ctx: Ctx, r: Rect) -> Rect {
    rect(r.x.between(MARGIN, ctx.w - r.w - MARGIN), r.y.between(ctx.over + MARGIN, ctx.h - r.h - MARGIN), r.w, r.h)
}
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let (edge, inset) = (st.edge(), inset(st, ctx.monitor));
    if hangs(ctx, from) {
        // It hangs down from the status bar, and leaves the bar free.
        let below = if edge.upright() { MARGIN } else { inset };
        let (w, h) = (size.0.min((ctx.w - 2.0 * MARGIN).max(1.0)), size.1.min((ctx.free().1 - below - MARGIN).max(1.0)));
        return within(ctx, rect(from.cx() - w / 2.0, ctx.over + MARGIN, w, h));
    }
    let ((width, height), (len, deep)) = (edge.turn(ctx.free()), edge.turn(size));
    let len = len.min((width - 2.0 * MARGIN).max(1.0));
    let deep = deep.min((height - inset - MARGIN).max(1.0));
    let at = (ctx.seat(edge, from).middle() - len / 2.0).between(MARGIN, width - len - MARGIN);
    ctx.place(edge, Seat { at, len, off: inset, deep })
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let edge = st.edge();
    if hangs(ctx, from) {
        let y = ctx.over + gap.min(MARGIN);
        return Rect { y: y.min((ctx.h - s.1 - MARGIN).max(ctx.over)), ..within(ctx, rect(from.cx() - s.0 / 2.0, y, s.0, s.1)) };
    }
    let (from, (len, deep)) = (ctx.seat(edge, from), edge.turn(s));
    let off = from.far().max(st.cfg.bar.distance + bar::ROW_H - 3.0) + gap;
    within(ctx, ctx.place(edge, Seat { at: from.middle() - len / 2.0, len, off, deep }))
}
/// A menu at a point: beside the pointer, where one reads on, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let (edge, spot) = (st.edge(), rect(x, y, 0.0, 0.0));
    if hangs(ctx, spot) {
        return above(st, ctx, spot, s, 4.0);
    }
    let point = ctx.seat(edge, spot);
    if point.off < strip(st) {
        return above(st, ctx, ctx.place(edge, Seat { off: strip(st), ..point }), s, 4.0);
    }
    within(ctx, rect(if st.rtl { x - s.0 } else { x }, if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y }, s.0, s.1))
}

/// Where a message goes that has just come, if not onto the bar. `shown`: the bar is in sight there. `taken`: something else is
/// in the place of the date.
pub fn perch(st: &State, shown: bool, taken: bool) -> Option<Perch> {
    match if shown { st.cfg.alerts.place } else { st.cfg.alerts.place_hidden } {
        Perch::Bar if !taken => None,
        Perch::Bar if st.edge() == Edge::Top => Some(Perch::Bottom),
        Perch::Bar => Some(Perch::Top),
        at => Some(at),
    }
}
/// A message away from the bar. `bar`: that is in sight, and has its edge for itself.
pub fn message(st: &State, ctx: Ctx, at: Perch, s: (f32, f32), bar: bool) -> Rect {
    const AIR: f32 = 14.0;
    let clear = |edge: Edge| AIR + if bar && st.edge() == edge { st.cfg.bar.distance + bar::ROW_H } else { 0.0 };
    let [left, top, right, bottom] = [Edge::Left, Edge::Top, Edge::Right, Edge::Bottom].map(clear);
    let w = s.0.min((ctx.w - left - right).max(1.0));
    let y = if at.top() { ctx.over + top } else { ctx.h - bottom - s.1 };
    rect((left + (ctx.w - w - left - right) * at.along()).round(), y, w, s.1)
}
/// Where it comes from: the edge it is next to, or the corner.
pub fn whence(at: Perch, r: Rect) -> Rect {
    let (w, h) = ((r.w * 0.5).round(), 30.0_f32.min(r.h));
    rect(r.x + (r.w - w) * at.along(), if at.top() { r.y - h } else { r.bottom() }, w, h)
}
/// What an upright bar tells next to it, as it has no room for words. `date`: the island of the date, or its place on the bar.
/// `taken`: something is open there. Then it goes above or below that, or nowhere if there is no room.
pub fn beside(st: &State, ctx: Ctx, date: Rect, s: (f32, f32), taken: Option<Rect>) -> Option<Rect> {
    let r = above(st, ctx, date, s, GAP);
    let Some(t) = taken.filter(|t| t.x < r.right() && r.x < t.right() && t.y < r.bottom() && r.y < t.bottom()) else { return Some(r) };
    let free = |r: &Rect| r.y >= ctx.over + MARGIN && r.bottom() <= ctx.h - MARGIN;
    let far = |r: &Rect| (r.cy() - date.cy()).abs();
    [t.y - GAP - r.h, t.bottom() + GAP].map(|y| Rect { y, ..r }).into_iter().filter(free).min_by(|a, b| far(a).total_cmp(&far(b)))
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}
/// The window of the settings, which somebody may have moved: so far from the middle, as long as all of it can be reached.
pub fn window(st: &State, ctx: Ctx, s: (f32, f32), by: (f32, f32)) -> Rect {
    let (m, edge) = (middle(ctx, s), st.edge());
    // A bar that is always there lies in front of it, so it stays clear of that. Below one along the top its head would be out of
    // reach at any time.
    let there = |e: Edge| edge == e && (e == Edge::Top || st.hide_on(ctx.monitor) == Hide::Never);
    let [left, top, right, foot] = [Edge::Left, Edge::Top, Edge::Right, Edge::Bottom].map(|e| if there(e) { st.cfg.bar.distance + bar::ROW_H } else { MARGIN });
    let y = (m.y + by.1).min((ctx.h - s.1 - foot).max(m.y)).max((ctx.over + top).min(m.y));
    let right = ctx.w - s.0 - right;
    rect((m.x + by.0).min(right.max(m.x)).max(left.min(m.x)).round(), y.round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    use smooth_core::config::DiskShows;
    use smooth_platform::power::Battery;
    use smooth_platform::stats::{Disk, Stats};
    use std::time::{Duration, Instant};
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        (Ctx { w, h, ..Default::default() }, State::new(Default::default(), Default::default()))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    fn soon() -> Option<Instant> {
        Some(Instant::now() + Duration::from_secs(60))
    }
    /// All of it, and not at the very edge.
    fn on_screen(ctx: Ctx, r: Rect) -> bool {
        r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= ctx.over + MARGIN && r.bottom() <= ctx.h - MARGIN
    }
    fn apart(a: Rect, b: Rect) -> bool {
        a.x >= b.right() || b.x >= a.right() || a.y >= b.bottom() || b.y >= a.bottom()
    }
    fn of(all: &[(Island, Rect)], i: Island) -> Rect {
        all.iter().find(|p| p.0 == i).unwrap_or_else(|| panic!("{i:?} is not in {all:?}")).1
    }
    fn names(v: &[(Island, Rect)]) -> Vec<Island> {
        v.iter().map(|p| p.0).collect()
    }
    /// Start and the apps on the left, what tells something on the right, the date in between.
    fn spread(st: &mut State) {
        st.cfg.bar.order = vec![Island::Status];
        st.cfg.bar.left = vec![Island::Apps];
        st.cfg.bar.right = vec![Island::Disk, Island::Memory, Island::Cpu, Island::Wallpaper, Island::ShowDesktop];
        st.tasks = (0..12).map(|i| smooth_core::tasks::Task { id: i.to_string(), pinned: true, ..Default::default() }).collect();
    }
    /// While the bar comes or goes, just those stay behind that are taken off it.
    #[test]
    fn what_is_over_is_not_on_the_bar() {
        let sh = shared();
        let (mut ctx, mut st) = screen(6000.0, 1080.0);
        st.cfg.bar.order = Island::ALL.to_vec();
        st.cfg.status.date_in_bar = false;
        for (edge, status_bar) in Edge::ALL.iter().flat_map(|e| [(*e, false), (*e, true)]) {
            (st.cfg.bar.edge, st.cfg.bar.status_bar, ctx.top) = (edge, status_bar, status_bar);
            for loud in [None, soon()] {
                st.volume_until = loud;
                let there = names(&islands(&st, &sh, &mut ctx, None));
                // An upright bar says how loud it is next to it.
                let told = loud.is_some() && !edge.upright();
                assert_eq!(there.contains(&Island::Status), !status_bar || told, "{edge:?}");
                for i in Island::ALL {
                    assert_eq!(over(&st, &sh, ctx, *i), !there.contains(i), "{i:?} at {edge:?}");
                }
            }
        }
    }
    #[test]
    fn the_settings_stay_within_reach() {
        let mut st = State::new(Default::default(), Default::default());
        let sizes = [(1920.0, 1080.0), (2560.0, 1440.0), (2560.0, 720.0), (800.0, 600.0), (640.0, 360.0)];
        for ((w, h), edge) in sizes.into_iter().flat_map(|s| Edge::ALL.iter().map(move |e| (s, *e))) {
            st.cfg.bar.edge = edge;
            for over in [0.0, 28.0, 40.0] {
                let ctx = Ctx { w, h, over, ..Default::default() };
                let s = (838.0_f32.min(w - 40.0), 650.0_f32.min(h - 60.0));
                assert_eq!(window(&st, ctx, s, (0.0, 0.0)), middle(ctx, s), "nobody has moved it");
                for by in [(0.0, -9000.0), (9000.0, 9000.0), (-9000.0, 40.0), (33.0, 20.0), (f32::MAX, f32::MIN)] {
                    let r = window(&st, ctx, s, by);
                    assert_eq!((r.w, r.h), s);
                    assert!(r.x >= MARGIN - 0.5 && r.right() <= w - MARGIN + 0.5 && r.y >= 0.0 && r.bottom() <= h, "{by:?} on {w} x {h}: {r:?}");
                    // Its head is not below the status bar, wherever there is room for that.
                    assert!(r.y >= over.min(middle(ctx, s).y), "{r:?}");
                }
            }
        }
        let ctx = Ctx { w: 2560.0, h: 1440.0, ..Default::default() };
        st.cfg.bar.edge = Edge::Bottom;
        let (a, b) = (window(&st, ctx, (838.0, 650.0), (0.0, 0.0)), window(&st, ctx, (838.0, 650.0), (120.0, -64.0)));
        assert_eq!((b.x - a.x, b.y - a.y), (120.0, -64.0), "it goes where it is taken");
        // A bar that is always there lies in front of it, so it stops above that. Under one that hides it may go.
        let mut low = |edge, hide| {
            (st.cfg.bar.edge, st.cfg.bar.hide) = (edge, hide);
            let r = window(&st, ctx, (838.0, 650.0), (-9000.0, 9000.0));
            (r.x, r.bottom())
        };
        assert_eq!([Hide::Never, Hide::Always].map(|h| low(Edge::Bottom, h).1), [1440.0 - bar::ROW_H - MARGIN, 1440.0 - MARGIN]);
        assert_eq!([Hide::Never, Hide::Always].map(|h| low(Edge::Left, h).0), [bar::ROW_H + MARGIN, MARGIN]);
    }
    #[test]
    fn from_right_to_left_the_bar_begins_on_the_right() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.arrange(smooth_core::config::Layout::Windows);
        let open = Some((Island::Status, (456.0, 700.0)));
        for edge in Edge::ALL.iter().copied() {
            st.cfg.bar.edge = edge;
            for grown in [None, open] {
                st.rtl = false;
                let there = islands(&st, &sh, &mut ctx, grown);
                let alone_there = alone(&st, ctx, 100.0);
                st.rtl = true;
                let here = islands(&st, &sh, &mut ctx, grown);
                assert_eq!(here.len(), there.len());
                for ((i, a), (k, b)) in here.iter().zip(&there) {
                    // An upright bar stays where it is.
                    let b = if edge.upright() { *b } else { b.mirror(ctx.w) };
                    assert!(i == k && (a.x - b.x).abs() < 0.01 && (a.y, a.w, a.h) == (b.y, b.w, b.h), "{edge:?} {i:?}: {a:?} {b:?}");
                }
                let end = if edge.upright() { alone_there } else { ctx.w - alone_there - 100.0 };
                assert!((alone(&st, ctx, 100.0) - end).abs() <= 1.0, "{edge:?}");
            }
        }
        // A panel that is open stays although its row changes.
        st.cfg.bar.edge = Edge::Bottom;
        let mut places = islands(&st, &sh, &mut ctx, open);
        let x = of(&places, Island::Status).x + 30.0;
        hold(&st, ctx, &mut places, Island::Status, x);
        assert!((of(&places, Island::Status).x - x).abs() <= 30.0);
        assert!(places.iter().all(|a| places.iter().all(|b| a.0 == b.0 || apart(a.1, b.1))));
        // A menu opens to the left of the pointer, and still fits.
        assert_eq!(super::at(&st, ctx, 900.0, 400.0, (200.0, 300.0)), rect(700.0, 400.0, 200.0, 300.0));
        assert!(on_screen(ctx, super::at(&st, ctx, 60.0, 400.0, (200.0, 300.0))));
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        // A program can give the same number to all of its icons, one window each: one pin shows them all.
        let one = bar::size(&st, &sh, ctx, Island::Tray).0;
        st.tray.push(st.tray[0].clone());
        assert!(bar::size(&st, &sh, ctx, Island::Tray).0 > one);
        st.tray.pop();
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
        // The arrow has the rest: what has no room and what is not pinned, but nothing that is hidden.
        st.cfg.bar.tray_arrow = true;
        st.cfg.bar.toggle_tray_pin("app:chat:2");
        let others = bar::other_tray(&st, ctx);
        assert!(!others.contains(&0) && others.contains(&1) && others.contains(&29));
        st.cfg.bar.tray_pins.clear();
        assert_eq!(bar::other_tray(&st, ctx).len(), 30);
        assert!(bar::size(&st, &sh, ctx, Island::Tray).0 > 0.0);
        for i in 1..=30 {
            st.cfg.bar.toggle_tray_hidden(&format!("app:chat:{i}"));
        }
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Cpu, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!([Island::Apps, Island::Status].iter().all(|k| v.iter().any(|i| i.0 == *k)));
                if let Some((i, s)) = grown {
                    let r = of(&v, i);
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn a_panel_hides_nobody_as_long_as_there_is_room() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = vec![Island::Disk, Island::Apps, Island::Mail, Island::Memory, Island::Cpu, Island::Status];
        for desktop in [false, true] {
            if desktop {
                st.cfg.bar.order.push(Island::ShowDesktop);
            }
            for w in [2560.0, 2226.0] {
                let mut ctx = screen(w, 1250.0).0;
                let before = islands(&st, &sh, &mut ctx, None);
                assert_eq!(names(&before), st.cfg.bar.order);
                for (i, was) in before.iter().filter(|p| !matches!(p.0, Island::Apps | Island::ShowDesktop)) {
                    for size in [(384.0, 500.0), (920.0, 550.0)] {
                        let v = islands(&st, &sh, &mut ctx, Some((*i, size)));
                        assert_eq!(names(&v), names(&before), "{i:?} on {w}");
                        let r = of(&v, *i);
                        assert_eq!((r.w, r.h), size);
                        assert!(r.x <= was.x && r.right() >= was.right(), "{i:?} opens where it was pressed: {was:?} {r:?}");
                        assert!(v[0].1.x >= MARGIN && v.windows(2).all(|p| p[0].1.right() + GAP <= p[1].1.x + 0.5) && v[v.len() - 1].1.right() <= w - MARGIN, "{v:?}");
                    }
                }
            }
        }
    }
    #[test]
    fn an_open_panel_keeps_its_island() {
        let sh = shared();
        // Nobody talks in Discord any more, and on a small screen there is no room for all of them.
        for (island, w) in [(Island::Discord, 1920.0), (Island::Phone, 1920.0), (Island::Phone, 700.0), (Island::Mail, 700.0)] {
            let (mut ctx, mut st) = screen(w, 900.0);
            for i in [Island::Mail, Island::Phone, Island::Discord] {
                st.cfg.bar.put(i, Some(Zone::Middle));
            }
            let size = (384.0, 500.0);
            let v = islands(&st, &sh, &mut ctx, Some((island, size)));
            let r = of(&v, island);
            assert_eq!((r.w, r.h), size);
            assert!(r.x >= MARGIN && r.right() <= w - MARGIN, "{island:?} {r:?}");
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_every_edge() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for (edge, distance, over) in Edge::ALL.iter().flat_map(|e| [(*e, 0.0, 0.0), (*e, 8.0, 28.0), (*e, 24.0, 0.0)]) {
                (st.cfg.bar.edge, st.cfg.bar.distance, ctx.over) = (edge, distance, over);
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(on_screen(ctx, r), "{r:?} on {w}x{h}");
                        let seat = |r: Rect| ctx.seat(edge, r);
                        assert!(row.iter().all(|(_, island)| seat(r).off >= seat(*island).far() + 9.99), "{edge:?}: {r:?} {row:?}");
                        // Next to its island, as far as the ends of the screen allow.
                        let (panel, island) = (seat(r), seat(*from));
                        let end = edge.turn(ctx.free()).0 - MARGIN;
                        assert!((panel.middle() - island.middle()).abs() < 0.01 || panel.at == MARGIN || (panel.end() - end).abs() < 0.01, "{edge:?}: {r:?} {from:?}");
                    }
                }
            }
        }
    }
    #[test]
    fn messages_show_where_they_were_sent() {
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        assert_eq!([(true, false), (false, false), (true, true)].map(|(shown, taken)| perch(&st, shown, taken)), [None, None, Some(Perch::Top)]);
        (st.cfg.alerts.place, st.cfg.alerts.place_hidden) = (Perch::BottomRight, Perch::TopLeft);
        assert_eq!([true, false].map(|shown| perch(&st, shown, false)), [Some(Perch::BottomRight), Some(Perch::TopLeft)]);
        let size = (400.0, 62.0);
        for (edge, line) in Edge::ALL.iter().flat_map(|e| [(*e, false), (*e, true)]) {
            st.cfg.bar.edge = edge;
            (ctx.top, ctx.over) = (line, if line { 28.0 } else { 0.0 });
            let mut c = ctx;
            let row = islands(&st, &shared(), &mut c, None);
            for at in Perch::ALL.into_iter().skip(1) {
                let r = message(&st, ctx, at, size, true);
                assert!(on_screen(ctx, r), "{at:?} {r:?}");
                assert!(row.iter().all(|(_, i)| apart(r, *i)), "{at:?} lies on the bar");
                assert_eq!(r.cy() < ctx.h / 2.0, at.top(), "{at:?}");
                if !edge.upright() {
                    assert_eq!(r.cx().total_cmp(&(ctx.w / 2.0)), at.along().total_cmp(&0.5), "{at:?}");
                }
                // It comes from outside, not from across the screen.
                let from = whence(at, r);
                assert!(from.x >= r.x && from.right() <= r.right() && if at.top() { from.bottom() == r.y } else { from.y == r.bottom() });
            }
            let hidden = message(&st, ctx, Perch::Bottom, size, false);
            assert!(hidden.bottom() > ctx.h - 20.0, "nothing is in its way there");
        }
        // Wider than the screen.
        assert!(message(&st, screen(320.0, 400.0).0, Perch::TopRight, size, true).w <= 320.0);
    }
    #[test]
    fn a_status_bar_has_the_date_and_its_panels() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let on = |v: &[(Island, Rect)], i| v.iter().any(|p| p.0 == i);
        assert!(on(&islands(&st, &sh, &mut ctx, None), Island::Status));
        for edge in Edge::ALL.iter().copied() {
            st.cfg.bar.edge = edge;
            (ctx.top, ctx.over) = (true, 28.0);
            (st.cfg.bar.status_bar, st.cfg.status.date_in_bar) = (true, true);
            assert!(on(&islands(&st, &sh, &mut ctx, None), Island::Status), "nobody asked for less in the bar");
            st.cfg.status.date_in_bar = false;
            let calm = islands(&st, &sh, &mut ctx, None);
            assert!(!on(&calm, Island::Status), "nothing goes on, and the time is up there");
            assert!(calm.iter().all(|(_, r)| r.y > ctx.over && r.bottom() < ctx.h));
            st.volume_until = soon();
            // An upright bar tells it next to it.
            assert_eq!(on(&islands(&st, &sh, &mut ctx, None), Island::Status), !edge.upright());
            st.volume_until = None;
            // What is asked for up there hangs down from it, a menu and a tip too.
            let button = rect(1800.0, 2.0, 60.0, 24.0);
            for r in [popover(&st, ctx, button, (384.0, 2000.0)), above(&st, ctx, button, (200.0, 30.0), 9.0), at(&st, ctx, 1800.0, 12.0, (240.0, 300.0))] {
                assert!(r.y >= ctx.over && r.y <= ctx.over + 12.0 && r.bottom() <= ctx.h - MARGIN && r.right() <= ctx.w - MARGIN, "{r:?}");
            }
            // The highest panel of the bar leaves it free.
            let v = islands(&st, &sh, &mut ctx, Some((Island::Cpu, (400.0, 3000.0))));
            assert!(v.iter().all(|(_, r)| r.y >= ctx.over && r.bottom() <= ctx.h));
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::ROW_H - 10.0);
        }
    }
    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        for right in [false, true] {
            let (mut ctx, mut st) = screen(1536.4, 864.0);
            let before = islands(&st, &sh, &mut ctx, None);
            // At the end of the row, or at the right end of the bar.
            st.cfg.bar.put(Island::ShowDesktop, Some(if right { Zone::Right } else { Zone::Middle }));
            let mut after = islands(&st, &sh, &mut ctx, None);
            let (i, r) = after.pop().unwrap();
            assert_eq!((i, r.w, r.h), (Island::ShowDesktop, bar::H, bar::H));
            assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
            assert_eq!(after, before, "the others do not make room for it");
            // It gives way to a panel that needs its place.
            for (w, stays) in [(300.0, true), (1500.0, false)] {
                let v = islands(&st, &sh, &mut ctx, Some((Island::Status, (w, 500.0))));
                assert_eq!(v.iter().any(|(i, _)| *i == Island::ShowDesktop), stays);
            }
            // Without room to stand apart it follows the others.
            let w = before.last().unwrap().1.right() - before[0].1.x + 2.0 * MARGIN + GAP + bar::H;
            let v = islands(&st, &sh, &mut screen(w, 864.0).0, None);
            assert!((v[v.len() - 2].1.right() + GAP - v[v.len() - 1].1.x).abs() <= 1.0);
            if !right {
                // Anywhere else it is one of the row.
                st.cfg.bar.order.rotate_right(1);
                let v = islands(&st, &sh, &mut ctx, None);
                assert_eq!((v[0].0, v[0].1.right() + GAP), (Island::ShowDesktop, v[1].1.x));
            }
        }
    }
    #[test]
    fn an_app_stays_under_the_pointer_while_it_gets_louder() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let before = islands(&st, &sh, &mut ctx, None);
        st.volume_until = soon();
        st.volume_of = Some(smooth_platform::audio::Heard { id: "player".into(), volume: Some(0.5) });
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (apps, desk) = (of(&before, Island::Apps), of(&before, Island::ShowDesktop));
        assert!(of(&after, Island::Apps).x < apps.x - 10.0, "the date needs more room than before");
        hold(&st, ctx, &mut after, Island::Apps, apps.x);
        assert_eq!((of(&after, Island::Apps), of(&after, Island::ShowDesktop)), (apps, desk));
        // Nothing leaves the screen for it, and nothing lies on something else.
        for w in [1536.4, 1000.0, 700.0] {
            ctx.w = w;
            for x in [0.0, 300.0, w] {
                let mut v = islands(&st, &sh, &mut ctx, None);
                hold(&st, ctx, &mut v, Island::Apps, x);
                assert!(v[0].1.x >= MARGIN - 0.5 && v.windows(2).all(|p| p[0].1.right() + GAP <= p[1].1.x + 1.0) && v[v.len() - 1].1.right() <= w - MARGIN + 1.0, "{x} on {w}: {v:?}");
            }
        }
    }
    #[test]
    fn islands_keep_to_their_ends_on_every_screen() {
        let sh = shared();
        for (w, h) in [(2560.0, 1440.0), (1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (960.0, 540.0), (720.0, 1280.0)] {
            for edge in Edge::ALL.iter().copied() {
                let (mut ctx, mut st) = screen(w, h);
                spread(&mut st);
                st.cfg.bar.edge = edge;
                for grown in [None, Some((Island::Cpu, (384.0, 500.0))), Some((Island::Status, (456.0, 500.0))), Some((Island::Apps, (600.0, 500.0)))] {
                    let v = islands(&st, &sh, &mut ctx, grown);
                    let (seat, whole) = (|n: usize| edge.seat((w, h), v[n].1), edge.turn((w, h)).0);
                    let all: Vec<_> = (0..v.len()).map(seat).collect();
                    assert!(all.windows(2).all(|p| p[0].end() + GAP <= p[1].at + 0.01), "{edge:?}: {v:?} on {w}");
                    assert!(all.iter().all(|s| s.at >= MARGIN && s.end() <= whole - MARGIN) && v.iter().all(|(_, r)| r.y >= 0.0 && r.bottom() <= h), "{edge:?}: {v:?} on {w}");
                    if grown.is_none() || edge.upright() {
                        assert_eq!((v[0].0, all[0].at), (Island::Apps, MARGIN));
                        assert_eq!(all.last().unwrap().end(), whole - MARGIN);
                        for must in [Island::Status, Island::Apps] {
                            assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
                        }
                    }
                }
                // Here is room enough, so the date is in the middle and a small panel at one end moves nobody.
                if edge.turn((w, h)).0 >= 1920.0 {
                    let rest = islands(&st, &sh, &mut ctx, None);
                    let middle = edge.turn(rest[1].1.center_point()).0;
                    assert!((middle - edge.turn((w, h)).0 / 2.0).abs() <= 1.0, "{edge:?}: {rest:?}");
                    let open = islands(&st, &sh, &mut ctx, Some((Island::Wallpaper, (300.0, 500.0))));
                    assert_eq!(open[..2], rest[..2]);
                }
            }
        }
    }
    #[test]
    fn what_is_clicked_stays_longer_than_what_is_read() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1000.0, 900.0);
        spread(&mut st);
        let v = islands(&st, &sh, &mut ctx, None);
        let on = |i| v.iter().any(|x| x.0 == i);
        assert!(on(Island::ShowDesktop) && !on(Island::Wallpaper), "{v:?}");
    }
    #[test]
    fn an_open_panel_stays_where_it_is_when_its_row_grows() {
        let sh = shared();
        for right in [false, true] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            let open = if right { Island::Wallpaper } else { Island::Status };
            if right {
                spread(&mut st);
            }
            let panel = Some((open, (384.0, 500.0)));
            let x = of(&islands(&st, &sh, &mut ctx, panel), open).x;
            st.cfg.bar.put(Island::Network, Some(if right { Zone::Right } else { Zone::Middle }));
            let mut now = islands(&st, &sh, &mut ctx, panel);
            hold(&st, ctx, &mut now, open, x);
            assert_eq!(of(&now, open).x, x);
            assert!(now.windows(2).all(|p| p[0].1.right() + GAP <= p[1].1.x + 0.01), "{now:?}");
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        for (edge, w) in Edge::ALL.iter().flat_map(|e| [1920.0, 1366.0, 1080.0, 800.0].map(|w| (*e, w))) {
            st.cfg.bar.edge = edge;
            let size = edge.turn((w, 900.0));
            let mut ctx = screen(size.0, size.1).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (edge.seat(size, v[0].1), edge.seat(size, v[v.len() - 1].1));
            assert!(first.at >= MARGIN && (first.at - (w - last.end())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn titles_stand_next_to_the_icons_while_there_is_room() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        (st.cfg.bar.several, st.cfg.bar.titles) = (smooth_core::config::Several::Apart, true);
        let mut wide = |n: isize, on| {
            st.tasks = vec![smooth_core::tasks::Task { id: "a".into(), windows: (1..=n).collect(), pinned: true }];
            st.cfg.bar.titles = on;
            let all = islands(&st, &sh, &mut ctx, None);
            (of(&all, Island::Apps).w, ctx.apps)
        };
        assert_eq!((wide(3, true).0 - wide(3, false).0, wide(3, true).1), (390.0, 3));
        assert!(wide(9, true).0 > wide(9, false).0 + 300.0, "narrower ones");
        assert_eq!(wide(20, true), wide(20, false), "too many to read any");
    }
    #[test]
    fn knows_when_there_are_more_apps() {
        let sh = shared();
        let (ctx, mut st) = screen(1366.0, 768.0);
        let task = |n: usize| smooth_core::tasks::Task { id: n.to_string(), windows: vec![n as isize], pinned: false };
        st.tasks = (1..40).map(task).collect();
        assert!(more_apps(&st, &sh, ctx));
        // Their windows were closed while the panel with the rest was open.
        st.tasks.truncate(4);
        assert!(!more_apps(&st, &sh, ctx));
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (mut ctx, mut st) = screen(1366.0, 768.0);
        for (edge, over) in Edge::ALL.iter().flat_map(|e| [(*e, 0.0), (*e, 28.0)]) {
            (st.cfg.bar.edge, ctx.over) = (edge, over);
            for part in [0.0, 0.5, 1.0] {
                let along = edge.turn(ctx.free()).0 * part;
                let button = ctx.place(edge, Seat { at: along, len: 40.0, off: 8.0, deep: 40.0 });
                let r = above(&st, ctx, button, (400.0, 600.0), 10.0);
                assert!(on_screen(ctx, r) && ctx.seat(edge, r).off >= 58.0, "{edge:?}: {r:?} at {button:?}");
                let point = ctx.place(edge, Seat { at: along, off: 1.0, ..Default::default() });
                let r = at(&st, ctx, point.x, point.y, (200.0, 300.0));
                assert!(on_screen(ctx, r) && ctx.seat(edge, r).off >= strip(&st), "{edge:?}: {r:?} at {point:?}");
                // Away from the bar it is where the pointer is.
                assert!(on_screen(ctx, at(&st, ctx, 1366.0 * part, 384.0, (200.0, 300.0))));
            }
        }
    }
    #[test]
    fn what_an_upright_bar_tells_moves_nobody() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for edge in [Edge::Left, Edge::Right] {
                for place in [Zone::Left, Zone::Middle, Zone::Right] {
                    let (mut ctx, mut st) = screen(w, h);
                    spread(&mut st);
                    st.cfg.bar.put(Island::Status, Some(place));
                    st.cfg.bar.edge = edge;
                    let rest = islands(&st, &sh, &mut ctx, None);
                    st.volume_until = soon();
                    assert_eq!(islands(&st, &sh, &mut ctx, None), rest, "{edge:?} {place:?}");
                    // It has a piece of glass of its own, next to the date, or where that would be.
                    let size = (240.0, 46.0);
                    let told = beside(&st, ctx, of(&rest, Island::Status), size, None).unwrap();
                    assert!(on_screen(ctx, told) && rest.iter().all(|o| apart(o.1, told)), "{edge:?} {place:?} {told:?}");
                    // Nor does it lie on what somebody has opened there.
                    let beyond = beside(&st, ctx, of(&rest, Island::Status), size, Some(told));
                    assert!(beyond.is_some_and(|r| on_screen(ctx, r) && apart(r, told)), "{edge:?} {place:?} {beyond:?}");
                }
            }
        }
    }
    #[test]
    fn a_full_load_moves_nothing() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.order = vec![Island::Memory, Island::Cpu, Island::Disk, Island::Status, Island::Apps];
        st.cfg.bar.disk = DiskShows::Activity;
        let mut row = |percent: u8| {
            let v = percent as f32 / 100.0;
            st.stats = Stats { cpu: v, mem_used: percent as u64, mem_total: 100, disks: vec![Disk { busy: v, ..Default::default() }], ..Default::default() };
            st.battery = Some(Battery { percent, charging: false, plugged: true, saver: false, minutes: None });
            islands(&st, &sh, &mut ctx, None)
        };
        let before = row(99);
        assert_eq!(before.len(), 5);
        assert_eq!(row(100), before);
    }
    #[test]
    fn what_finds_no_room_is_told() {
        let sh = shared();
        let (ctx, mut st) = screen(2560.0, 1440.0);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(no_room(&st, &sh, ctx), [], "an empty group of tray icons does not count");
        st.cfg.bar.order = Island::ALL.to_vec();
        let lost = no_room(&st, &sh, screen(800.0, 600.0).0);
        assert!(lost.contains(&Island::Github) && lost.iter().all(|i| !i.fixed() && *i != Island::Tray), "{lost:?}");
    }
    #[test]
    fn the_bar_keeps_its_distance() {
        let sh = shared();
        for (distance, over) in [(0.0, 0.0), (8.0, 0.0), (24.0, 0.0), (8.0, 28.0)] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            st.cfg.bar.arrange(smooth_core::config::Layout::Windows);
            (st.cfg.bar.distance, ctx.over) = (distance, over);
            for edge in Edge::ALL.iter().copied() {
                st.cfg.bar.edge = edge;
                let v = islands(&st, &sh, &mut ctx, None);
                let date = ctx.seat(edge, of(&v, Island::Status));
                let last = edge.turn(ctx.free()).0 - ctx.seat(edge, v[v.len() - 1].1).end();
                // Its islands are a little less deep than the row.
                let air = (bar::ROW_H - bar::H) / 2.0;
                assert_eq!((date.off, ctx.seat(edge, v[0].1).at, last), (distance + air, distance, distance), "{edge:?}");
                assert_eq!(strip(&st) - date.far(), 4.0 + air, "the windows end just above it");
            }
        }
    }
}
