//! A call in Discord, as a panel. It is made like quick settings: tiles that switch, with more behind the arrow.
use super::quick::{choice, head, wide};
use crate::icons::DISCORD;
use crate::state::*;
use crate::ui::*;
use smooth_core::discord::{No, Person, Side};
use smooth_core::i18n::{language_code, plural, span, tr};
use smooth_core::Rect;
use smooth_platform::discord::Way;

const W: f32 = 384.0;
const PAD: f32 = 18.0;
const TILE: f32 = 62.0;
const GAP: f32 = 12.0;
const ROW: f32 = 44.0;
const FOOT: f32 = 36.0;
/// The place for people when there are none.
const NOBODY: f32 = 110.0;
/// So many of them get a row. Rooms where a few speak to a thousand are not what this is for.
pub const MOST: usize = 100;
/// In percent. The others can be made twice as loud as they are.
pub const LOUDEST: f32 = 200.0;

/// What the picture of somebody is kept under.
pub fn picture(p: &Person) -> String {
    format!("{DISCORD}{}/{}", p.id, p.face.as_deref().unwrap_or(""))
}
/// What the call is called. In one between friends that is who the others are.
pub fn title(d: &Discord) -> String {
    match d.room().map(|r| r.title(&d.now.me)) {
        Some(t) if !t.is_empty() => t,
        _ => tr("Call").into(),
    }
}
/// Where it is, and for how long already.
fn place(d: &Discord) -> String {
    let Some(r) = d.room() else { return d.now.name.clone() };
    if !r.linked {
        return tr("Connecting…").into();
    }
    let long = d.since.map(|s| s.elapsed().as_secs() as i64).filter(|s| *s >= 60).map(span);
    let server = match &r.server {
        _ if d.now.old => tr("Hidden, as it was last seen"),
        _ if d.by_window() => tr("Call in Discord"),
        s => s.as_ref().map_or(tr("Call between friends"), |s| &s.1),
    };
    [Some(server.to_string()).filter(|s| !s.is_empty()), long].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}
/// What to say when it has not done something: its own words, if there are any.
fn not(d: &Discord) -> Option<&str> {
    d.not.as_ref().map(|w| {
        if w.is_empty() {
            tr("Discord does not do that")
        } else if language_code() == "en" {
            w
        } else {
            tr("Discord refuses this for now")
        }
    })
}
/// How things stand between Discord and us, and what there is to be done about it.
pub fn about(d: &Discord) -> (&'static str, String) {
    let (title, sub) = match &d.now.way {
        Way::Away => (tr("Discord is not running"), tr("Its calls show up as soon as it does")),
        Way::Calls => (tr("Connecting…"), ""),
        Way::Stranger => (tr("Discord does not let us in yet"), tr("It asks you once, in a window of its own")),
        Way::Asks => (tr("Discord is asking you"), tr("Accept in its window")),
        Way::In | Way::Window(_) => (tr("Connected"), d.now.name.as_str()),
        Way::No(n) => match n {
            No::App => (tr("Discord does not know this application"), tr("Compare its number with the one on its page")),
            No::User => (tr("You have refused in Discord"), tr("It can ask once more")),
            No::Address => (tr("The application has no redirect address"), tr("Add it on its page OAuth2")),
            No::Private => (tr("Discord wants a secret"), tr("Switch on Public Client on the page OAuth2")),
            No::Over => (tr("What you agreed to in Discord does not hold any more"), tr("It can ask once more")),
            No::Else(words) => (tr("Discord does not let us in"), words.as_str()),
        },
    };
    (title, sub.into())
}
/// Whether Discord could ask the user now.
pub fn could_ask(d: &Discord) -> bool {
    matches!(d.now.way, Way::Stranger | Way::No(_))
}
/// The microphone in use, or what the others come out of.
fn used(s: &Side) -> &str {
    s.now().map_or("", called)
}
/// Discord goes along with Windows in its own language, which need not be ours.
fn called(device: &(String, String)) -> &str {
    if device.0 == Side::FOLLOWS {
        tr("Default")
    } else {
        &device.1
    }
}
fn side(d: &Discord, p: Pane) -> &Side {
    if p == Pane::Mic {
        &d.now.voice.mic
    } else {
        &d.now.voice.ears
    }
}

pub fn size(st: &State, ctx: Ctx, p: Pane) -> (f32, f32) {
    let d = &st.discord;
    let h = match p {
        _ if !d.ready() => PAD * 2.0 + 180.0,
        _ if d.by_window() => PAD * 2.0 + HEAD + GAP + TILE + GAP + FOOT,
        Pane::Call => PAD * 2.0 + HEAD + GAP + 2.0 * TILE + 8.0 + GAP + d.room().map_or(NOBODY, |r| (rows(r.people.len()) * ROW).min(6.5 * ROW)) + GAP + FOOT,
        _ => (PAD * 2.0 + 48.0 + 28.0 + 38.0 + 16.0 + 28.0 + side(d, p).all.len() as f32 * ROW).min(500.0),
    };
    (W, h.min(ctx.h - 24.0))
}
/// Those who get none are counted in one of their own.
fn rows(people: usize) -> f32 {
    (people.min(MOST) + (people > MOST) as usize) as f32
}

pub fn draw(ui: &mut Ui, p: Pane) {
    let a = ui.p.area().inset(PAD, PAD);
    if !ui.st.discord.ready() {
        outside(ui, a);
    } else if p == Pane::Call || ui.st.discord.by_window() {
        call(ui, a);
    } else {
        device(ui, a, p);
    }
}

fn outside(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let d = &st.discord;
    let set = Act::Open(What::Settings(Page::Discord));
    let ((title, sub), button) = match &d.now.way {
        _ if st.cfg.discord.app.is_empty() && st.cfg.discord.window => {
            ((tr("You are not in a call"), tr("Join one in Discord, and it shows up here").to_string()), Some((tr("Open Discord"), Act::Discord(OnDiscord::Go))))
        }
        _ if st.cfg.discord.app.is_empty() => ((tr("Not connected with Discord"), tr("The microphone and calls, without its window").to_string()), Some((tr("Connect"), set))),
        Way::Away => (about(d), Some((tr("Open Discord"), Act::Discord(OnDiscord::Go)))),
        Way::Stranger | Way::No(No::User | No::Over) => (about(d), Some((tr("Connect"), Act::Discord(OnDiscord::Connect)))),
        Way::No(_) => (about(d), Some((tr("Open settings"), set))),
        _ => (about(d), None),
    };
    let foot = a.cut_bottom(FOOT);
    ui.empty(a, g::HEADPHONES, title, &sub);
    if let Some((label, act)) = button {
        let w = ui.p.measure(label, 13.0, 600) + 44.0;
        ui.button(foot.center(w, 34.0), None, label, Kind::Primary, act);
    }
}

fn call(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let d = &st.discord;
    let mut buttons = vec![(g::SETTINGS, tr("Settings"), Some(Act::Open(What::Settings(Page::Discord))))];
    if d.room().is_some() {
        buttons.insert(0, (g::WINDOW, tr("Show in Discord"), Some(Act::Discord(OnDiscord::Go))));
    }
    let h = ui.rounds(a.cut_top(HEAD), &buttons);
    a.cut_top(GAP);
    let name = if d.room().is_some() { title(d) } else { "Discord".into() };
    match not(d) {
        Some(words) => ui.names(h, &name, words, c.bad),
        None => ui.names(h, &name, &place(d), c.dim),
    }

    let v = &d.now.voice;
    // One below the other where they say which microphone it is.
    let row = if d.by_window() {
        a.cut_top(TILE).columns(2, 8.0)
    } else {
        let first = a.cut_top(TILE);
        a.cut_top(8.0);
        vec![first, a.cut_top(TILE)]
    };
    let off = |off: bool, s| match off {
        true => tr("Off"),
        false if d.by_window() => tr("On"),
        false => used(s),
    };
    let to = |p| (!d.by_window()).then_some(Act::Open(What::Discord(p)));
    wide(ui, row[0], if v.silent() { g::MIC_OFF } else { g::MIC }, tr("Microphone"), off(v.silent(), &v.mic), !v.silent(), Act::Discord(OnDiscord::Mute), to(Pane::Mic));
    wide(ui, row[1], if v.deaf { g::MUTE } else { g::HEADPHONES }, tr("Sound"), off(v.deaf, &v.ears), !v.deaf, Act::Discord(OnDiscord::Deafen), to(Pane::Ears));
    a.cut_top(GAP);
    let foot = a.cut_bottom(FOOT);
    a.cut_bottom(GAP);
    match d.room() {
        Some(r) => {
            ui.button(foot, Some(g::HANG_UP), tr("Hang up"), Kind::End, Act::Discord(OnDiscord::HangUp));
            if !d.by_window() {
                ui.out.body = Some((a, rows(r.people.len()) * ROW));
            }
        }
        None => {
            ui.button(foot, Some(g::WINDOW), tr("Open Discord"), Kind::Normal, Act::Discord(OnDiscord::Go));
            ui.empty(a, g::CALL, tr("You are not in a call"), tr("Join one in Discord, and it shows up here"));
        }
    }
}

fn device(ui: &mut Ui, mut a: Rect, p: Pane) {
    let c = ui.c;
    let d = &ui.st.discord;
    let (v, s) = (&d.now.voice, side(d, p));
    let (title, off, flip, slide, most) = match p {
        Pane::Mic => (tr("Microphone"), v.silent(), OnDiscord::Mute, Slide::Mic, 100.0),
        _ => (tr("Sound"), v.deaf, OnDiscord::Deafen, Slide::Ears, LOUDEST),
    };
    head(ui, &mut a, title, Some((!off, Act::Discord(flip))), What::Discord(Pane::Call));
    let r = a.cut_top(28.0).inset(4.0, 0.0);
    let loud = if p == Pane::Mic { tr("How loud you are") } else { tr("How loud the others are") };
    match not(d) {
        Some(words) => ui.text(words, r, 13.0, 400, c.bad),
        None => ui.text(loud, r, 13.0, 600, c.dim),
    }
    ui.slider(a.cut_top(48.0), s.level / most, Some(if p == Pane::Mic { g::MIC } else { g::HEADPHONES }), loud, slide);
    a.cut_top(16.0);
    ui.text(if p == Pane::Mic { tr("Speak into") } else { tr("Play through") }, a.cut_top(28.0).inset(4.0, 0.0), 13.0, 600, c.dim);
    ui.out.body = Some((a, s.all.len() as f32 * ROW));
}

pub fn body(ui: &mut Ui, p: Pane) {
    let c = ui.c;
    let d = &ui.st.discord;
    let mut a = ui.p.area();
    if p != Pane::Call {
        let s = side(d, p);
        ui.rows(a, s.all.len(), ROW, 16.0);
        for x in &s.all {
            let on = if p == Pane::Mic { OnDiscord::Mic(x.0.clone()) } else { OnDiscord::Ears(x.0.clone()) };
            choice(ui, a.cut_top(ROW), called(x), x.0 == s.device, Act::Discord(on));
        }
        return;
    }
    let people = d.room().map_or(&[][..], |r| &r.people);
    ui.rows(a, people.len().min(MOST), ROW, 56.0);
    for p in people.iter().take(MOST) {
        person(ui, a.cut_top(ROW).inset(14.0, 0.0), p);
    }
    if people.len() > MOST {
        ui.text(&plural((people.len() - MOST) as u64, "and one more", "and {} more"), a.cut_top(ROW).inset(4.0, 0.0), 13.0, 400, c.faint);
    }
}

fn person(ui: &Ui, mut r: Rect, p: &Person) {
    let c = ui.c;
    let f = r.cut_left(30.0).center(30.0, 30.0);
    match p.face.as_ref().filter(|_| ui.p.sees(f)).and_then(|_| ui.st.icon(&picture(p))) {
        Some(b) => ui.p.image(&b, f, 15.0, 1.0),
        // Who says nothing is a little further back.
        None => face(ui.p, &p.name, &p.id, f, if p.mute || p.deaf { 0.5 } else { 1.0 }),
    }
    if p.talks {
        ui.p.ring(f.cx(), f.cy(), 17.5, 2.0, 1.0, c.good, c.good);
    }
    r.cut_left(12.0);
    for (is, glyph) in [(p.deaf, g::MUTE), (p.mute || p.deaf, g::MIC_OFF)] {
        if is {
            ui.p.icon(glyph, r.cut_right(24.0), 13.0, c.faint);
        }
    }
    ui.text(&p.name, r, 13.0, 500, if p.mute || p.deaf { c.dim } else { c.text });
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::discord::Room;
    use smooth_platform::discord::Now;
    use std::time::{Duration, Instant};

    /// A call, in which the first one is the user.
    fn call(names: &[&str]) -> Discord {
        let people = names.iter().enumerate().map(|(i, n)| Person { id: i.to_string(), name: n.to_string(), ..Default::default() }).collect();
        let room = Room { id: "7".into(), people, linked: true, ..Default::default() };
        Discord { now: Now { way: Way::In, me: "0".into(), name: names[0].into(), room: Some(room), ..Default::default() }, ..Default::default() }
    }

    #[test]
    fn a_call_has_a_name_and_a_place() {
        let mut d = call(&["Ada", "Mira", "Sam"]);
        assert_eq!((title(&d).as_str(), place(&d).as_str()), ("Mira, Sam", "Call between friends"));
        // They have hung up, and Discord has not noticed yet.
        assert_eq!(title(&call(&["Ada"])), "Call");
        let r = d.now.room.as_mut().unwrap();
        (r.name, r.server) = ("Pier".into(), Some(("9".into(), String::new())));
        assert_eq!((title(&d).as_str(), place(&d).as_str()), ("Pier", ""));
        d.now.room.as_mut().unwrap().server = Some(("9".into(), "Harbour".into()));
        d.since = Instant::now().checked_sub(Duration::from_secs(125));
        assert_eq!(place(&d), format!("Harbour · {}", span(125)));
        d.now.room.as_mut().unwrap().linked = false;
        assert_eq!(place(&d), "Connecting…");
        d.now.room = None;
        assert_eq!(place(&d), "Ada");
    }
    #[test]
    fn a_window_tells_where_it_is_and_no_more() {
        let mut d = call(&["Ada"]);
        d.now = Now { way: Way::Window(7), ..Default::default() };
        // It has the microphone, but there is no call.
        assert!(d.by_window() && !d.ready());
        d.now.room = Some(Room { id: "Pier".into(), name: "Pier".into(), linked: true, ..Default::default() });
        assert!(d.ready());
        assert_eq!((title(&d).as_str(), place(&d).as_str()), ("Pier", "Call in Discord"));
        d.now.old = true;
        d.since = Instant::now().checked_sub(Duration::from_secs(125));
        assert_eq!(place(&d), format!("Hidden, as it was last seen · {}", span(125)));
        // Before 2.0 it did not say where.
        d.now.room.as_mut().unwrap().name.clear();
        assert_eq!(title(&d), "Call");
    }
    #[test]
    fn crowds_end_with_a_number() {
        assert_eq!([0, 3, MOST, MOST + 1, 5000].map(rows), [0.0, 3.0, 100.0, 101.0, 101.0]);
    }
    #[test]
    fn a_refusal_is_never_empty() {
        let mut d = call(&["Ada"]);
        assert_eq!(not(&d), None);
        for (said, shown) in [("Locked", "Locked"), ("", "Discord does not do that")] {
            d.not = Some(said.into());
            assert_eq!(not(&d), Some(shown));
        }
    }
}
