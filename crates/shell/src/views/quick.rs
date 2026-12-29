//! Quick settings: what the status island grows into.
use super::bar::{battery_glyph, net_glyph, percent, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{hue, Color};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::power::Mode;
use std::rc::Rc;

const W: f32 = 416.0;
const PAD: f32 = 18.0;
const HEAD: f32 = 40.0;
const GAP: f32 = 8.0;
/// How loud and how bright it is.
const LEVEL: f32 = 48.0;
/// Four wide tiles, and below them eight small ones.
const TILE: f32 = 62.0;
const SMALL: f32 = 62.0;
/// Of the apps in the background so many are at hand on the main page. All of them have a page of their own.
const AT_HAND: usize = 8;
const COLS: usize = 5;
const APP: f32 = 86.0;
const ICON: f32 = 54.0;
/// A row of a list, and the head above it.
const ROW: f32 = 48.0;
const NAME: f32 = 30.0;
/// The field for a password below its network.
const ASK: f32 = 50.0;
const MAIN: What = What::Quick(Quick::Main);

fn tray(st: &State) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, i)| i.available()).map(|(i, _)| i).collect()
}

fn tray_label(st: &State, i: usize) -> String {
    let tip = &st.tray[i].tip;
    if tip.is_empty() {
        tr("App in the background").to_string()
    } else {
        tip.replace(['\r', '\n'], " ")
    }
}

pub(super) fn toggle_pin(key: String) -> Act {
    Act::Set(Rc::new(move |cfg| cfg.bar.toggle_tray_pin(&key)))
}

pub(super) fn tray_icon(ui: &mut Ui, i: usize, q: Rect) {
    let tip = tray_label(ui.st, i);
    let s = ui.spot(q, &tip, 12.0, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip);
    ui.picture(&IconRef::File(format!("tray:{i}")), q.center(16.0, 16.0));
}
/// One of them on their page: a click opens it, and the pin at its corner keeps it on the bar.
fn app(ui: &mut Ui, i: usize, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let (key, tip) = (st.tray[i].pin_key.clone(), tray_label(st, i));
    let q = rect(r.cx() - ICON / 2.0, r.y + 2.0, ICON, ICON);
    ui.plate(q, ROW_CORNER, c.card);
    ui.picture(&IconRef::File(format!("tray:{i}")), q.center(26.0, 26.0));
    let s = ui.spot(q, &tip, ROW_CORNER, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip.clone());
    // What it says after its name is for the tip.
    let name = st.tray[i].tip.lines().next().unwrap_or(&tip);
    ui.center(name, rect(r.x, q.bottom() + 5.0, r.w, 16.0), 11.0, 400, c.dim);
    let on = st.cfg.bar.tray_pins.contains(&key);
    let b = rect(q.right() - 17.0, q.y - 3.0, 22.0, 22.0);
    ui.p.circle(b.cx(), b.cy(), 11.0, if on { c.sign } else { c.solid.mix(c.text, 0.16) });
    ui.p.icon(g::PIN, b, 10.5, if on { c.on_sign } else { c.dim });
    ui.spot(b, &format!("{}: {tip}", tr("Show on the bar")), 11.0, toggle_pin(key)).role = Role::Toggle(on);
}
fn brightness(st: &State, ctx: Ctx) -> Option<&smooth_platform::power::Screen> {
    st.screens.iter().find(|s| s.monitor == ctx.monitor)
}

#[test]
fn brightness_never_controls_a_different_screen() {
    let mut st = State::new(Default::default(), Default::default());
    let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0, ..Default::default() };
    st.screens.push(smooth_platform::power::Screen { monitor: 2, level: 0.5 });
    assert!(brightness(&st, ctx).is_none());
    st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.3 });
    assert_eq!(brightness(&st, ctx).unwrap().level, 0.3);
}

pub fn size(st: &State, ctx: Ctx, q: Quick) -> (f32, f32) {
    let h = match q {
        Quick::Main => {
            let levels = 1.0 + brightness(st, ctx).is_some() as u8 as f32;
            PAD * 2.0 + HEAD + 14.0 + levels * (LEVEL + GAP) + 2.0 * (TILE + GAP) + 2.0 * (SMALL + GAP) - GAP + if tray(st).is_empty() { 0.0 } else { 10.0 + NAME + 50.0 }
        }
        Quick::Wifi | Quick::Bluetooth => 440.0,
        Quick::Tray => (PAD * 2.0 + 48.0 + tray(st).len().max(1).div_ceil(COLS) as f32 * APP + 24.0).min(520.0),
        Quick::Sound => (PAD * 2.0 + 48.0 + LEVEL + 14.0 + 28.0 + st.sound.devices.len() as f32 * ROW + 44.0 + session_height(st)).min(620.0),
        Quick::Power => PAD * 2.0 + 48.0 + if st.battery.is_some() { 76.0 } else { 0.0 } + if st.mode.is_some() { 28.0 + 40.0 + 12.0 } else { 0.0 } + NAME + st.plans.len() as f32 * ROW + 12.0 + 36.0,
    };
    (W, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui, q: Quick) {
    let a = ui.p.area().inset(PAD, PAD);
    match q {
        Quick::Main => main(ui, a),
        Quick::Tray => {
            let mut a = a;
            head(ui, &mut a, tr("In the background"), None, MAIN);
            let n = tray(ui.st).len();
            if n == 0 {
                ui.center(tr("No tray icons"), a, 13.0, 400, ui.c.dim);
            } else {
                ui.center(tr("The pin keeps an icon on the bar"), a.cut_bottom(18.0), 12.0, 400, ui.c.faint);
                a.cut_bottom(6.0);
                ui.out.body = Some((a, n.div_ceil(COLS) as f32 * APP));
            }
        }
        Quick::Wifi => wifi(ui, a),
        Quick::Bluetooth => bluetooth(ui, a),
        Quick::Sound => {
            let mut a = a;
            let st = ui.st;
            head(ui, &mut a, tr("Sound"), Some((!st.sound.muted, Act::Mute)), MAIN);
            loudness(ui, &mut a);
            a.cut_top(14.0 - GAP);
            ui.out.body = Some((a, 28.0 + st.sound.devices.len() as f32 * ROW + 44.0 + session_height(st)));
        }
        Quick::Power => power(ui, a),
    }
}

pub(super) fn head(ui: &mut Ui, a: &mut Rect, title: &str, switch: Option<(bool, Act)>, back: What) {
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.round(h.cut_left(36.0), g::BACK, tr("Back"), false, Act::Open(back));
    h.cut_left(12.0);
    if let Some((on, act)) = switch {
        ui.toggle(h.cut_right(50.0), 2.0, 16.0, on, title, act);
    }
    ui.text(title, h, 18.0, 700, ui.c.text);
}

/// A wide tile with a round sign, which has a colour while it is on. Where there is more to see a click leads there, and only
/// one on the sign switches, if `act` does.
#[allow(clippy::too_many_arguments)]
pub(super) fn wide(ui: &mut Ui, r: Rect, glyph: char, title: &str, sub: &str, on: bool, act: Act, more: Option<Act>) {
    let c = ui.c;
    ui.plate(r, ROW_CORNER, c.card);
    let mut a = r.inset(12.0, 0.0);
    let s = a.cut_left(38.0);
    let v = ui.turns(("wide", title), on);
    ui.p.circle(s.cx(), s.cy(), 19.0, c.track.mix(c.sign, v));
    ui.p.icon(glyph, s, 18.0, c.text.mix(c.on_sign, v));
    a.cut_left(11.0);
    let label = format!("{title}: {sub}");
    match more {
        Some(m) => {
            ui.spot(r, &label, ROW_CORNER, m);
            if !matches!(act, Act::None) {
                let s = ui.spot(s.center(38.0, 38.0), title, 19.0, act);
                (s.role, s.tip) = (Role::Toggle(on), Some(if on { tr("Switch off") } else { tr("Switch on") }.into()));
            }
            let b = rect(r.right() - 32.0, r.y, 32.0, r.h);
            ui.p.icon(g::RIGHT, b.offset(-3.0, 0.0), 10.5, c.dim);
            a.w = b.x - 2.0 - a.x;
        }
        None => ui.spot(r, &label, ROW_CORNER, act).role = Role::Toggle(on),
    }
    ui.text(title, rect(a.x, a.cy() - 18.0, a.w, 19.0), 14.0, 600, c.text);
    ui.text(sub, rect(a.x, a.cy() + 1.0, a.w, 16.0), 12.0, 400, c.dim);
}

/// A small tile with its sign above its name.
fn small(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<bool>, act: Act) {
    let c = ui.c;
    // The last words go when there is no room for all.
    let mut words = label;
    while ui.p.measure(words, 11.0, 600) > r.w - 8.0 {
        let Some((most, _)) = words.rsplit_once(' ') else { break };
        words = most;
    }
    ui.plate(r, ROW_CORNER, c.card);
    let q = rect(r.cx() - 15.0, r.y + 8.0, 30.0, 30.0);
    let lit = on == Some(true);
    let v = ui.turns(("small", glyph), lit);
    ui.p.circle(q.cx(), q.cy(), 15.0 * (0.6 + 0.4 * v), c.sign.alpha(c.sign.a * v));
    ui.p.icon(glyph, q, 16.5, c.text.mix(c.on_sign, v));
    ui.center(words, rect(r.x + 3.0, r.bottom() - 22.0, r.w - 6.0, 16.0), 11.0, 600, c.text);
    let s = ui.spot(r, label, ROW_CORNER, act);
    s.tip = (words != label).then(|| label.into());
    if let Some(v) = on {
        s.role = Role::Toggle(v);
    }
}

pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => tr("Efficiency"),
        Mode::Balanced => tr("Balanced"),
        Mode::Performance => tr("Performance"),
    }
}

/// How loud everything is.
fn loudness(ui: &mut Ui, a: &mut Rect) {
    let st = ui.st;
    ui.slider(a.cut_top(LEVEL), if st.sound.muted { 0.0 } else { st.sound.volume }, Some(volume_glyph(st)), tr("Volume"), Slide::Volume);
    a.cut_top(GAP);
}
/// Every part of the main page has the colour of the page it leads to.
fn own(st: &State, q: Quick) -> Color {
    super::own_hue(st, &What::Quick(q))
}
fn main(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let top = a.cut_top(HEAD);
    a.cut_top(14.0);
    let top = ui.rounds(
        top,
        &[
            (g::SETTINGS, tr("Settings"), Some(Act::Open(What::Settings(Page::General)))),
            (g::LOCK, tr("Lock"), Some(Act::Session(Session::Lock))),
            (g::POWER, tr("Power"), Some(Act::Open(What::Menu(Menu::Power)))),
        ],
    );
    // Below the name of the panel, what is worth to know at this moment.
    let said = if let Some(b) = &st.battery {
        let left = b.minutes.map(|m| format!(" · {}", smooth_core::i18n::span(m as i64 * 60))).unwrap_or_default();
        Some((battery_glyph(b), c.dim, smooth_core::i18n::percent(b.percent) + &left))
    } else {
        st.in_use.microphone.first().map(|m| (g::MIC, c.warn, tr("{} is listening").replace("{}", &st.app_name(m))))
    };
    let mut name = rect(top.x + 2.0, top.y, top.w - 2.0, top.h);
    if let Some((glyph, col, words)) = said {
        let mut line = name.cut_bottom(17.0);
        ui.p.icon(glyph, line.cut_left(18.0), 14.0, col);
        line.cut_left(5.0);
        ui.text(&words, line, 12.0, 400, c.dim);
    }
    ui.text(tr("Quick settings"), name, 18.0, 700, c.text);

    loudness(ui, &mut a);
    if let Some(s) = brightness(st, ui.ctx) {
        ui.slider(a.cut_top(LEVEL), s.level, Some(g::SUN), tr("Brightness"), Slide::Brightness(s.monitor));
        a.cut_top(GAP);
    }
    let mut tiles = vec![];
    for _ in 0..2 {
        tiles.extend(a.cut_top(TILE).columns(2, GAP));
        a.cut_top(GAP);
    }
    let n = &st.net;
    let name = if n.name.is_empty() { tr("Not connected") } else { &n.name };
    match n.wifi {
        Some(on) if n.wireless || n.name.is_empty() => {
            wide(ui, tiles[0], if on { net_glyph(st) } else { g::WIFI[0] }, "Wi-Fi", if on { name } else { tr("Off") }, on, Act::Wifi(!on), Some(Act::Open(What::Quick(Quick::Wifi))))
        }
        w => wide(
            ui,
            tiles[0],
            net_glyph(st),
            tr("Network"),
            name,
            n.online,
            if w.is_some() { Act::Open(What::Quick(Quick::Wifi)) } else { Act::Url("ms-settings:network".into()) },
            w.map(|_| Act::Open(What::Quick(Quick::Wifi))),
        ),
    }
    let bt = n.bluetooth.unwrap_or(false);
    let sub = match n.devices.iter().find(|d| d.connected) {
        _ if n.bluetooth.is_none() => tr("Not available"),
        _ if !bt => tr("Off"),
        Some(d) => &d.name,
        None => tr("On"),
    };
    ui.dyed(own(st, Quick::Bluetooth), |ui| wide(ui, tiles[1], g::BLUETOOTH, "Bluetooth", sub, bt, Act::Bluetooth(!bt), n.bluetooth.map(|_| Act::Open(What::Quick(Quick::Bluetooth)))));
    let out = st.sound.devices.iter().find(|d| d.id == st.sound.device);
    let glyph = if out.is_some_and(|d| d.headphones) { g::HEADPHONES } else { g::SPEAKER };
    let heard = !st.sound.muted && out.is_some();
    ui.dyed(own(st, Quick::Sound), |ui| wide(ui, tiles[2], glyph, tr("Sound"), out.map_or(tr("No output"), |d| &d.name), heard, Act::None, Some(Act::Open(What::Quick(Quick::Sound)))));
    let plan = st.mode.map(mode_name).or(st.plans.iter().find(|p| p.active).map(|p| p.name.as_str())).unwrap_or("");
    let saver = st.battery.is_some_and(|b| b.saver) || st.mode == Some(Mode::Efficiency);
    ui.dyed(own(st, Quick::Power), |ui| wide(ui, tiles[3], if saver { g::LEAF } else { g::SPEED }, tr("Power"), plan, saver, Act::None, Some(Act::Open(What::Quick(Quick::Power)))));

    let focus = st.timer.as_ref().is_some_and(|t| t.focus);
    let dark = c.dark;
    let buttons: [(char, &str, Option<bool>, Act); 8] = [
        (g::BELL, tr("Quiet"), Some(st.cfg.alerts.do_not_disturb), Act::Set(Rc::new(|c| c.alerts.do_not_disturb ^= true))),
        (g::FOCUS, tr("Focus"), Some(focus), if focus { Act::TimerStop } else { Act::Focus }),
        (
            g::BRUSH,
            if dark { tr("Dark") } else { tr("Light") },
            None,
            Act::Set(Rc::new(move |c| c.look.theme = if dark { smooth_core::config::Theme::Light } else { smooth_core::config::Theme::Dark })),
        ),
        (g::PICTURE, tr("Screenshot"), None, Act::Url("ms-screenclip:".into())),
        (g::PICKER, tr("Colour picker"), None, Act::ColorPicker),
        (g::NIGHT, tr("Night light"), None, Act::Url("ms-settings:nightlight".into())),
        (g::CAST, tr("Cast"), None, Act::Url("ms-settings-connectabledevices:devicediscovery".into())),
        (g::ACCESS, tr("Accessibility"), None, Act::Url("ms-settings:easeofaccess".into())),
    ];
    for four in buttons.chunks(4) {
        for ((glyph, label, on, act), r) in four.iter().zip(a.cut_top(SMALL).columns(4, GAP)) {
            ui.dyed(if *glyph == g::FOCUS { hue::AMBER } else { hue::SKY }, |ui| small(ui, r, *glyph, label, *on, act.clone()));
        }
        a.cut_top(GAP);
    }

    let icons = tray(st);
    if !icons.is_empty() {
        let title = tr("In the background");
        a.cut_top(10.0 - GAP);
        ui.text(title, a.cut_top(NAME).inset(4.0, 0.0), 13.0, 600, c.dim);
        let r = a.cut_top(50.0);
        ui.plate(r, ROW_CORNER, c.card);
        let more = rect(r.right() - 41.0, r.cy() - 17.0, 34.0, 34.0);
        let (left, all) = (icons.len().saturating_sub(AT_HAND), Act::Open(What::Quick(Quick::Tray)));
        ui.p.circle(more.cx(), more.cy(), 17.0, c.track);
        match left {
            0 => ui.p.icon(g::RIGHT, more, 11.0, c.text),
            n => ui.center(&format!("+{n}"), more, 13.0, 600, c.text),
        }
        ui.spot(more, &format!("{title}: {}", tr("more")), 17.0, all);
        for (i, q) in icons.iter().zip(rect(r.x + 8.0, r.y, more.x - r.x - 14.0, r.h).columns(AT_HAND, 0.0)) {
            tray_icon(ui, *i, q.center(34.0, 34.0));
        }
    }
}

fn wifi(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.wifi.unwrap_or(false);
    head(ui, &mut a, "Wi-Fi", st.net.wifi.map(|on| (on, Act::Wifi(!on))), MAIN);
    let mut foot = a.cut_bottom(36.0);
    if on {
        // As wide in both of its states, so that nothing moves when it changes.
        let refresh = foot.cut_left((ui.p.measure(tr("Refresh"), 13.0, 600) + 34.0).max(ui.p.measure(tr("Refreshing…"), 13.0, 600) + 18.0).max(132.0));
        foot.cut_left(8.0);
        if st.net.scanning {
            ui.button(refresh, None, tr("Refreshing…"), Kind::Quiet, Act::None).glow = None;
        } else {
            ui.button(refresh, Some(g::REFRESH), tr("Refresh"), Kind::Normal, Act::RefreshWifi);
        }
    }
    ui.button(foot, None, tr("Network settings"), Kind::Normal, Act::Url("ms-settings:network-wifi".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), "");
    } else if st.net.blocked {
        ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::PLACE, tr("Windows hides the network list"), tr("Allow location access for desktop apps"));
        ui.button(rect(a.cx() - 90.0, a.bottom() - 110.0, 180.0, 34.0), None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-location".into()));
    } else if st.net.networks.is_empty() {
        ui.empty(a, g::WIFI[4], tr("Looking for networks…"), "");
    } else {
        let ask = st.wifi_ask.is_some() as u8 as f32 * ASK;
        ui.out.body = Some((a, st.net.networks.len() as f32 * ROW + ask));
    }
}

fn bluetooth(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.bluetooth.unwrap_or(false);
    head(ui, &mut a, "Bluetooth", st.net.bluetooth.map(|on| (on, Act::Bluetooth(!on))), MAIN);
    let foot = a.cut_bottom(36.0);
    ui.button(foot, Some(g::ADD), tr("Devices"), Kind::Normal, Act::Url("ms-settings:bluetooth".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::BLUETOOTH, tr("Bluetooth is off"), "");
    } else if st.net.devices.is_empty() {
        ui.empty(a, g::BLUETOOTH, tr("No paired devices"), "");
    } else {
        ui.out.body = Some((a, st.net.devices.len() as f32 * ROW));
    }
}

fn power(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Power"), None, MAIN);
    if let Some(b) = &st.battery {
        let mut r = a.cut_top(64.0);
        a.cut_top(12.0);
        ui.card(r);
        r = r.inset(16.0, 0.0);
        let ring = r.cut_left(46.0);
        let col = if b.percent <= 15 && !b.plugged { c.bad } else { c.good };
        ui.p.ring(ring.cx(), ring.cy(), 19.0, 6.5, b.percent as f32 / 100.0, col, c.track);
        r.cut_left(14.0);
        ui.text(&smooth_core::i18n::percent(b.percent), rect(r.x, r.cy() - 22.0, r.w, 23.0), 18.0, 700, c.text);
        let sub = if b.charging {
            tr("Charging").to_string()
        } else if b.plugged {
            tr("Plugged in").to_string()
        } else {
            b.minutes.map_or(tr("On battery").to_string(), |m| tr("{} left").replace("{}", &smooth_core::i18n::span(m as i64 * 60)))
        };
        ui.text(&sub, rect(r.x, r.cy() + 2.0, r.w, 18.0), 13.0, 400, c.dim);
    }
    if let Some(m) = st.mode {
        ui.text(tr("Mode"), a.cut_top(28.0).inset(4.0, 0.0), 13.0, 600, c.dim);
        let items: Vec<_> = [Mode::Efficiency, Mode::Balanced, Mode::Performance].into_iter().map(|x| (mode_name(x).to_string(), x == m, Act::Mode(x))).collect();
        ui.segments(a.cut_top(40.0), &items);
        a.cut_top(12.0);
    }
    ui.text(tr("Plan"), a.cut_top(NAME).inset(4.0, 0.0), 13.0, 600, c.dim);
    ui.rows(a, st.plans.len(), ROW, 16.0);
    for p in &st.plans {
        choice(ui, a.cut_top(ROW), &p.name, p.active, Act::Plan(p.id));
    }
    a.cut_top(12.0);
    ui.button(a.cut_top(36.0), None, tr("Power settings"), Kind::Normal, Act::Url("ms-settings:powersleep".into()));
}

/// A row to choose, on the card of all of them.
pub(super) fn choice(ui: &mut Ui, r: Rect, label: &str, on: bool, act: Act) {
    let mut a = r.inset(16.0, 0.0);
    let t = a.cut_right(20.0);
    ui.picked(label, t, on);
    a.cut_right(8.0);
    ui.text(label, a, 13.0, if on { 600 } else { 400 }, ui.c.text);
    ui.spot(r.inset(4.0, 4.0), label, ROW_CORNER, act).role = Role::Radio(on);
}

pub fn body(ui: &mut Ui, q: Quick) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    match q {
        Quick::Tray => {
            for row in tray(st).chunks(COLS) {
                for (i, r) in row.iter().zip(a.cut_top(APP).columns(COLS, 6.0)) {
                    app(ui, *i, r);
                }
            }
        }
        Quick::Wifi => {
            // The field for the password makes room below its network.
            ui.card(rect(a.x, a.y, a.w, st.net.networks.len() as f32 * ROW + st.wifi_ask.is_some() as u8 as f32 * ASK));
            for (i, w) in st.net.networks.iter().enumerate() {
                let r = a.cut_top(ROW);
                if i > 0 {
                    ui.p.fill(rect(r.x + 46.0, r.y - 0.5, r.w - 62.0, 1.0), 0.0, c.line);
                }
                let ask = w.secure && !w.known;
                ui.spot(r.inset(4.0, 4.0), &w.ssid, ROW_CORNER, if w.connected { Act::Disconnect } else { Act::Connect(w.ssid.clone(), ask) }).role = Role::Radio(w.connected);
                let mut r = r.inset(16.0, 0.0);
                ui.p.icon(g::WIFI[(w.signal as usize / 25).clamp(1, 4)], r.cut_left(20.0), 17.0, if w.connected { c.accent } else { c.text });
                r.cut_left(10.0);
                let end = r.cut_right(20.0);
                ui.picked(&w.ssid, end, w.connected);
                if !w.connected && w.secure {
                    ui.p.icon(g::LOCK, end, 11.0, c.faint);
                }
                if w.connected {
                    ui.text(&w.ssid, rect(r.x, r.y + 5.0, r.w, 20.0), 13.0, 600, c.text);
                    ui.text(tr("Connected"), rect(r.x, r.y + 24.0, r.w, 16.0), 12.0, 400, c.dim);
                } else if st.net.failed.as_deref() == Some(&w.ssid) {
                    ui.text(&w.ssid, rect(r.x, r.y + 5.0, r.w, 20.0), 13.0, 400, c.text);
                    ui.text(tr("Could not connect"), rect(r.x, r.y + 24.0, r.w, 16.0), 12.0, 400, c.warn);
                } else {
                    ui.text(&w.ssid, r, 13.0, 400, c.text);
                }
                if st.wifi_ask.as_deref() == Some(&w.ssid) {
                    let f = a.cut_top(ASK);
                    let mut f = rect(f.x + 12.0, f.y, f.w - 24.0, 38.0);
                    ui.button(f.cut_right((ui.p.measure(tr("Connect"), 13.0, 600) + 28.0).max(90.0)), None, tr("Connect"), Kind::Primary, Act::Submit(Field::WifiPassword));
                    f.cut_right(8.0);
                    ui.field(f, Field::WifiPassword, tr("Password"), Some(g::KEY), 13.0);
                }
            }
        }
        Quick::Bluetooth => {
            ui.rows(a, st.net.devices.len(), ROW, 46.0);
            for d in &st.net.devices {
                let mut r = a.cut_top(ROW).inset(16.0, 0.0);
                ui.p.icon(g::BLUETOOTH, r.cut_left(20.0), 15.0, if d.connected { c.accent } else { c.dim });
                r.cut_left(10.0);
                if let Some(b) = d.battery {
                    ui.right(&smooth_core::i18n::percent(b), r.cut_right(44.0), 13.0, 600, c.dim);
                }
                ui.text(&d.name, rect(r.x, r.y + 5.0, r.w, 20.0), 13.0, 600, c.text);
                ui.text(if d.connected { tr("Connected") } else { tr("Paired") }, rect(r.x, r.y + 24.0, r.w, 16.0), 12.0, 400, c.dim);
            }
        }
        Quick::Sound => {
            ui.text(tr("Play through"), a.cut_top(28.0).inset(4.0, 0.0), 13.0, 600, c.dim);
            ui.rows(a, st.sound.devices.len(), ROW, 16.0);
            for d in &st.sound.devices {
                choice(ui, a.cut_top(ROW), &d.name, d.id == st.sound.device, Act::Output(d.id.clone()));
            }
            a.cut_top(12.0);
            ui.text(tr("Apps"), a.cut_top(28.0).inset(4.0, 0.0), 13.0, 600, c.dim);
            a.cut_top(4.0);
            sessions(ui, a);
        }
        _ => {}
    }
}

const APP_ROW: f32 = 62.0;
fn session_height(st: &State) -> f32 {
    st.sound.sessions.len().max(1) as f32 * APP_ROW
}

fn sessions(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.sound.sessions.is_empty() {
        ui.text(tr("Nothing is playing"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.faint);
    }
    ui.rows(a, st.sound.sessions.len(), APP_ROW, 58.0);
    for s in &st.sound.sessions {
        let mut r = a.cut_top(APP_ROW).inset(14.0, 7.0);
        let name = if s.exe.is_empty() { tr("System sounds").to_string() } else { st.app_name(&s.exe) };
        let i = r.cut_left(32.0).center(30.0, 30.0);
        if s.exe.is_empty() {
            ui.p.icon(g::SPEAKER, i, 18.0, c.dim);
        } else {
            ui.picture(&IconRef::App(s.exe.clone()), i);
        }
        ui.spot(i, &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), 8.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
        r.cut_left(12.0);
        let mut top = r.cut_top(26.0);
        ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, top.cut_right(64.0), 12.0, 400, c.dim);
        ui.text(&name, top, 13.0, 600, c.text);
        let line = r.cut_top(18.0);
        let v = if s.muted { 0.0 } else { s.volume };
        let b = rect(line.x, line.cy() - 4.0, line.w, 8.0);
        ui.p.fill(b, 4.0, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { b.h } else { 0.0 }), b.h), 4.0, c.text);
        let s = ui.spot(line, &name, 0.0, Act::Slide(Slide::App(s.exe.clone())));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_of_the_background_grows_with_its_apps() {
        let mut st = State::new(Default::default(), Default::default());
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0, ..Default::default() };
        let high = |st: &State, q| size(st, ctx, q).1;
        let (page, main) = (high(&st, Quick::Tray), high(&st, Quick::Main));
        let icon = || {
            let mut i = smooth_platform::tray::Icon::default();
            i.image = Some(std::sync::Arc::new(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![0; 4] }));
            i
        };
        st.tray = (0..COLS).map(|_| icon()).collect();
        assert_eq!(high(&st, Quick::Tray), page, "one row");
        assert!(high(&st, Quick::Main) > main, "they are at hand there");
        let main = high(&st, Quick::Main);
        st.tray.extend((0..COLS).map(|_| icon()));
        assert_eq!((high(&st, Quick::Tray), high(&st, Quick::Main)), (page + APP, main), "the main page does not grow with them");
    }
}
