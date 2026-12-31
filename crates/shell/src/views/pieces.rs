//! What always stands on the island of the date: which pieces there are, in which order, and the looks somebody has given them. The
//! status bar shows some of them too, in the same order.
use super::bar::{battery_color, battery_glyph, chunk, clock, devices, language, net_glyph, percent, volume_glyph, way_home, weather, Flow, Stands};
use super::quick;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{hue, Color};
use smooth_core::config::{Look, Opens, Percentage, Piece, Status, Symbol, Tile};
use smooth_core::i18n::{comma, pair, tr};
use smooth_core::rect;

/// Around a sign that has others beside it, and around one with buttons beside it.
const NEAR: f32 = 4.0;
const BESIDE: f32 = 6.0;
/// The round thing below each of them, if that is wanted: how thick it is, how thick it can get, and what is between two.
const PLATE: f32 = 28.0;
const PLATE_MOST: f32 = 34.0;
const PLATES: f32 = 5.0;
/// The most room for the name of a network.
const NET: f32 = 130.0;

/// What is between the line before all this and the first of them. Only a round button does not bring its own.
pub(super) fn off_line(st: &State) -> f32 {
    if st.cfg.date.plates {
        PLATES
    } else {
        0.0
    }
}
/// All that is there at the moment, one after the other: what is wanted and has something to tell.
pub fn all(st: &State) -> Vec<Piece> {
    let cfg = &st.cfg.date;
    let tells = |p: &Piece| match p {
        Piece::Weather => st.weather.is_some(),
        Piece::Keyboard => st.keyboard.layout().is_some(),
        Piece::Devices => !smooth_core::bluetooth::rings(&st.net.devices).is_empty(),
        Piece::Microphone => !st.in_use.microphone.is_empty(),
        Piece::Camera => !st.in_use.camera.is_empty(),
        Piece::Battery => st.battery.is_some(),
        Piece::Tile(t) => quick::useful(st, *t),
        _ => true,
    };
    cfg.order.iter().copied().filter(|p| cfg.wants(*p) && tells(p)).collect()
}
/// What one of them is called.
pub fn name(p: Piece) -> &'static str {
    match p {
        Piece::Home => tr("Home and notifications"),
        Piece::Weather => tr("Weather"),
        Piece::Keyboard => tr("Keyboard language"),
        Piece::Devices => tr("Batteries of devices"),
        Piece::Microphone => tr("Microphone in use"),
        Piece::Camera => tr("Camera in use"),
        Piece::Network => tr("Network"),
        Piece::Sound => tr("Sound"),
        Piece::Battery => tr("Battery"),
        Piece::Clock => tr("Clock"),
        Piece::Clips => tr("Clipboard"),
        Piece::Memos => tr("Notes"),
        Piece::Settings => tr("Settings"),
        Piece::Lock => tr("Lock"),
        Piece::Off => tr("Shut down or sign out"),
        Piece::Tile(t) => quick::tile(t).1,
    }
}
/// The sign that stands for it in the settings.
pub fn glyph(st: &State, p: Piece) -> char {
    match p {
        Piece::Home => g::HOME,
        Piece::Weather => g::SUN,
        Piece::Keyboard => g::KEYBOARD,
        Piece::Devices => g::HEADPHONES,
        Piece::Microphone => g::MIC,
        Piece::Camera => g::CAMERA,
        // As it is on the island.
        Piece::Network => net_glyph(st),
        Piece::Sound => g::VOLUME[3],
        Piece::Battery => st.battery.as_ref().map_or(g::BATTERY[10], battery_glyph),
        Piece::Clock => g::CLOCK,
        Piece::Clips => g::STASH,
        Piece::Memos => g::MEMO,
        Piece::Settings => g::SETTINGS,
        Piece::Lock => g::LOCK,
        Piece::Off => g::POWER,
        Piece::Tile(t) => quick::sign(t),
    }
}
/// Whether there is any use for it here.
pub fn useful(st: &State, p: Piece) -> bool {
    match p {
        Piece::Weather => st.cfg.weather.town.is_some(),
        Piece::Devices => st.net.bluetooth.is_some(),
        Piece::Battery => st.battery.is_some(),
        Piece::Tile(t) => quick::useful(st, t),
        _ => true,
    }
}
/// Its colour where each has one of its own: that of the panel it leads to, if there is one.
fn own_hue(p: Piece) -> Color {
    use hue::*;
    match p {
        Piece::Sound | Piece::Microphone | Piece::Tile(Tile::Microphones | Tile::Quiet) => ROSE,
        Piece::Battery | Piece::Tile(Tile::Power | Tile::BatterySaver) => LEAF,
        Piece::Home | Piece::Tile(Tile::Focus | Tile::NightLight) => AMBER,
        Piece::Tile(Tile::Bluetooth | Tile::Theme | Tile::Cast) => IRIS,
        Piece::Clips | Piece::Memos | Piece::Tile(Tile::Screenshot) => SUN,
        Piece::Tile(Tile::Hotspot | Tile::Vpn) => MINT,
        Piece::Off | Piece::Tile(Tile::ColourPicker) => CORAL,
        Piece::Settings | Piece::Lock | Piece::Tile(Tile::DarkMode | Tile::Project) => STEEL,
        _ => SKY,
    }
}
/// The colour of a sign that has nothing out of the ordinary to say.
pub(super) fn tone(f: &Flow, st: &State, p: Piece) -> Color {
    let c = &f.c;
    let own = match st.cfg.date.colour.as_str() {
        // On the status bar they look like all the others there, and a contrast theme has its own colours.
        _ if !f.own || c.edge.is_some() => return c.text,
        Look::ACCENT => return c.accent,
        Look::EACH => own_hue(p),
        chosen => match Color::parse(chosen) {
            Some(own) => own,
            None => return c.text,
        },
    };
    // It could be lost on this glass.
    c.with(own).accent
}

/// Whether it is one of those that tell how things stand, and lead to the quick settings or to a page of them.
fn is_sign(p: Piece) -> bool {
    matches!(p, Piece::Microphone | Piece::Camera | Piece::Network | Piece::Sound | Piece::Battery)
}
/// What a click on such a sign opens.
fn opens(st: &State, p: Piece) -> Quick {
    match p {
        _ if st.cfg.date.click == Opens::Quick => Quick::Main,
        // Without Wi-Fi there is nothing to choose from.
        Piece::Network if st.net.wifi.is_some() => Quick::Wifi,
        Piece::Sound => Quick::Sound,
        Piece::Battery => Quick::Power,
        _ => Quick::Main,
    }
}
/// Is there always one of them that opens the quick settings? What is only in use now and then does not count.
pub fn opens_quick(st: &State) -> bool {
    all(st).into_iter().any(|p| matches!(p, Piece::Network | Piece::Sound | Piece::Battery) && opens(st, p) == Quick::Main)
}
/// What such a sign says, in words.
fn says(st: &State, p: Piece) -> String {
    match p {
        Piece::Microphone => tr("{} is listening").replace("{}", &st.in_use.microphone.first().map_or(String::new(), |m| st.app_name(m))),
        Piece::Camera => pair(tr("Camera in use"), st.in_use.camera.first().map_or(String::new(), |c| st.app_name(c))),
        Piece::Network if st.net.flight => [tr("Airplane mode"), &st.net.name].join(" ").trim_end().into(),
        Piece::Network if st.net.name.is_empty() => tr("Not connected").into(),
        Piece::Network => st.net.name.clone(),
        Piece::Sound if st.sound.muted => tr("Muted").into(),
        Piece::Sound => format!("{} {}", tr("Volume"), percent(st.sound.volume)),
        Piece::Battery => st.battery.as_ref().map_or(String::new(), |b| smooth_core::i18n::percent(b.percent) + comma() + &quick::battery(b)),
        _ => String::new(),
    }
}
/// The same for all of them that are there.
pub fn status(st: &State) -> Vec<String> {
    all(st).into_iter().filter(|p| is_sign(*p)).map(|p| says(st, p)).collect()
}

/// What of all this is a single sign on the status bar: how things stand. The way to Home, the weather and the time are others.
pub(super) fn above(f: &mut Flow, st: &State) {
    // The buttons are in the bar as long as the date is.
    let here = |p: &Piece| !matches!(p, Piece::Home | Piece::Weather | Piece::Clock) && (!p.button() || st.date_above());
    let some: Vec<Piece> = all(st).into_iter().filter(here).collect();
    stand(f, st, &some, None);
}
/// One next to the other. Signs and buttons are closer together than what has words. `words`: what is said at rest.
pub(super) fn stand(f: &mut Flow, st: &State, all: &[Piece], words: Option<&str>) {
    let cfg = &st.cfg.date;
    let (air, space, plates) = (f.air, if f.own { cfg.space / 100.0 } else { 1.0 }, f.own && cfg.plates);
    // While something comes or goes, the end of a bar that lies keeps its place, and the middle of one that stands.
    let still = match &f.ui {
        None => 0.0,
        Some(ui) if f.down => ui.p.area().h / 2.0,
        Some(_) => {
            let mut dry = f.blank();
            stand(&mut dry, st, all, words);
            f.x + dry.x
        }
    };
    // The house has the words beside it. Without that they stand alone.
    let alone = words.is_some() && !all.contains(&Piece::Home);
    if plates {
        for (n, p) in alone.then_some(None).into_iter().chain(all.iter().copied().map(Some)).enumerate() {
            f.gap(if n > 0 { PLATES * space } else { 0.0 });
            placed(f, st, p, still, |f| plated(f, st, p, words));
        }
    } else {
        if alone {
            placed(f, st, None, still, |f| piece(f, st, None, words));
        }
        let small = |p: &Piece| is_sign(*p) || p.button();
        let together = |p: &Piece| is_sign(*p) && cfg.click == Opens::Quick;
        for run in all.chunk_by(|a, b| small(a) && small(b)) {
            let near = if run.iter().any(|p| p.button()) { BESIDE } else { NEAR } * space;
            // Where there is one click for all of them, its light reaches as far as that of anything else.
            let more = if !small(&run[0]) || run.iter().all(together) { 0.0 } else { (air - near).max(0.0) };
            f.gap(more);
            f.air = air - more;
            for some in run.chunk_by(|a, b| together(a) && together(b)) {
                if together(&some[0]) {
                    signs(f, st, some, 2.0 * near.min(air), still);
                } else {
                    placed(f, st, Some(some[0]), still, |f| piece(f, st, Some(some[0]), words));
                }
            }
            f.air = air;
            f.gap(more);
        }
    }
    f.air = air;
    // What somebody drags lies above all the others.
    let Some((p, x)) = held(f, st).filter(|h| all.contains(&h.0)) else { return };
    let (back, mut dry) = (f.x, f.blank());
    let draw = |f: &mut Flow| if plates { plated(f, st, Some(p), words) } else { piece(f, st, Some(p), words) };
    draw(&mut dry);
    f.x = x - dry.x / 2.0;
    let r = f.lit(if f.down { rect(f.y, f.x, f.h, dry.x) } else { rect(f.x, f.y, dry.x, f.h) });
    if let Some(ui) = f.ui.as_mut().filter(|_| !plates) {
        ui.plate(r, r.w.min(r.h) / 2.0, ui.c.track);
    }
    draw(f);
    (f.x, f.air) = (back, air);
}
/// The one that is dragged along the island, and where its middle is.
fn held(f: &Flow, st: &State) -> Option<(Piece, f32)> {
    let (p, monitor, off) = st.held_piece?;
    let a = f.ui.as_ref().filter(|ui| f.own && ui.ctx.monitor == monitor)?.p.area();
    Some((p, if f.down { a.h } else { a.w } - off))
}
/// What `draw` puts here glides to its place, and a right click on it is about it. The one that is dragged leaves room there.
fn placed(f: &mut Flow, st: &State, p: Option<Piece>, still: f32, draw: impl FnOnce(&mut Flow)) {
    let (from, below) = (f.x, f.ui.as_ref().map_or(0, |ui| ui.out.spots.len()));
    match held(f, st).filter(|h| Some(h.0) == p) {
        None => f.glides(("piece", p), still, draw),
        Some((_, x)) => {
            let mut dry = f.blank();
            draw(&mut dry);
            if let Some(ui) = &mut f.ui {
                // From there it glides on when it is let go.
                ui.within(("piece", p));
                ui.holds("at", x - dry.x / 2.0 - still);
                ui.holds("new", 1.0);
            }
            f.x += dry.x;
        }
    }
    if let Some(ui) = f.ui.as_mut().filter(|_| f.own) {
        ui.out.spots[below..].iter_mut().for_each(|s| s.alt = Act::Open(What::Menu(Menu::Piece(p))));
    }
    if let (Some(p), Some(log)) = (p, f.log) {
        log.borrow_mut().push((p, from, f.x));
    }
}
/// Which of them is at `x`, or right beside it. Between two signs that share a click there is some space.
pub fn at(all: &[Stands], x: f32) -> Option<Stands> {
    let off = |s: &Stands| (s.1 - x).max(x - s.2).max(0.0);
    all.iter().copied().filter(|s| off(s) <= BESIDE).min_by(|a, b| off(a).total_cmp(&off(b)))
}
/// Where one of them goes that is held with its middle at `x`: which one it is beside then, and whether it comes after that. None
/// if it belongs where it is.
pub fn put(all: &[Stands], p: Piece, x: f32) -> Option<(Piece, bool)> {
    let now = all.iter().position(|s| s.0 == p)?;
    let half = (all[now].2 - all[now].1) / 2.0;
    // Without it the ones after it move up.
    let gone = if let Some(next) = all.get(now + 1) { next.1 - all[now].1 } else { 0.0 };
    let others: Vec<Stands> = all.iter().enumerate().filter(|o| o.0 != now).map(|(i, s)| if i > now { (s.0, s.1 - gone, s.2 - gone) } else { *s }).collect();
    // Its middle in front of each of them, and after the last one.
    let middles = others.iter().map(|s| s.1 + half).chain(others.last().map(|s| s.2 + half));
    let off: Vec<f32> = middles.map(|m| (m - x).abs()).collect();
    let to = (0..off.len()).min_by(|a, b| off[*a].total_cmp(&off[*b]))?;
    // It has to be clearly nearer to that place, or it would go back and forth where two of them meet.
    (to != now && off[to] + 3.0 < off[now]).then(|| to.checked_sub(1).map_or((others[0].0, false), |before| (others[before].0, true)))
}
/// One of them with a click of its own. None is only what is said at rest.
fn piece(f: &mut Flow, st: &State, p: Option<Piece>, words: Option<&str>) {
    match p {
        None => {
            let (c, words) = (f.c, words.unwrap_or(""));
            chunk(f, tr("Home"), words.into(), Act::Toggle(What::Home), |f| f.resting(words, c.text));
        }
        Some(Piece::Home) => way_home(f, st, words),
        Some(Piece::Weather) => weather(f, st),
        Some(Piece::Keyboard) => language(f, st),
        Some(Piece::Devices) => devices(f, st),
        Some(Piece::Clock) => clock(f, st, st.cfg.date.shows(Symbol::Clock)),
        Some(p) if is_sign(p) => {
            let says = says(st, p);
            if let Some(s) = chunk(f, name(p), says.clone(), Act::Toggle(What::Quick(opens(st, p))), |f| sign(f, st, p)) {
                s.tip = Some(says);
            }
        }
        Some(p) => button(f, st, p),
    }
}
/// The same on something round, which has the bright colour while a button is on.
fn plated(f: &mut Flow, st: &State, p: Option<Piece>, words: Option<&str>) {
    let k = f.k;
    f.air = 0.0;
    let mut dry = f.blank();
    piece(&mut dry, st, p, words);
    // Some words need all of a bar that stands. A sign alone is in the middle of a circle.
    let high = if f.down { PLATE_MOST } else { (PLATE * k).min(PLATE_MOST) };
    let air = if dry.x <= 20.0 * k + 0.5 { (high - dry.x) / 2.0 } else { 10.0 * k };
    let (long, off) = (dry.x + 2.0 * air, (f.h - high) / 2.0);
    let on = p.and_then(|p| quick::button(st, f.c.dark, p)).is_some_and(|b| b.on == Some(true));
    f.air = air / k;
    let r = if f.down { rect(f.y + off, f.x, high, long) } else { rect(f.x, f.y + off, long, high) };
    let Some(ui) = &mut f.ui else { return piece(f, st, p, words) };
    let (v, below) = (ui.turns("plate", on), ui.out.spots.len());
    ui.plate(r, high / 2.0, ui.c.track.mix(ui.c.accent, v));
    piece(f, st, p, words);
    // That is what lights up, too.
    for s in f.ui.iter_mut().flat_map(|ui| &mut ui.out.spots[below..]) {
        (s.r, s.glow) = (r, Some(high / 2.0));
    }
}
/// Signs that share a click, which opens the quick settings: the network, the volume and the battery, and who listens or looks.
fn signs(f: &mut Flow, st: &State, all: &[Piece], apart: f32, still: f32) {
    let (own, words) = (f.own, all.iter().map(|p| says(st, *p)).collect::<Vec<_>>());
    let s = chunk(f, tr("Quick settings"), words.join(comma()), Act::Toggle(What::Quick(Quick::Main)), |f| {
        for (n, p) in all.iter().enumerate() {
            let before = n.checked_sub(1).map(|b| all[b]);
            // The signs of what is in use are smaller.
            f.gap(match before {
                None => 0.0,
                Some(Piece::Microphone | Piece::Camera) => apart - 1.0,
                Some(_) => apart,
            });
            placed(f, st, Some(*p), still, |f| sign(f, st, *p));
        }
    });
    if let Some(s) = s {
        s.tip = Some(words.join(" · "));
        if own {
            s.alt = Act::Open(What::Menu(Menu::Piece(None)));
        }
    }
}
/// One of them, with a number or a name if that is wanted.
fn sign(f: &mut Flow, st: &State, p: Piece) {
    let (c, k, cfg, tone) = (f.c, f.k, &st.cfg.date, tone(f, st, p));
    let number = if f.down { 11.0 } else { 12.5 };
    match (p, &st.battery) {
        (Piece::Microphone, _) => f.icon(g::MIC, 13.0, c.warn),
        (Piece::Camera, _) => f.icon(g::CAMERA, 13.0, c.good),
        (Piece::Network, _) => {
            // Wi-Fi can stay on in airplane mode, and then nothing else would tell.
            let glyph = if st.net.flight { g::AIRPLANE } else { net_glyph(st) };
            f.icon(glyph, 15.0, if st.net.flight || st.net.online { tone } else { c.dim });
            // One that stands has no room for that.
            if cfg.network_name && !st.net.name.is_empty() && !f.down {
                f.gap(5.0);
                let w = f.wide(&st.net.name, number * k, 400).min(NET * k).ceil() + 1.0;
                f.add(w, |ui, r| ui.text(&st.net.name, r, number * k, 400, c.dim));
            }
        }
        (Piece::Sound, _) => {
            f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { tone });
            if cfg.volume_percent {
                f.step(4.0);
                f.sized(&percent(st.sound.volume), &percent(1.0), number, 400, if st.sound.muted { c.faint } else { c.dim });
            }
        }
        (Piece::Battery, Some(b)) => {
            f.icon(battery_glyph(b), 17.0, battery_color(b, &c, tone));
            let shown = match cfg.battery_percent {
                Percentage::Always => true,
                Percentage::Low => b.percent <= Status::LOW && !b.plugged,
                Percentage::Never => false,
            };
            if shown {
                f.step(3.0);
                f.sized(&smooth_core::i18n::percent(b.percent), &percent(1.0), number, 400, c.dim);
            }
        }
        _ => {}
    }
}
/// A button that somebody has put there. What is switched on has the bright colour below it.
fn button(f: &mut Flow, st: &State, p: Piece) {
    let Some(b) = quick::button(st, f.c.dark, p) else { return };
    let (c, tone, plated) = (f.c, if b.faint { f.c.dim } else { tone(f, st, p) }, f.own && st.cfg.date.plates);
    let (size, wide) = (15.0 * f.k, (26.0 * f.k).min(f.h - 6.0));
    let tip = if b.says.is_empty() { b.name.into() } else { pair(b.name, &b.says) };
    let s = chunk(f, b.name, b.says, b.act, |f| {
        f.add(size + 2.0, |ui, r| {
            let v = ui.turns("on", b.on == Some(true));
            if v > 0.0 && !plated {
                ui.p.circle(r.cx(), r.cy(), wide / 2.0 * (0.8 + 0.2 * v), c.accent.alpha(c.accent.a * v));
            }
            ui.p.icon(b.glyph, r, size, tone.mix(c.on_accent, v));
        });
    });
    if let Some(s) = s {
        s.tip = Some(tip);
        if let Some(on) = b.on {
            s.role = Role::Toggle(on);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{paint, screen, state};
    use crate::views::bar::{size, stands};
    use smooth_core::config::{DateShows, Edge, Island};
    use smooth_platform::power::Battery;

    const WIFI: Piece = Piece::Network;
    const QUIET: Piece = Piece::Tile(Tile::Quiet);
    const NIGHT: Piece = Piece::Tile(Tile::NightLight);

    /// A laptop on which somebody listens.
    fn busy() -> State {
        let mut st = state();
        st.battery = Some(Battery { percent: 80, charging: false, plugged: false, saver: false, minutes: None });
        st.in_use.microphone = vec!["Discord.exe".into()];
        st.cfg.date.hidden = vec![Symbol::Weather];
        st
    }
    fn order(st: &State) -> Vec<Piece> {
        let fonts = smooth_compose::Gfx::fonts().unwrap();
        let all = stands(st, &fonts, screen(1080.0));
        assert!(all.windows(2).all(|w| w[0].2 <= w[1].1 + 0.01) && all.iter().all(|s| s.1 < s.2), "{all:?}");
        all.into_iter().map(|s| s.0).collect()
    }

    #[test]
    fn the_island_has_what_somebody_wants_in_their_order() {
        use Piece::*;
        let mut st = busy();
        assert_eq!(order(&st), [Home, Microphone, Network, Sound, Battery, Clock]);
        st.cfg.date.bring(QUIET, true);
        st.cfg.date.move_to(Clock, Home, false);
        st.cfg.date.move_to(Sound, Network, false);
        st.cfg.date.bring(Home, false);
        for upright in [false, true] {
            st.cfg.bar.edge = if upright { Edge::Left } else { Edge::Bottom };
            for plates in [false, true] {
                st.cfg.date.plates = plates;
                assert_eq!(order(&st), [Clock, Microphone, Sound, Network, Battery, QUIET]);
            }
        }
        // Who listens comes and goes by itself, and a computer without a battery has no saver either.
        (st.in_use.microphone, st.battery) = (vec![], None);
        st.cfg.date.bring(Tile(super::Tile::BatterySaver), true);
        assert_eq!(order(&st), [Clock, Sound, Network, QUIET]);
    }
    #[test]
    fn the_island_says_only_what_it_shows() {
        let mut st = state();
        st.sound.volume = 0.4;
        let says = |st: &State| status(st).join(" · ");
        assert_eq!(says(&st), "Not connected · Volume 40%");
        st.battery = Some(Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(125) });
        assert_eq!(says(&st), "Not connected · Volume 40% · 78%, 2h 5m left");
        (st.battery, st.sound.muted) = (None, true);
        assert_eq!(says(&st), "Not connected · Muted");
        st.net.name = "Lighthouse".into();
        st.cfg.date.show(Symbol::Sound, false);
        assert_eq!((says(&st), opens_quick(&st)), ("Lighthouse".into(), true));
        st.net.flight = true;
        assert_eq!(says(&st), "Airplane mode Lighthouse");
        st.cfg.date.show(Symbol::Network, false);
        st.in_use.microphone = vec!["C:\\Recorder.exe".into()];
        assert_eq!((says(&st), opens_quick(&st)), ("Recorder is listening".into(), false), "a program that listens does not do so for ever");
    }
    #[test]
    fn an_island_with_nothing_on_it_takes_no_room() {
        let (fonts, mut st) = (smooth_compose::Gfx::fonts().unwrap(), busy());
        for p in Piece::OWN {
            st.cfg.date.bring(p, false);
        }
        assert_eq!((order(&st), size(&st, &fonts, screen(1080.0), Island::Status).0), (vec![], 0.0));
        // What is to be said at rest is something, too.
        (st.cfg.pill.at_rest, st.cfg.pill.words) = (smooth_core::config::AtRest::Words, "Back at two".into());
        assert!(size(&st, &fonts, screen(1080.0), Island::Status).0 > 60.0);
    }
    #[test]
    fn size_and_space_make_it_longer() {
        let (fonts, mut st) = (smooth_compose::Gfx::fonts().unwrap(), busy());
        let wide = |st: &State| size(st, &fonts, screen(1080.0), Island::Status).0;
        for plates in [false, true] {
            st.cfg.date.plates = plates;
            let usual = wide(&st);
            st.cfg.date.size = 140.0;
            assert!(wide(&st) > usual * 1.1, "{plates}: {} and {usual}", wide(&st));
            (st.cfg.date.size, st.cfg.date.space) = (100.0, 200.0);
            assert!(wide(&st) > usual + 15.0, "{plates}: {} and {usual}", wide(&st));
            st.cfg.date.space = 50.0;
            assert!(wide(&st) < usual - 7.0, "{plates}: {} and {usual}", wide(&st));
            st.cfg.date.space = 100.0;
        }
    }
    #[test]
    fn signs_share_a_click_unless_each_opens_its_own_panel() {
        paint(|easel| {
            let mut st = busy();
            st.net.wifi = Some(true);
            let spots = |st: &State| {
                let (w, h) = size(st, &easel.gfx().shared, screen(1080.0), Island::Status);
                easel.draw(st, screen(1080.0), (w, h), |ui| crate::views::bar::draw(ui, Island::Status)).spots
            };
            let opened = |st: &State| spots(st).iter().filter_map(|s| if let Act::Toggle(What::Quick(q)) = &s.act { Some(*q) } else { None }).collect::<Vec<_>>();
            assert_eq!(opened(&st), [Quick::Main]);
            assert!(opens_quick(&st));
            // A button between them parts them, and so does the clock.
            st.cfg.date.bring(QUIET, true);
            st.cfg.date.move_to(QUIET, WIFI, true);
            assert_eq!(opened(&st), [Quick::Main, Quick::Main]);
            st.cfg.date.click = Opens::Own;
            assert_eq!(opened(&st), [Quick::Main, Quick::Wifi, Quick::Sound, Quick::Power]);
            assert!(!opens_quick(&st), "only while somebody listens");
            // A cable has no networks to choose from.
            st.net.wifi = None;
            assert_eq!(opened(&st), [Quick::Main, Quick::Main, Quick::Sound, Quick::Power]);
            assert!(opens_quick(&st));
            // Each has a menu about itself, and what shares a click has one for all of that.
            let menus = |st: &State| spots(st).iter().map(|s| if let Act::Open(What::Menu(Menu::Piece(p))) = &s.alt { *p } else { panic!("{}", s.label) }).collect::<Vec<_>>();
            use Piece::*;
            assert_eq!(menus(&st), [Home, Microphone, Network, QUIET, Sound, Battery, Clock].map(Some));
            st.cfg.date.click = Opens::Quick;
            assert_eq!(menus(&st), [Some(Home), None, Some(QUIET), None, Some(Clock)]);
        });
    }
    #[test]
    fn a_button_says_whether_it_is_on() {
        paint(|easel| {
            let mut st = busy();
            for p in [QUIET, NIGHT, Piece::Lock] {
                st.cfg.date.bring(p, true);
            }
            for plates in [false, true] {
                st.cfg.date.plates = plates;
                for on in [false, true] {
                    (st.cfg.alerts.do_not_disturb, st.night) = (on, Some(on));
                    let (w, h) = size(&st, &easel.gfx().shared, screen(1080.0), Island::Status);
                    let spots = easel.draw(&st, screen(1080.0), (w, h), |ui| crate::views::bar::draw(ui, Island::Status)).spots;
                    let role = |p| &spots.iter().find(|s| s.label == name(p)).unwrap().role;
                    assert!(*role(QUIET) == Role::Toggle(on) && *role(NIGHT) == Role::Toggle(on) && *role(Piece::Lock) == Role::Button);
                    assert!(spots.iter().all(|s| s.r.x >= 0.0 && s.r.right() <= w && s.r.y >= 0.0 && s.r.bottom() <= h));
                    assert!(spots.windows(2).all(|s| s[0].r.right() <= s[1].r.x + 0.01), "they lie on each other");
                }
            }
        });
    }
    #[test]
    fn what_is_dragged_goes_where_it_is_let_go() {
        use Piece::*;
        // The time is wide, the others are not.
        let all = [(Home, 0.0, 20.0), (Network, 30.0, 50.0), (Sound, 60.0, 80.0), (Clock, 90.0, 190.0)];
        assert_eq!([-5.0, 12.0, 21.0, 26.0, 45.0, 194.0, 220.0].map(|x| at(&all, x).map(|s| s.0)), [Some(Home), Some(Home), Some(Home), Some(Network), Some(Network), Some(Clock), None]);
        assert_eq!(put(&all, Home, 10.0), None);
        assert_eq!((put(&all, Home, 24.0), put(&all, Home, 28.0)), (None, Some((Network, true))));
        assert_eq!(put(&all, Home, 70.0), Some((Sound, true)));
        assert_eq!((put(&all, Home, 100.0), put(&all, Home, 140.0)), (Some((Sound, true)), Some((Clock, true))));
        assert_eq!((put(&all, Clock, 140.0), put(&all, Clock, 118.0), put(&all, Clock, 0.0)), (None, Some((Network, true)), Some((Home, false))));
        assert_eq!((put(&all, Weather, 50.0), put(&[(Home, 0.0, 20.0)], Home, 90.0)), (None, None));
        // Pulled along slowly it changes places once with each of them, and never goes back.
        let mut row = all.to_vec();
        let mut moves = vec![];
        for x in 10..230 {
            if let Some((beside, after)) = put(&row, Home, x as f32) {
                let i = row.iter().position(|s| s.0 == Home).unwrap();
                let one = row.remove(i);
                let to = row.iter().position(|s| s.0 == beside).unwrap() + after as usize;
                row.insert(to, one);
                let mut at = 0.0;
                for s in &mut row {
                    (at, *s) = (at + s.2 - s.1 + 10.0, (s.0, at, at + s.2 - s.1));
                }
                moves.push(to);
            }
        }
        assert_eq!(moves, [1, 2, 3]);
    }
    #[test]
    fn what_is_dragged_is_under_the_pointer() {
        paint(|easel| {
            let mut st = busy();
            st.cfg.date.click = Opens::Own;
            for (rtl, plates) in [(false, false), (false, true), (true, false), (true, true)] {
                (st.rtl, st.cfg.date.plates, st.held_piece) = (rtl, plates, None);
                let (w, h) = size(&st, &easel.gfx().shared, screen(1080.0), Island::Status);
                let spots = |st: &State| easel.draw(st, screen(1080.0), (w, h), |ui| crate::views::bar::draw(ui, Island::Status)).spots;
                let place = |all: &[Spot], p: Piece| all.iter().find(|s| s.label == if p == Piece::Home { tr("Home") } else { name(p) }).map(|s| s.r.cx()).unwrap();
                let before = spots(&st);
                st.held_piece = Some((Piece::Sound, screen(1080.0).monitor, 60.0));
                let now = spots(&st);
                let from_end = if rtl { place(&now, Piece::Sound) } else { w - place(&now, Piece::Sound) };
                assert!((from_end - 60.0).abs() < 0.6, "{rtl} {plates}: {from_end}");
                // The others stay, and its place is free.
                assert!((place(&now, Piece::Battery) - place(&before, Piece::Battery)).abs() < 0.01 && (place(&now, Piece::Home) - place(&before, Piece::Home)).abs() < 0.01);
                assert_eq!(before.len(), now.len());
                // On the other screens nobody holds it.
                st.held_piece = Some((Piece::Sound, screen(1080.0).monitor + 1, 60.0));
                assert_eq!(place(&spots(&st), Piece::Sound), place(&before, Piece::Sound));
            }
        });
    }
    #[test]
    fn signs_have_the_colour_somebody_chose() {
        paint(|easel| {
            let mut st = busy();
            let tones = |st: &State, own: bool| {
                let mut all = vec![];
                easel.draw(st, screen(1080.0), (200.0, 40.0), |ui| {
                    let (sh, c) = (ui.p.shared(), ui.c);
                    let f = Flow { ui: None, sh, c, x: 0.0, y: 0.0, h: 40.0, down: false, k: 1.0, air: 9.0, own, log: None };
                    all = [Piece::Home, Piece::Sound].iter().map(|p| tone(&f, st, *p) == c.text).collect();
                });
                all
            };
            assert_eq!(tones(&st, true), [true, true]);
            for colour in [Look::ACCENT, Look::EACH, "#8bd5ca"] {
                st.cfg.date.colour = colour.into();
                assert_eq!((tones(&st, true), tones(&st, false)), (vec![false, false], vec![true, true]), "{colour}: on the status bar they are like the others");
            }
        });
    }
    #[test]
    fn hiding_the_time_can_leave_the_date() {
        let mut st = busy();
        st.cfg.date.show(Symbol::Clock, false);
        assert!(order(&st).contains(&Piece::Clock));
        st.cfg.date.date = DateShows::Off;
        assert!(!order(&st).contains(&Piece::Clock));
    }
}
