//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Hide, Island, Perch};
use smooth_core::layout::{fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Between, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// Whether that is something on the status bar. What belongs to it hangs down from there.
fn hangs(ctx: Ctx, from: Rect) -> bool {
    from.cy() < ctx.over
}
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::ROW_H + MARGIN * 2.0 - 4.0;

/// Who is on the bar, and how wide each of them is. The apps take what the others leave. `open`: an island that has turned into
/// a panel of that width. Fills in `ctx.apps`.
fn crew(st: &State, sh: &Shared, ctx: &mut Ctx, open: Option<(Island, f32)>) -> Vec<Item<Island>> {
    let order = &st.cfg.bar.order;
    let mid = order.iter().position(|i| *i == Island::Apps).unwrap_or(0);
    let is_open = |i: Island| open.is_some_and(|o| o.0 == i);
    let start = open.filter(|o| o.0 == Island::Apps).map_or(0.0, |o| o.1);
    let wide = |ctx: Ctx, i: Island| open.filter(|o| o.0 == i).map_or_else(|| bar::size(st, sh, ctx, i).0, |o| o.1);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { wide(*ctx, *i) } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed, phones are switched off, or nobody
    // talks in Discord. An island that has turned into a panel stays, whatever happens to what it stands for.
    items.retain(|i| !matches!(i.kind, Island::Tray | Island::Phone | Island::Discord | Island::Status) || i.w > 0.0 || is_open(i.kind));
    let n = st.tasks_on(ctx.monitor).len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let (least, room) = (10.0 + bar::SLOT, ctx.w - MARGIN * 2.0 - others);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least.max(start) {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from them go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed() && !is_open(i.kind)).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = wide(*ctx, Island::Apps);
    }
    items
}

/// Which point of an island stays where it is when it turns into a panel: 0 is its left edge, 1 the right one. A panel from the side
/// opens away from the apps.
pub fn resting(st: &State, i: Island) -> f32 {
    let at = |k| st.cfg.bar.order.iter().position(|o| *o == k);
    match at(i).cmp(&at(Island::Apps)) {
        Ordering::Less => 1.0,
        Ordering::Equal => 0.5,
        Ordering::Greater => 0.0,
    }
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    // At the end of the row, the button for the desktop goes to the corner, where Windows has its own. The rest stays in the middle.
    let apart = |items: &mut Vec<Item<Island>>, w: f32| items.pop_if(|i| i.kind == Island::ShowDesktop).map(|i| Placed { kind: i.kind, x: (w - MARGIN - i.w).floor(), w: i.w });
    // How many apps there are is found out on the way.
    let before = grown.filter(|g| g.0 != Island::Apps).map(|(i, _)| (i, bar::size(st, sh, *ctx, i).0));
    let mut items = crew(st, sh, ctx, before);
    let mut corner = apart(&mut items, ctx.w);
    let mut placed = row(&items, ctx.w, GAP);
    if let Some(c) = corner.take_if(|c| placed.last().is_some_and(|p| p.x + p.w + GAP > c.x)) {
        items.push(Item { kind: c.kind, w: c.w });
        placed = row(&items, ctx.w, GAP);
    }
    if let Some((i, s)) = grown {
        let mut items = crew(st, sh, ctx, Some((i, s.0)));
        corner = apart(&mut items, ctx.w);
        let long = |v: &[Item<Island>]| v.iter().map(|i| i.w + GAP).sum::<f32>();
        // Like everything next to a panel, it only leaves when there is no room for both.
        corner = corner.filter(|c| MARGIN + long(&items) <= c.x);
        placed = grow(&placed, &items, i, resting(st, i), (MARGIN, corner.map_or(ctx.w - MARGIN, |c| c.x - GAP)), GAP);
    }
    placed.extend(corner);
    let bottom = st.edge() == Edge::Bottom;
    let line = if bottom { ctx.h - MARGIN - bar::ROW_H / 2.0 } else { ctx.over + MARGIN + bar::ROW_H / 2.0 };
    let place = |p: Placed<Island>| {
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1.min((ctx.h - ctx.over - 2.0 * MARGIN).max(1.0)),
            _ if p.kind == Island::Status => bar::status_height(st),
            _ => bar::H,
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + bar::H / 2.0 - h } else { line - bar::H / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// Let an island stay at `x` though another one has grown, if the rest has room for that on a screen `w` wide.
pub fn hold(places: &mut [(Island, Rect)], i: Island, x: f32, w: f32) {
    let Some(new) = places.iter().find(|p| p.0 == i).map(|p| p.1.x) else { return };
    let corner = |p: &(Island, Rect)| p.0 == Island::ShowDesktop && p.1.right() > w - MARGIN - 1.0;
    let end = places.iter().find(|p| corner(p)).map_or(w - MARGIN, |p| p.1.x - GAP);
    let row = || places.iter().filter(|p| !corner(p));
    let (left, right) = (row().map(|p| p.1.x).fold(w, f32::min), row().map(|p| p.1.right()).fold(0.0, f32::max));
    let dx = (x - new).max((MARGIN - left).min(0.0)).min((end - right).max(0.0));
    places.iter_mut().filter(|p| !corner(p)).for_each(|p| p.1.x += dx);
}

/// Keep the whole row clear, even when a notification makes the island of the date taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let inset = MARGIN + bar::ROW_H.max((bar::ROW_H - bar::H) / 2.0 + bar::status_height(st)) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let over = ctx.over;
    let h = size.1.min((ctx.h - over - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).between(MARGIN, ctx.w - w - MARGIN);
    let y = match st.edge() {
        _ if hangs(ctx, from) => over + MARGIN,
        Edge::Bottom => ctx.h - inset - h,
        Edge::Top => over + inset,
    };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).between(MARGIN, ctx.w - s.0 - MARGIN);
    let (over, bottom) = (ctx.over, ctx.h - MARGIN - bar::ROW_H);
    let y = match st.edge() {
        _ if hangs(ctx, from) => over + gap.min(MARGIN),
        Edge::Bottom => from.y.min(bottom + 3.0) - gap - s.1,
        Edge::Top => from.bottom().max(over + MARGIN + bar::ROW_H - 3.0) + gap,
    };
    rect(x, y.between(over + MARGIN.min(4.0), ctx.h - s.1 - MARGIN), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let (bottom, strip) = (st.edge() == Edge::Bottom, ctx.over + STRIP);
    if hangs(ctx, rect(x, y, 0.0, 0.0)) {
        return above(st, ctx, rect(x, y, 0.0, 0.0), s, 4.0);
    }
    if if bottom { y > ctx.h - STRIP } else { y < strip } {
        return above(st, ctx, rect(x, if bottom { ctx.h - STRIP } else { strip }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.between(MARGIN, ctx.w - s.0 - MARGIN), top.between(MARGIN, ctx.h - s.1 - MARGIN), s.0, s.1)
}
/// Where a message goes that has just come, if not onto the bar. `shown`: the bar is in sight there. `taken`: something else is
/// in the place of the date.
pub fn perch(st: &State, shown: bool, taken: bool) -> Option<Perch> {
    match if shown { st.cfg.alerts.place } else { st.cfg.alerts.place_hidden } {
        Perch::Bar if !taken => None,
        Perch::Bar if st.edge() == Edge::Bottom => Some(Perch::Top),
        Perch::Bar => Some(Perch::Bottom),
        at => Some(at),
    }
}
/// A message away from the bar. `bar`: that is in sight, and has its edge for itself.
pub fn message(st: &State, ctx: Ctx, at: Perch, s: (f32, f32), bar: bool) -> Rect {
    const AIR: f32 = 14.0;
    let taken = |edge: Edge| if bar && st.edge() == edge { MARGIN + bar::ROW_H } else { 0.0 };
    let w = s.0.min((ctx.w - 2.0 * AIR).max(1.0));
    let y = if at.top() { ctx.over + taken(Edge::Top) + AIR } else { ctx.h - taken(Edge::Bottom) - AIR - s.1 };
    rect((AIR + (ctx.w - w - 2.0 * AIR) * at.along()).round(), y, w, s.1)
}
/// Where it comes from: the edge it is next to, or the corner.
pub fn whence(at: Perch, r: Rect) -> Rect {
    let (w, h) = ((r.w * 0.5).round(), 30.0_f32.min(r.h));
    rect(r.x + (r.w - w) * at.along(), if at.top() { r.y - h } else { r.bottom() }, w, h)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}
/// The window of the settings, which somebody may have moved: so far from the middle, as long as all of it can be reached.
pub fn window(st: &State, ctx: Ctx, s: (f32, f32), by: (f32, f32)) -> Rect {
    let m = middle(ctx, s);
    // Below what is along the top, where its head would be out of reach.
    let top = ctx.over + MARGIN + if st.edge() == Edge::Top { bar::ROW_H } else { 0.0 };
    // And above a bar that is always there, which lies in front of it.
    let foot = if st.edge() == Edge::Bottom && st.hide() == Hide::Never { bar::ROW_H + MARGIN } else { MARGIN };
    let y = (m.y + by.1).min((ctx.h - s.1 - foot).max(m.y)).max(top.min(m.y));
    rect((m.x + by.0).between(MARGIN, ctx.w - s.0 - MARGIN).round(), y.round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    #[test]
    fn the_settings_stay_within_reach() {
        let mut st = State::new(Default::default(), Default::default());
        let sizes = [(1920.0, 1080.0), (2560.0, 1440.0), (2560.0, 720.0), (800.0, 600.0), (640.0, 360.0)];
        for ((w, h), edge) in sizes.into_iter().flat_map(|s| [(s, Edge::Top), (s, Edge::Bottom)]) {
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
        let low = |hide| {
            st.cfg.bar.hide = hide;
            window(&st, ctx, (838.0, 650.0), (0.0, 9000.0)).bottom()
        };
        assert_eq!([Hide::Never, Hide::Always].map(low), [1440.0 - bar::ROW_H - MARGIN, 1440.0 - MARGIN]);
    }
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        (Ctx { apps: 0, monitor: 0, w, h, ..Default::default() }, State::new(Default::default(), Default::default()))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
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
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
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
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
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
        let names = |v: &[(Island, Rect)]| v.iter().map(|p| p.0).collect::<Vec<_>>();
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
                        let r = v.iter().find(|p| p.0 == *i).unwrap().1;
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
            st.cfg.bar.order.extend([Island::Mail, Island::Phone, Island::Discord]);
            let size = (384.0, 500.0);
            let v = islands(&st, &sh, &mut ctx, Some((island, size)));
            let r = v.iter().find(|x| x.0 == island).unwrap().1;
            assert_eq!((r.w, r.h), size);
            assert!(r.x >= MARGIN && r.right() <= w - MARGIN, "{island:?} {r:?}");
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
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
        for (edge, line) in [(Edge::Bottom, false), (Edge::Top, false), (Edge::Bottom, true), (Edge::Top, true)] {
            st.cfg.bar.edge = edge;
            (ctx.top, ctx.over) = (line, if line { 28.0 } else { 0.0 });
            let mut c = ctx;
            let row = islands(&st, &shared(), &mut c, None);
            for at in Perch::ALL.into_iter().skip(1) {
                let r = message(&st, ctx, at, size, true);
                assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= ctx.over + MARGIN && r.bottom() <= ctx.h - MARGIN, "{at:?} {r:?}");
                assert!(row.iter().all(|(_, i)| r.bottom() < i.y || r.y > i.bottom()), "{at:?} lies on the bar");
                assert_eq!((r.cy() < ctx.h / 2.0, r.cx().total_cmp(&(ctx.w / 2.0))), (at.top(), at.along().total_cmp(&0.5)), "{at:?}");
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
        for edge in [Edge::Bottom, Edge::Top] {
            st.cfg.bar.edge = edge;
            (ctx.top, ctx.over) = (true, 28.0);
            (st.cfg.bar.status_bar, st.cfg.status.date_in_bar) = (true, true);
            assert!(on(&islands(&st, &sh, &mut ctx, None), Island::Status), "nobody asked for less in the bar");
            st.cfg.status.date_in_bar = false;
            let calm = islands(&st, &sh, &mut ctx, None);
            assert!(!on(&calm, Island::Status), "nothing goes on, and the time is up there");
            assert!(calm.iter().all(|(_, r)| r.y > ctx.over && r.bottom() < ctx.h));
            st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
            assert!(on(&islands(&st, &sh, &mut ctx, None), Island::Status));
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
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::ShowDesktop);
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
        // Anywhere else, and without room to stand apart, it is one of the row.
        st.cfg.bar.order.rotate_right(1);
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!((v[0].0, v[0].1.right() + GAP), (Island::ShowDesktop, v[1].1.x));
        st.cfg.bar.order.rotate_left(1);
        let w = before.last().unwrap().1.right() - before[0].1.x + 2.0 * MARGIN + GAP + bar::H;
        let v = islands(&st, &sh, &mut screen(w, 864.0).0, None);
        assert_eq!(v[v.len() - 2].1.right() + GAP, v[v.len() - 1].1.x);
    }
    #[test]
    fn an_app_stays_under_the_pointer_while_it_gets_louder() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let of = |v: &[(Island, Rect)], i: Island| v.iter().find(|p| p.0 == i).unwrap().1;
        let before = islands(&st, &sh, &mut ctx, None);
        st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(60));
        st.volume_of = Some(smooth_platform::audio::Heard { id: "player".into(), volume: Some(0.5) });
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (apps, desk) = (of(&before, Island::Apps), of(&before, Island::ShowDesktop));
        assert!(of(&after, Island::Apps).x < apps.x - 10.0, "the date needs more room than before");
        hold(&mut after, Island::Apps, apps.x, ctx.w);
        assert_eq!((of(&after, Island::Apps), of(&after, Island::ShowDesktop)), (apps, desk));
        // Nothing leaves the screen for it, and nothing lies on something else.
        for w in [1536.4, 1000.0, 700.0] {
            ctx.w = w;
            for x in [0.0, 300.0, w] {
                let mut v = islands(&st, &sh, &mut ctx, None);
                hold(&mut v, Island::Apps, x, w);
                assert!(v[0].1.x >= MARGIN - 0.5 && v.windows(2).all(|p| p[0].1.right() + GAP <= p[1].1.x + 1.0) && v[v.len() - 1].1.right() <= w - MARGIN + 1.0, "{x} on {w}: {v:?}");
            }
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
