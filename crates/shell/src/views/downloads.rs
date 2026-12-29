//! Files from the internet: how far those are that are on their way, and the last ones that have come.
use super::bar::{percent, speed};
use super::home::since;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::Bar;
use smooth_core::downloads::{base, left, share, Load};
use smooth_core::i18n::{plural, span, tr};
use smooth_core::keys::Does;
use smooth_core::{rect, Rect};
use smooth_platform::downloads::Got;

const W: f32 = 456.0;
const PAD: f32 = 20.0;
const HEAD: f32 = 46.0;
const GAP: f32 = 12.0;
/// One on its way, and the space below it.
const GOING: f32 = 72.0;
const NEXT: f32 = 8.0;
const LABEL: f32 = 28.0;
const ROW: f32 = 50.0;
/// So much of the list is in view, and half a row more: there is something to scroll.
const LIST: f32 = 6.5 * ROW;
const EMPTY: f32 = 132.0;
const FOOT: f32 = 38.0;

/// What they are called: by its name if it is one, and by their number.
pub fn title(l: &[Load]) -> String {
    match l {
        [one] if !one.name.is_empty() => one.name.clone(),
        [_] => tr("Download").into(),
        _ => plural(l.len() as u64, "download", "downloads"),
    }
}
/// Why they do not get any further, if they do not.
fn stands(l: &[Load]) -> Option<&'static str> {
    if l.iter().all(|l| l.paused) {
        Some(tr("Paused"))
    } else if l.iter().all(|l| l.paused || l.waits) {
        Some(tr("Waiting"))
    } else {
        None
    }
}
/// The shortest way to say how far they are: `62% · 2m`, or `312 MB · 8.4 MB/s` if nobody knows how large they get.
pub fn briefly(bar: &Bar, l: &[Load]) -> String {
    let done = || bytes(l.iter().map(|l| l.done).sum());
    let fast: u64 = l.iter().map(|l| l.speed).sum();
    let far = share(l).map_or_else(done, percent);
    match (stands(l), left(l)) {
        (Some(why), _) => format!("{why} · {far}"),
        (None, Some(secs)) => format!("{far} · {}", span(secs as i64)),
        (None, None) if fast > 0 => format!("{far} · {}", speed(bar, fast as f64)),
        _ => far,
    }
}
/// The same with everything that is known: `312 MB of 1.2 GB · 8.4 MB/s · 2m to go`.
fn fully(bar: &Bar, l: &Load) -> String {
    let one = std::slice::from_ref(l);
    let far = if l.total > 0 { tr("{} of {}").replacen("{}", &bytes(l.done), 1).replacen("{}", &bytes(l.total), 1) } else { bytes(l.done) };
    let fast = stands(one).map(String::from).or_else(|| (l.speed > 0).then(|| speed(bar, l.speed as f64)));
    let rest = left(one).map(|s| tr("{} to go").replace("{}", &span(s as i64)));
    [Some(far), fast, rest].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// The sign for them, in a ring that closes.
pub fn ring(ui: &Ui, r: Rect, radius: f32, width: f32, l: &[Load]) {
    let c = ui.c;
    let glyph = if stands(l).is_some() { g::PAUSE } else { g::DOWNLOAD };
    ui.p.ring(r.cx(), r.cy(), radius, width, share(l).unwrap_or(0.0), c.accent, c.track);
    ui.p.icon(glyph, r, 11.0, c.dim);
}

/// All of the list, without the edge of the panel.
fn height(st: &State) -> f32 {
    let (going, got) = (st.downloads.going.len() as f32, st.downloads.got.len() as f32);
    going * (GOING + NEXT) + if got > 0.0 { got * ROW + if going > 0.0 { LABEL } else { 0.0 } } else { 0.0 }
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let list = height(st);
    let list = if list > 0.0 { list.min(LIST.max(st.downloads.going.len().min(3) as f32 * (GOING + NEXT) + LABEL + 2.5 * ROW)) } else { EMPTY };
    (W, (PAD + HEAD + GAP + list + GAP + FOOT + PAD - 4.0).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let going = &st.downloads.going;
    let mut a = ui.p.area().inset(PAD, PAD);
    a.h += 4.0;
    let mut head = a.cut_top(HEAD);
    ui.icon_button(rect(head.right() - 26.0, head.y - 4.0, 30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    head.cut_right(34.0);
    let sub = match going.len() {
        0 => tr("Nothing on its way").to_string(),
        n => format!("{} · {}", plural(n as u64, "file on its way", "files on their way"), briefly(&st.cfg.bar, going)),
    };
    ui.text(tr("Downloads"), rect(head.x, head.y, head.w, 26.0), 19.0, 600, c.text);
    ui.text(&sub, rect(head.x, head.y + 26.0, head.w, 18.0), 12.5, 400, c.dim);
    a.cut_top(GAP);

    let mut foot = a.cut_bottom(FOOT);
    a.cut_bottom(GAP);
    let list = height(st);
    if list > 0.0 {
        ui.out.body = Some((a, list));
    } else {
        ui.empty(a, g::DOWNLOAD, tr("Nothing here yet"), tr("What you download waits here for you"));
    }
    let label = tr("Open folder");
    let w = (ui.p.measure(label, 13.0, 600) + 36.0).max(92.0);
    ui.button(foot.cut_right(w), None, label, Kind::Normal, Act::Download(OnDownload::Folder));
    ui.keys_at(&mut foot, Does::Downloads);
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let (going, got) = (&st.downloads.going, &st.downloads.got);
    for l in going {
        on_its_way(ui, l, a.cut_top(GOING));
        a.cut_top(NEXT);
    }
    if !going.is_empty() && !got.is_empty() {
        ui.text(tr("Recent"), a.cut_top(LABEL).inset(4.0, 0.0), 12.0, 600, c.faint);
    }
    for x in got {
        row(ui, x, a.cut_top(ROW));
    }
}

fn on_its_way(ui: &mut Ui, l: &Load, r: Rect) {
    let c = ui.c;
    if !ui.p.sees(r) {
        return;
    }
    ui.card(r);
    let one = std::slice::from_ref(l);
    let mut a = r.inset(14.0, 11.0);
    let b = a.cut_left(34.0).center(34.0, 34.0);
    ui.p.fill(b, 17.0, c.accent.alpha(0.18));
    ui.p.icon(if stands(one).is_some() { g::PAUSE } else { g::DOWNLOAD }, b, 15.0, c.accent);
    a.cut_left(13.0);
    let mut top = a.cut_top(19.0);
    if let Some(v) = share(one) {
        ui.right(&percent(v), top.cut_right(42.0), 13.0, 600, c.text);
        top.cut_right(6.0);
    }
    ui.text(&title(one), top, 13.0, 600, c.text);
    let line = rect(a.x, a.y + 6.0, a.w, 4.0);
    ui.p.fill(line, 2.0, c.track);
    if let Some(v) = share(one).filter(|v| *v > 0.0) {
        ui.p.fill(rect(line.x, line.y, (line.w * v).max(4.0), line.h), 2.0, if stands(one).is_some() { c.dim } else { c.accent });
    }
    let about = fully(&ui.st.cfg.bar, l);
    ui.text(&about, rect(a.x, line.bottom() + 5.0, a.w, 16.0), 11.5, 400, c.dim);
    let s = ui.spot(r, &title(one), CORNER, Act::None);
    s.detail = about;
    s.glow = None;
}

/// A file that has come: a click opens it, and it can be dragged from here to where it is needed.
fn row(ui: &mut Ui, x: &Got, r: Rect) {
    let c = ui.c;
    let q = r.inset(0.0, 1.0);
    let name = base(&x.path);
    let s = ui.spot(q, &format!("{}: {name}", tr("Open")), ROW_CORNER, Act::Download(OnDownload::Open(x.path.clone())));
    s.alt = Act::Open(What::Menu(Menu::Download(x.path.clone())));
    s.take = Some(Take::File(x.path.clone()));
    if !ui.p.sees(q) {
        return;
    }
    let mut r = q.inset(8.0, 0.0);
    ui.picture(&IconRef::File(x.path.clone()), r.cut_left(32.0).center(30.0, 30.0));
    r.cut_left(11.0);
    let b = r.cut_right(28.0).center(28.0, 28.0);
    ui.icon_button(b, g::FOLDER, tr("Show in folder"), Act::Download(OnDownload::Reveal(x.path.clone()))).tip = Some(tr("Show in folder").into());
    let (when, w) = since(ui, x.at);
    ui.right(&when, r.cut_right(w.max(50.0) + 12.0).inset(6.0, 0.0), 11.5, 400, c.faint);
    ui.text(name, rect(r.x, r.y + 6.0, r.w, 19.0), 13.0, 600, c.text);
    let about = [bytes(x.size), x.from.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    ui.text(&about, rect(r.x, r.y + 25.0, r.w, 16.0), 11.5, 400, c.dim);
}

/// A line in Home while something is on its way.
pub const CARD: f32 = 52.0;
pub fn card(ui: &mut Ui, r: Rect) {
    let c = ui.c;
    let l = &ui.st.downloads.going;
    ui.card(r);
    let (title, about) = (title(l), briefly(&ui.st.cfg.bar, l));
    let s = ui.spot(r, &title, CORNER, Act::Download(OnDownload::Show));
    s.detail = about.clone();
    let mut a = r.inset(10.0, 9.0);
    let place = a.cut_left(34.0);
    ring(ui, place, 13.0, 3.2, l);
    a.cut_left(10.0);
    a.cut_right(6.0);
    let w = ui.p.measure(&about, 12.5, 400).ceil() + 2.0;
    ui.right(&about, a.cut_right(w.min(a.w * 0.55)), 12.5, 400, c.dim);
    a.cut_right(12.0);
    ui.text(&title, a, 13.0, 600, c.text);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn as_much_as_is_known() {
        let l = |name: &str, done: u64, total: u64, speed: u64| Load { name: name.into(), done: done << 20, total: total << 20, speed: speed << 20, ..Default::default() };
        let (briefly, fully) = (|v: &[Load]| briefly(&Bar::default(), v), |l: &Load| fully(&Bar::default(), l));
        let film = l("film.mp4", 500, 1000, 5);
        let say = |v: &[Load]| (title(v), briefly(v));
        assert_eq!(say(std::slice::from_ref(&film)), ("film.mp4".into(), "50% · 2m".into()));
        assert_eq!(fully(&film), "500 MB of 1 GB · 5 MB/s · 2m to go");
        // Nobody has said how large it gets, or what it is called.
        assert_eq!(say(&[l("", 20, 0, 2)]), ("Download".into(), "20 MB · 2 MB/s".into()));
        assert_eq!((fully(&l("", 20, 0, 0)), briefly(&[l("", 20, 0, 0)])), ("20 MB".into(), "20 MB".into()));
        assert_eq!(say(&[film.clone(), l("a.zip", 100, 200, 0)]), ("2 downloads".into(), "50% · 2m".into()));
        assert_eq!(briefly(&[film.clone(), l("a.zip", 100, 0, 1)]), "600 MB · 6 MB/s");
        let (paused, waits) = (Load { paused: true, speed: 0, ..film.clone() }, Load { waits: true, speed: 0, ..film.clone() });
        assert_eq!((briefly(std::slice::from_ref(&paused)), fully(&paused)), ("Paused · 50%".into(), "500 MB of 1 GB · Paused".into()));
        assert_eq!((briefly(&[paused.clone(), waits.clone()]), briefly(&[paused, film])), ("Waiting · 50%".into(), "50% · 3m".into()));
        assert_eq!(fully(&waits), "500 MB of 1 GB · Waiting");
    }
}
