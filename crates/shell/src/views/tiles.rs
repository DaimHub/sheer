//! Windows that share a screen: the screen in small, the ways to share it, and who takes part.
use super::desk::windows;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::i18n::tr;
use smooth_core::keys::Does;
use smooth_core::tiles::{places, Place, Plan, BIG_MAX, BIG_MIN};
use smooth_core::{rect, Rect};

const W: f32 = 456.0;
const PAD: f32 = 20.0;
const HEAD: f32 = 46.0;
const GAP: f32 = 12.0;
/// The ways to share a screen: a picture with a name below.
const PLANS: f32 = 78.0;
const BIG: f32 = 34.0;
const ROW: f32 = 42.0;
/// So many apps are in view, and half of one more: there is something to scroll.
const ROWS: f32 = 3.5;
const EMPTY: f32 = 96.0;
const FOOT: f32 = 38.0;

pub fn name(p: Plan) -> &'static str {
    match p {
        Plan::Halves => tr("Halves"),
        Plan::Main => tr("One big"),
        Plan::Middle => tr("In the middle"),
        Plan::Columns => tr("Columns"),
        Plan::Grid => tr("Grid"),
    }
}

/// As much of the panel as the shape of the screens asks for.
fn map_height(f: &Floor) -> f32 {
    let of = |([.., w, h], _): &(Place, usize)| (W - 2.0 * (PAD + 14.0)) * *h as f32 / (*w).max(1) as f32 + 24.0;
    f.all.iter().map(of).fold(112.0, f32::max).min(196.0).round()
}
fn list_height(f: &Floor) -> f32 {
    f.all.iter().map(|(_, n)| if *n == 0 { EMPTY } else { (*n as f32).min(ROWS) * ROW }).fold(ROW, f32::max)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let f = &st.tiles.floor;
    (W, (PAD + HEAD + GAP + map_height(f) + GAP + PLANS + GAP + BIG + GAP + list_height(f) + GAP + FOOT + PAD - 4.0).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let f = &st.tiles.floor;
    let n = f.tiles.len();
    let mut a = ui.p.area().inset(PAD, PAD);
    a.h += 4.0;
    let mut head = a.cut_top(HEAD);
    ui.icon_button(rect(head.right() - 26.0, head.y - 4.0, 30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    head.cut_right(34.0);
    let of = f.all.len();
    if of > 1 {
        let ways = [(g::RIGHT, tr("The next screen"), f.nth + 1), (g::LEFT, tr("The screen before"), f.nth + of - 1)];
        for (glyph, label, to) in ways {
            let b = head.cut_right(30.0);
            ui.icon_button(rect(b.x, b.y - 4.0, 30.0, 30.0), glyph, label, Act::Tile(OnTile::Screen(to % of)));
        }
    }
    let all = windows(f.apps.iter().map(|a| a.1).sum());
    let sub = match of {
        0 | 1 => tr("{} on this screen").replace("{}", &all),
        _ => format!("{} · {all}", tr("Screen {}").replace("{}", &(f.nth + 1).to_string())),
    };
    ui.text(tr("Arrange windows"), rect(head.x, head.y, head.w, 26.0), 19.0, 600, c.text);
    ui.text(&sub, rect(head.x, head.y + 26.0, head.w, 18.0), 12.5, 400, c.dim);
    a.cut_top(GAP);
    map(ui, a.cut_top(map_height(f)));
    a.cut_top(GAP);
    plans(ui, a.cut_top(PLANS));
    a.cut_top(GAP);
    big(ui, a.cut_top(BIG));
    a.cut_top(GAP);

    let mut foot = a.cut_bottom(FOOT);
    a.cut_bottom(GAP);
    if f.apps.is_empty() {
        ui.empty(a, g::WINDOW, tr("No windows"), tr("New ones find their place by themselves"));
    } else {
        ui.out.body = Some((a, f.apps.len() as f32 * ROW));
    }
    let (label, kind) = match (f.on, n) {
        (true, _) => (tr("Stop arranging").to_string(), Kind::Normal),
        (false, 0) => (tr("Arrange").to_string(), Kind::Primary),
        _ => (tr("Arrange {}").replace("{}", &windows(n)), Kind::Primary),
    };
    let w = (ui.p.measure(&label, 13.0, 600) + 36.0).max(92.0);
    ui.button(foot.cut_right(w), None, &label, kind, Act::Tile(OnTile::Turn));
    ui.keys_at(&mut foot, Does::Tile);
}

/// How much of the screen the big window has. Where all are of one size the line keeps its place, so that the ways to
/// share the screen stay under the pointer.
fn big(ui: &mut Ui, mut r: Rect) {
    let c = ui.c;
    let f = &ui.st.tiles.floor;
    let percent = r.cut_right(44.0);
    r.cut_right(6.0);
    let slider = r.cut_right(200.0);
    let slider = slider.center(slider.w, 28.0);
    if !f.plan.has_big() {
        ui.text(tr("Big window"), r.inset(4.0, 0.0), 13.0, 400, c.faint);
        return ui.p.fill(slider, slider.h / 2.0, c.well);
    }
    ui.text(tr("Big window"), r.inset(4.0, 0.0), 13.0, 400, c.text);
    ui.right(&smooth_core::i18n::percent((f.big * 100.0).round()), percent, 12.5, 400, c.text);
    ui.slider(slider, (f.big - BIG_MIN) / (BIG_MAX - BIG_MIN), None, tr("Big window"), Slide::Big);
}

/// Everything on the desktop at its place in `r`, which has room for all of `of`.
fn scale(of: Place, r: Rect) -> impl Fn(Place) -> Rect {
    let [l, t, w, h] = of.map(|n| n as f32);
    let k = (r.w / w.max(1.0)).min(r.h / h.max(1.0));
    let (x, y) = (r.cx() - w * k / 2.0, r.cy() - h * k / 2.0);
    move |a| rect(x + (a[0] as f32 - l) * k, y + (a[1] as f32 - t) * k, a[2] as f32 * k, a[3] as f32 * k)
}

/// The screen in small. A click on a window makes it the big one.
fn map(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let f = &st.tiles.floor;
    ui.card(r);
    let to = scale(f.screen, r.inset(14.0, 12.0));
    let (all, shared) = (to(f.screen), to(f.area));
    ui.p.fill(all, 7.0, c.well);
    // What is left free is where the bar is.
    for (y, h) in [(all.y, shared.y - all.y), (shared.bottom(), all.bottom() - shared.bottom())] {
        if h > 4.0 {
            ui.p.fill(rect(all.cx() - 20.0, y + h / 2.0 - 1.5, 40.0, 3.0), 1.5, c.faint);
        }
    }
    let paper = if c.dark { c.solid.mix(c.text, 0.24) } else { Color::WHITE };
    let mut seen: Vec<Place> = vec![];
    for (i, (h, place)) in f.tiles.iter().enumerate() {
        if seen.contains(place) {
            // There was no room for more, so it lies below the one before.
            continue;
        }
        seen.push(*place);
        let q = to(*place).inset(1.0, 1.0);
        ui.p.fill(q, 5.0, paper);
        ui.p.stroke(q, 5.0, 1.0, c.line);
        let app = st.owner.get(h).cloned().unwrap_or_default();
        let title = st.wins.iter().find(|w| w.hwnd == *h).map_or(String::new(), |w| w.title.clone());
        let named = q.w > 96.0 && q.h > 58.0;
        let size = (q.w.min(q.h) * 0.5).clamp(9.0, 28.0);
        let mut m = q.center(size, size);
        if named {
            m.y -= 9.0;
            ui.center(&title, rect(q.x + 8.0, m.bottom() + 5.0, q.w - 16.0, 16.0), 11.5, 400, c.dim);
        }
        ui.picture(&IconRef::App(app.clone()), m);
        let below = f.tiles.iter().filter(|t| t.1 == *place).count() - 1;
        if below > 0 {
            let b = rect(q.right() - 24.0, q.y + 4.0, 20.0, 15.0);
            ui.p.fill(b, 7.5, c.track);
            ui.center(&format!("+{below}"), b, 10.5, 600, c.text);
        }
        let name = if title.is_empty() { st.app_name(&app) } else { title };
        let (act, tip) = if i > 0 && f.plan.has_big() { (Act::Tile(OnTile::First(*h)), tr("Make it the big one: {}").replace("{}", &name)) } else { (Act::None, name.clone()) };
        ui.spot(q, &name, 5.0, act).tip = Some(tip);
    }
}

/// A card for each way to share the screen, in the shape of the screen.
fn plans(ui: &mut Ui, r: Rect) {
    let c = ui.c;
    let f = &ui.st.tiles.floor;
    // Fewer windows than that and most of them look the same.
    let n = f.tiles.len().clamp(3, 6);
    for (p, cell) in Plan::ALL.into_iter().zip(r.columns(Plan::ALL.len(), 6.0)) {
        let on = p == f.plan;
        ui.plate(cell, ROW_CORNER, c.card);
        if on {
            ui.out.ring = Some((cell, ROW_CORNER));
        }
        let mut a = cell.inset(9.0, 8.0);
        let label = a.cut_bottom(18.0);
        a.cut_bottom(3.0);
        // Drawn large and then made small, so that nothing is lost to whole pixels.
        let area = f.area.map(|n| n.max(1));
        let to = scale(area, a);
        let least = [area[2] / 8, area[3] / 8];
        for (i, q) in places(p, area, area[2].max(area[3]) / 40, f.big, least, &vec![[0; 2]; n]).into_iter().enumerate() {
            let first = i == 0 && p.has_big();
            ui.p.fill(to(q), 2.0, if first { c.accent.alpha(if on { 1.0 } else { 0.55 }) } else { c.text.alpha(if on { 0.34 } else { 0.2 }) });
        }
        ui.center(name(p), label.inset(-6.0, 0.0), 11.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        ui.spot(cell, name(p), ROW_CORNER, Act::Tile(OnTile::Plan(p))).role = Role::Radio(on);
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for (id, n, part) in &st.tiles.floor.apps {
        let r = a.cut_top(ROW);
        let name = st.app_name(id);
        let mut q = r.inset(8.0, 0.0);
        let (on, sub) = match part {
            Part::Takes => (true, windows(*n)),
            Part::Free => (false, tr("Stays where it is").into()),
            Part::Fixed => (false, tr("Its size cannot be changed").into()),
            Part::Above => (false, tr("Runs as administrator, so it cannot be moved").into()),
        };
        let choice = matches!(part, Part::Takes | Part::Free);
        if choice {
            ui.spot(rect(r.x, r.y + 1.0, r.w, ROW - 2.0), &name, ROW_CORNER, Act::Tile(OnTile::Free(id.clone()))).role = Role::Toggle(on);
        }
        ui.picture(&IconRef::App(id.clone()), q.cut_left(26.0).center(26.0, 26.0));
        q.cut_left(11.0);
        let b = q.cut_right(24.0).center(20.0, 20.0);
        if on || choice {
            ui.tick(id, b, on);
        }
        q.cut_right(10.0);
        let ink = if on { (c.text, c.dim) } else { (c.dim, c.faint) };
        ui.text(&name, rect(q.x, q.y + 4.0, q.w, 19.0), 13.0, 600, ink.0);
        ui.text(&sub, rect(q.x, q.y + 22.0, q.w, 16.0), 11.5, 400, ink.1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_screen_in_small() {
        let screen = [640, 2160, 2560, 720];
        let r = rect(10.0, 10.0, 400.0, 100.0);
        let to = scale(screen, r);
        let all = to(screen);
        assert!((all.h - 100.0).abs() < 0.1 && (all.cx() - r.cx()).abs() < 0.1 && (all.y - 10.0).abs() < 0.1);
        let half = to([1920, 2160, 1280, 720]);
        assert!((half.x - all.cx()).abs() < 0.1 && (half.right() - all.right()).abs() < 0.1);
        // Nothing at all does no harm.
        let _ = scale([0; 4], r)([0, 0, 1, 1]);
    }
}
