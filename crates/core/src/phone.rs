//! What a phone and this computer tell each other through the app KDE Connect: lines of JSON, one for each thing.
//!
//! The app is free software of the KDE community, <https://kdeconnect.kde.org>. This is our own reading of its language.
use crate::mime::{clean, turns};
use crate::texts::Text;
use serde_json::{json, Map, Value};
use std::ops::RangeInclusive;

/// The version of the language that we speak. With older ones somebody in between could pass for the phone.
pub const VERSION: i64 = 8;
/// Everybody listens at the first of these ports. The others are there for when it is taken.
pub const PORTS: RangeInclusive<u16> = 1716..=1764;
/// Where files are handed over.
pub const FILE_PORTS: RangeInclusive<u16> = 1739..=1764;

const IDENTITY: &str = "kdeconnect.identity";
const PAIR: &str = "kdeconnect.pair";
const NOTE: &str = "kdeconnect.notification";
/// What we can do something with.
const HEARD: &[&str] = &[
    "kdeconnect.battery",
    "kdeconnect.clipboard",
    "kdeconnect.connectivity_report",
    "kdeconnect.contacts.response_uids_timestamps",
    "kdeconnect.contacts.response_vcards",
    NOTE,
    "kdeconnect.ping",
    "kdeconnect.share.request",
    "kdeconnect.sms.messages",
    "kdeconnect.telephony",
];
/// What may come from us.
const SAID: &[&str] = &[
    "kdeconnect.clipboard",
    "kdeconnect.contacts.request_all_uids_timestamps",
    "kdeconnect.contacts.request_vcards_by_uid",
    "kdeconnect.findmyphone.request",
    "kdeconnect.notification.action",
    "kdeconnect.notification.reply",
    "kdeconnect.notification.request",
    "kdeconnect.share.request",
    "kdeconnect.sms.request",
    "kdeconnect.sms.request_conversation",
    "kdeconnect.sms.request_conversations",
    "kdeconnect.telephony.request_mute",
];

/// One of the lines.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Packet {
    /// `kdeconnect.battery`, for example.
    pub kind: String,
    pub body: Map<String, Value>,
    /// Something larger that waits beside it.
    pub load: Option<Load>,
}
/// So many bytes, if that is known, to be had at this port of whoever wrote the line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Load {
    pub size: Option<u64>,
    pub port: u16,
}
impl Packet {
    pub fn new(kind: &str, body: Value) -> Packet {
        let Value::Object(body) = body else { return Packet { kind: kind.into(), ..Default::default() } };
        Packet { kind: kind.into(), body, load: None }
    }
    pub fn read(line: &[u8]) -> Option<Packet> {
        let Value::Object(mut v) = serde_json::from_slice(line).ok()? else { return None };
        let kind = v.get("type")?.as_str().filter(|k| !k.is_empty())?.to_string();
        let port = v.get("payloadTransferInfo").and_then(|t| number(t.get("port")?)).and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 1023);
        let size = v.get("payloadSize").and_then(number).and_then(|n| u64::try_from(n).ok());
        let body = v.remove("body").and_then(|b| if let Value::Object(b) = b { Some(b) } else { None }).unwrap_or_default();
        Some(Packet { kind, body, load: port.map(|port| Load { size, port }) })
    }
    /// The way it is sent, at this moment in milliseconds since 1970.
    pub fn line(&self, now: i64) -> Vec<u8> {
        let mut v = json!({ "id": now, "type": self.kind, "body": self.body });
        if let Some(l) = self.load {
            v["payloadSize"] = l.size.map_or(json!(-1), |n| json!(n));
            v["payloadTransferInfo"] = json!({ "port": l.port });
        }
        let mut out = v.to_string().into_bytes();
        out.push(b'\n');
        out
    }
    pub fn text(&self, name: &str) -> String {
        self.body.get(name).map(text).unwrap_or_default()
    }
    pub fn number(&self, name: &str) -> Option<i64> {
        self.body.get(name).and_then(number)
    }
    pub fn yes(&self, name: &str) -> bool {
        self.body.get(name).is_some_and(yes)
    }
    pub fn list(&self, name: &str) -> &[Value] {
        self.body.get(name).and_then(Value::as_array).map_or(&[], Vec::as_slice)
    }
}
/// Phones write numbers as text too, and the other way round.
pub(crate) fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}
pub(crate) fn number(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}
fn yes(v: &Value) -> bool {
    v.as_bool().unwrap_or_else(|| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case("true")))
}

/// What somebody at the other end is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Phone,
    Tablet,
    Computer,
    Television,
}
impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Phone => "phone",
            Kind::Tablet => "tablet",
            Kind::Computer => "desktop",
            Kind::Television => "tv",
        }
    }
    pub fn of(name: &str) -> Kind {
        match name {
            "tablet" => Kind::Tablet,
            "desktop" | "laptop" => Kind::Computer,
            "tv" => Kind::Television,
            _ => Kind::Phone,
        }
    }
}
/// Somebody who speaks this language, by their own account.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub version: i64,
    /// The kinds of lines that it can do something with, and those that may come from it.
    pub hears: Vec<String>,
    pub tells: Vec<String>,
    /// Where it can be reached, if it says so.
    pub port: Option<u16>,
    /// Whom it believes to speak to, and in which version.
    pub to: Option<(String, i64)>,
}
impl Device {
    /// This computer.
    pub fn this(id: &str, name: &str) -> Device {
        let name = device_name(name);
        Device {
            id: id.into(),
            name: if name.is_empty() { crate::APP.into() } else { name },
            kind: Kind::Computer,
            version: VERSION,
            hears: HEARD.iter().map(|k| k.to_string()).collect(),
            tells: SAID.iter().map(|k| k.to_string()).collect(),
            port: None,
            to: None,
        }
    }
    pub fn read(p: &Packet) -> Option<Device> {
        let (id, name) = (p.text("deviceId"), device_name(&p.text("deviceName")));
        if p.kind != IDENTITY || !is_id(&id) || name.is_empty() {
            return None;
        }
        let to = p.body.get("targetDeviceId").map(|t| (text(t), p.number("targetProtocolVersion").unwrap_or(0)));
        Some(Device {
            id,
            name,
            kind: Kind::of(&p.text("deviceType")),
            version: p.number("protocolVersion").unwrap_or(0),
            hears: p.list("incomingCapabilities").iter().map(text).collect(),
            tells: p.list("outgoingCapabilities").iter().map(text).collect(),
            port: p.number("tcpPort").and_then(|n| u16::try_from(n).ok()).filter(|n| PORTS.contains(n)),
            to,
        })
    }
    /// How it introduces itself.
    pub fn card(&self) -> Packet {
        let mut p = Packet::new(
            IDENTITY,
            json!({
                "deviceId": self.id,
                "deviceName": self.name,
                "deviceType": self.kind.name(),
                "protocolVersion": self.version,
                "incomingCapabilities": self.hears,
                "outgoingCapabilities": self.tells,
            }),
        );
        if let Some(port) = self.port {
            p.body.insert("tcpPort".into(), port.into());
        }
        if let Some((id, version)) = &self.to {
            p.body.insert("targetDeviceId".into(), id.as_str().into());
            p.body.insert("targetProtocolVersion".into(), (*version).into());
        }
        p
    }
    pub fn hears(&self, kind: &str) -> bool {
        self.hears.iter().any(|k| k == kind)
    }
    /// Whether it passes on its notifications. The app on an iPhone cannot.
    pub fn tells_notes(&self) -> bool {
        self.tells.is_empty() || self.tells.iter().any(|k| k == NOTE)
    }
}
/// Whether this can be the number of a device.
pub fn is_id(s: &str) -> bool {
    (32..=38).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}
/// The name of a device the way all of them write it: up to 32 characters, and some are left out.
pub fn device_name(s: &str) -> String {
    let s: String = clean(s).chars().filter(|c| !"\"',;:.!?()[]<>".contains(*c)).take(32).collect();
    s.trim().into()
}

/// What two devices say about trusting each other: that they want to, and since which second, or that they do not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trust {
    Yes(Option<i64>),
    No,
}
impl Trust {
    pub fn read(p: &Packet) -> Option<Trust> {
        (p.kind == PAIR).then(|| if p.yes("pair") { Trust::Yes(p.number("timestamp")) } else { Trust::No })
    }
    pub fn packet(self) -> Packet {
        match self {
            Trust::Yes(Some(at)) => Packet::new(PAIR, json!({ "pair": true, "timestamp": at })),
            Trust::Yes(None) => Packet::new(PAIR, json!({ "pair": true })),
            Trust::No => Packet::new(PAIR, json!({ "pair": false })),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Battery {
    /// 0–100.
    pub percent: u8,
    pub charging: bool,
}
/// The mobile network.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Signal {
    /// `5G`, `4G` …; empty if there is none.
    pub net: String,
    /// 0–4.
    pub bars: u8,
}
/// A notification on the phone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    pub id: String,
    pub app: String,
    pub title: String,
    pub body: String,
    /// When it came, in seconds since 1970, if the phone says so.
    pub at: Option<i64>,
    /// It can be put away.
    pub clear: bool,
    /// It has been there before, or has only changed a little.
    pub quiet: bool,
    /// What the phone calls the answer to it, if there can be one.
    pub reply: Option<String>,
    pub actions: Vec<String>,
    /// The name of the picture that may wait beside it.
    pub picture: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Rings,
    Talks,
    Missed,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub stage: Stage,
    /// Empty if the phone does not know them.
    pub name: String,
    /// Empty if it is hidden.
    pub number: String,
}
/// A file that the phone hands over.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct File {
    /// Fit to be the name of a file here.
    pub name: String,
    /// When it was last changed, in seconds since 1970.
    pub at: Option<i64>,
}

/// What a line from the phone means.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Battery(Battery),
    Signal(Signal),
    Note(Note),
    NoteGone(String),
    Call(Call),
    CallOver,
    Texts(Vec<Text>),
    /// The numbers of the entries in its address book.
    People(Vec<String>),
    /// Some of these entries.
    Cards(Vec<String>),
    /// This was copied there, to be pasted here.
    Clip(String),
    File(File),
    Words(String),
    Link(String),
    /// Somebody wanted to see whether it works.
    Hello(String),
}
impl Said {
    pub fn of(p: &Packet) -> Option<Said> {
        Some(match p.kind.as_str() {
            "kdeconnect.battery" => Said::Battery(Battery { percent: p.number("currentCharge").filter(|n| (0..=100).contains(n))? as u8, charging: p.yes("isCharging") }),
            "kdeconnect.connectivity_report" => Said::Signal(signal(p)),
            NOTE => note(p)?,
            "kdeconnect.telephony" => call(p)?,
            "kdeconnect.sms.messages" => Said::Texts(p.list("messages").iter().filter_map(Text::read).collect()),
            "kdeconnect.contacts.response_uids_timestamps" => Said::People(p.list("uids").iter().map(text).filter(|u| !u.is_empty()).collect()),
            "kdeconnect.contacts.response_vcards" => Said::Cards(p.list("uids").iter().map(|u| p.text(&text(u))).filter(|c| !c.is_empty()).collect()),
            "kdeconnect.clipboard" => Said::Clip(Some(p.text("content")).filter(|t| !t.is_empty())?),
            "kdeconnect.share.request" => share(p)?,
            "kdeconnect.ping" => Said::Hello(clean(&p.text("message"))),
            _ => return None,
        })
    }
}
fn signal(p: &Packet) -> Signal {
    // With two cards the better one counts.
    let cards = p.body.get("signalStrengths").and_then(Value::as_object);
    let each = cards.into_iter().flat_map(|c| c.values()).map(|c| {
        let net = c.get("networkType").map(text).unwrap_or_default();
        let bars = c.get("signalStrength").and_then(number).unwrap_or(0).clamp(0, 4) as u8;
        let net = match net.as_str() {
            "LTE" => "4G",
            "HSPA" | "UMTS" | "CDMA2000" => "3G",
            "GSM" | "GPRS" | "EDGE" | "CDMA" | "iDEN" => "2G",
            "5G" => "5G",
            _ => "",
        };
        Signal { net: net.into(), bars }
    });
    each.max_by_key(|s| (s.bars, !s.net.is_empty())).unwrap_or_default()
}
/// Only the end of it is shown, and nobody writes this much.
const LONG: usize = 2000;
fn cut(s: &str) -> String {
    s.chars().filter(|c| !turns(*c) && (!c.is_control() || *c == '\n')).take(LONG).collect::<String>().trim().into()
}
fn note(p: &Packet) -> Option<Said> {
    let id = p.text("id");
    if p.yes("isCancel") {
        // Older phones put the name of their app in front of it.
        return Some(Said::NoteGone(id.strip_prefix("org.kde.kdeconnect_tp::").map_or(id.clone(), Into::into)));
    }
    if id.is_empty() {
        return None;
    }
    let (app, mut title, mut body) = (clean(&p.text("appName")), clean(&p.text("title")), cut(&p.text("text")));
    let said: Vec<_> = p
        .list("conversation")
        .iter()
        .map(|m| (m.get("sender").map(|s| clean(&text(s))).unwrap_or_default(), m.get("content").map(|c| cut(&text(c))).unwrap_or_default()))
        .filter(|m| !m.1.is_empty())
        .collect();
    if let Some((_, last)) = said.last() {
        let group = clean(&p.text("groupName"));
        if !group.is_empty() {
            // Who is speaking is only worth telling where there are several.
            let from = said.len().saturating_sub(4);
            body = said[from..].iter().map(|(who, what)| if who.is_empty() { what.clone() } else { format!("{who}: {what}") }).collect::<Vec<_>>().join("\n");
            title = group;
        } else if body.is_empty() {
            body = last.clone();
        }
    }
    if title.is_empty() && body.is_empty() {
        body = cut(&p.text("ticker"));
    }
    if title.is_empty() && body.is_empty() {
        return None;
    }
    let actions = p.list("actions").iter().map(|a| clean(&text(a))).filter(|a| !a.is_empty()).take(4).collect();
    Some(Said::Note(Note {
        id,
        app,
        title,
        body,
        at: p.number("time").filter(|t| *t > 0).map(|t| t / 1000),
        clear: p.yes("isClearable"),
        quiet: p.yes("silent"),
        reply: Some(p.text("requestReplyId")).filter(|r| !r.is_empty()),
        actions,
        picture: p.text("payloadHash"),
    }))
}
fn call(p: &Packet) -> Option<Said> {
    if p.yes("isCancel") {
        return Some(Said::CallOver);
    }
    let stage = match p.text("event").as_str() {
        "ringing" => Stage::Rings,
        "talking" => Stage::Talks,
        "missedCall" => Stage::Missed,
        _ => return None,
    };
    let (name, number) = (clean(&p.text("contactName")), clean(&p.text("phoneNumber")));
    // It says the number twice when it does not know them.
    let name = if crate::texts::same(&name, &number) { String::new() } else { name };
    Some(Said::Call(Call { stage, name, number }))
}
fn share(p: &Packet) -> Option<Said> {
    let some = |name| Some(p.text(name)).filter(|t| !t.trim().is_empty());
    if p.load.is_some() || p.body.contains_key("filename") {
        return Some(Said::File(File { name: file_name(&p.text("filename")), at: p.number("lastModified").filter(|t| *t > 0).map(|t| t / 1000) }));
    }
    some("url").filter(|u| is_link(u)).map(Said::Link).or_else(|| some("text").map(Said::Words))
}
/// A page of the web, and nothing that would start a program.
pub fn is_link(s: &str) -> bool {
    let s = s.trim();
    let of = |scheme: &str| s.get(..scheme.len()).is_some_and(|h| h.eq_ignore_ascii_case(scheme)) && s.len() > scheme.len();
    (of("https://") || of("http://")) && s.len() < 4000 && !s.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>'))
}
/// What a file of this name can be called here, without a way into another folder.
pub fn file_name(s: &str) -> String {
    let s = s.rsplit(['/', '\\']).next().unwrap_or("");
    let s: String = s.chars().filter(|c| !turns(*c) && !c.is_control()).map(|c| if "<>:\"|?*".contains(c) { '_' } else { c }).collect();
    let s = s.trim_start().trim_end_matches([' ', '.']);
    // Windows keeps these for itself, whatever comes after the dot.
    let stem = s.split('.').next().unwrap_or("").trim().to_ascii_lowercase();
    let kept = matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
        || ["com", "lpt"].iter().any(|k| stem.strip_prefix(k).is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| c.is_ascii_digit() || "¹²³".contains(c))));
    if s.is_empty() {
        return "file".into();
    }
    let s = if kept { format!("_{s}") } else { s.into() };
    shorten(&s, 150)
}
/// Not longer than this, and with its ending.
fn shorten(name: &str, most: usize) -> String {
    let n = name.chars().count();
    if n <= most {
        return name.into();
    }
    let end = name.rfind('.').map(|i| &name[i..]).filter(|e| e.chars().count() <= 12).unwrap_or("");
    let stem: String = name.chars().take(most - end.chars().count()).collect();
    format!("{}{end}", stem.trim_end_matches([' ', '.']))
}
/// The same name with a number, for when there is a file of this name already.
pub fn another(name: &str, n: usize) -> String {
    match name.rfind('.').filter(|i| *i > 0) {
        Some(i) => format!("{} ({n}){}", &name[..i], &name[i..]),
        None => format!("{name} ({n})"),
    }
}

/// What the phone can be asked to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Tell all notifications there are.
    Notes,
    Dismiss(String),
    Reply(String, String),
    /// Press this button of a notification.
    Press(String, String),
    /// Stop ringing, somebody is calling.
    Silence,
    /// Make a noise, so that it can be found.
    Ring,
    /// Tell the last message of every conversation.
    Threads,
    /// Tell the last messages of this one, before that moment if there is one, in milliseconds since 1970.
    Thread {
        id: i64,
        before: Option<i64>,
        many: i64,
    },
    /// Send a message to these numbers, from this card.
    Text {
        to: Vec<String>,
        words: String,
        card: Option<i64>,
    },
    People,
    Cards(Vec<String>),
    /// Let this be pasted there.
    Clip(String),
    Words(String),
    Link(String),
}
impl Ask {
    pub fn packet(&self) -> Packet {
        let of = |kind: &str, body| Packet::new(&format!("kdeconnect.{kind}"), body);
        match self {
            Ask::Notes => of("notification.request", json!({ "request": true })),
            Ask::Dismiss(id) => of("notification.request", json!({ "cancel": id })),
            Ask::Reply(id, words) => of("notification.reply", json!({ "requestReplyId": id, "message": words })),
            Ask::Press(id, action) => of("notification.action", json!({ "key": id, "action": action })),
            Ask::Silence => of("telephony.request_mute", json!({ "action": "mute" })),
            Ask::Ring => of("findmyphone.request", json!({})),
            Ask::Threads => of("sms.request_conversations", json!({})),
            Ask::Thread { id, before, many } => of("sms.request_conversation", json!({ "threadID": id, "rangeStartTimestamp": before.unwrap_or(-1), "numberToRequest": many })),
            Ask::Text { to, words, card } => {
                let to: Vec<_> = to.iter().map(|n| json!({ "address": n })).collect();
                let mut p = of("sms.request", json!({ "version": 2, "addresses": to, "messageBody": words }));
                if let Some(c) = card {
                    p.body.insert("subID".into(), (*c).into());
                }
                p
            }
            Ask::People => of("contacts.request_all_uids_timestamps", json!({})),
            Ask::Cards(ids) => of("contacts.request_vcards_by_uid", json!({ "uids": ids })),
            Ask::Clip(t) => of("clipboard", json!({ "content": t })),
            Ask::Words(t) => of("share.request", json!({ "text": t })),
            Ask::Link(l) => of("share.request", json!({ "url": l })),
        }
    }
}
/// Says that a file of this size is to be had at that port, one of so many.
pub fn offer(name: &str, size: u64, changed: Option<i64>, port: u16, of: usize, total: u64) -> Packet {
    let mut p = Packet::new("kdeconnect.share.request", json!({ "filename": name, "open": false, "numberOfFiles": of, "totalPayloadSize": total }));
    if let Some(at) = changed {
        p.body.insert("lastModified".into(), (at * 1000).into());
    }
    // One with nothing in it only has a name.
    p.load = (size > 0).then_some(Load { size: Some(size), port });
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(kind: &str, body: Value) -> Option<Said> {
        Said::of(&Packet::read(&Packet::new(&format!("kdeconnect.{kind}"), body).line(0)).unwrap())
    }

    #[test]
    fn lines_go_there_and_back() {
        let mut p = Packet::new("kdeconnect.ping", json!({ "message": "a\nb \"c\" é" }));
        assert_eq!(p.line(7), "{\"id\":7,\"type\":\"kdeconnect.ping\",\"body\":{\"message\":\"a\\nb \\\"c\\\" é\"}}\n".as_bytes());
        assert_eq!(Packet::read(&p.line(7)), Some(p.clone()));
        p.load = Some(Load { size: None, port: 1740 });
        assert_eq!(Packet::read(&p.line(7)), Some(p.clone()));
        p.load = Some(Load { size: Some(5_000_000_000), port: 1739 });
        assert_eq!(Packet::read(&p.line(7)), Some(p));
        // Without anything to say there still has to be a body.
        assert!(String::from_utf8(Ask::Ring.packet().line(0)).unwrap().contains("\"body\":{}"));
        // What is not one of them, and a port that cannot be.
        for bad in ["", "null", "[]", "{}", "{\"type\":\"\"}", "{\"type\":3}", "{\"type\":\"a\""] {
            assert_eq!(Packet::read(bad.as_bytes()), None, "{bad}");
        }
        for port in ["80", "-1", "70000", "null"] {
            let line = format!("{{\"type\":\"a\",\"payloadSize\":3,\"payloadTransferInfo\":{{\"port\":{port}}}}}");
            assert_eq!(Packet::read(line.as_bytes()).unwrap().load, None, "{port}");
        }
    }
    #[test]
    fn devices_introduce_themselves() {
        let id = "0123456789abcdef0123456789abcdef";
        let mut me = Device::this(id, "PC of Ada (blue)");
        assert_eq!((me.name.as_str(), me.kind, me.hears("kdeconnect.battery"), me.hears("kdeconnect.mousepad.request")), ("PC of Ada blue", Kind::Computer, true, false));
        me.port = Some(1716);
        me.to = Some(("f".repeat(32), 8));
        assert_eq!(Device::read(&me.card()), Some(me.clone()));
        assert_eq!(Device::this(id, " .:! ").name, crate::APP);
        let with = |name: &str, v: Value| {
            let mut p = me.card();
            p.body.insert(name.into(), v);
            Device::read(&p)
        };
        for (name, v) in [("deviceId", json!("short")), ("deviceId", json!("../../../../../../../../../../../../etc")), ("deviceName", json!("..")), ("deviceId", json!(null))] {
            assert_eq!(with(name, v.clone()), None, "{name} {v}");
        }
        assert_eq!(with("tcpPort", json!(22)).unwrap().port, None);
        assert_eq!(with("deviceType", json!("smartphone")).unwrap().kind, Kind::Phone);
        assert_eq!(with("protocolVersion", json!("7")).unwrap().version, 7);
        // An iPhone, one that says nothing about it, and one with Android.
        for (tells, notes) in [(json!(["kdeconnect.battery", "kdeconnect.ping"]), false), (json!(null), true), (json!(["kdeconnect.battery", "kdeconnect.notification"]), true)] {
            assert_eq!(with("outgoingCapabilities", tells).unwrap().tells_notes(), notes);
        }
        assert_eq!(Device::read(&Packet::new(PAIR, json!({ "deviceId": id, "deviceName": "a" }))), None);
    }
    #[test]
    fn trust_is_asked_for_and_given() {
        for t in [Trust::Yes(Some(1_790_000_000)), Trust::Yes(None), Trust::No] {
            assert_eq!(Trust::read(&t.packet()), Some(t));
        }
        assert_eq!(Trust::read(&Packet::new("kdeconnect.ping", json!({ "pair": true }))), None);
    }
    #[test]
    fn battery_and_network() {
        assert_eq!(heard("battery", json!({ "currentCharge": 83, "isCharging": true, "thresholdEvent": 0 })), Some(Said::Battery(Battery { percent: 83, charging: true })));
        // A phone that does not know yet.
        assert_eq!(heard("battery", json!({ "currentCharge": -1 })), None);
        let two = json!({ "signalStrengths": { "1": { "networkType": "LTE", "signalStrength": 1 }, "6": { "networkType": "5G", "signalStrength": 3 } } });
        assert_eq!(heard("connectivity_report", two), Some(Said::Signal(Signal { net: "5G".into(), bars: 3 })));
        assert_eq!(heard("connectivity_report", json!({ "signalStrengths": {} })), Some(Said::Signal(Signal::default())));
    }
    #[test]
    fn notifications() {
        let Some(Said::Note(n)) = heard(
            "notification",
            json!({ "id": "0|org.example.chat|7|null|10", "appName": "Chat", "title": "Bob", "text": "Lunch?\nAt one", "ticker": "Bob: Lunch?", "isClearable": true, "time": "1798440000123", "requestReplyId": "r1", "actions": ["Mark as read", ""], "payloadHash": "ab" }),
        ) else {
            panic!()
        };
        assert_eq!((n.app.as_str(), n.title.as_str(), n.body.as_str(), n.at), ("Chat", "Bob", "Lunch?\nAt one", Some(1_798_440_000)));
        assert_eq!((n.clear, n.quiet, n.reply.as_deref(), n.actions, n.picture.as_str()), (true, false, Some("r1"), vec!["Mark as read".to_string()], "ab"));
        // Several people in one conversation.
        let group = json!({ "id": "a", "appName": "Chat", "title": "Trip: Bob", "text": "ok", "groupName": "Trip", "silent": true, "conversation": [{ "sender": "Bob", "content": "Lunch?" }, { "sender": "Eve", "content": "ok" }] });
        let Some(Said::Note(n)) = heard("notification", group) else { panic!() };
        assert_eq!((n.title.as_str(), n.body.as_str(), n.quiet, n.clear), ("Trip", "Bob: Lunch?\nEve: ok", true, false));
        // One of them only has a short version, another nothing at all.
        let Some(Said::Note(n)) = heard("notification", json!({ "id": "a", "ticker": "Backup done" })) else { panic!() };
        assert_eq!((n.title.as_str(), n.body.as_str()), ("", "Backup done"));
        assert_eq!(heard("notification", json!({ "id": "a", "appName": "Chat" })), None);
        assert_eq!(heard("notification", json!({ "title": "a" })), None);
        assert_eq!(heard("notification", json!({ "id": "org.kde.kdeconnect_tp::x", "isCancel": true })), Some(Said::NoteGone("x".into())));
        assert_eq!(heard("notification", json!({ "id": "0|a|1", "isCancel": "true" })), Some(Said::NoteGone("0|a|1".into())));
        // Nobody turns the text around, and nobody floods the screen.
        let Some(Said::Note(n)) = heard("notification", json!({ "id": "a", "title": "a\u{202e}b", "text": "é".repeat(9000) })) else { panic!() };
        assert_eq!((n.title.as_str(), n.body.chars().count()), ("ab", LONG));
    }
    #[test]
    fn calls() {
        let of = |stage, name: &str, number: &str| Some(Said::Call(Call { stage, name: name.into(), number: number.into() }));
        assert_eq!(heard("telephony", json!({ "event": "ringing", "phoneNumber": "+33 6 39 98 00 01", "contactName": "Bob" })), of(Stage::Rings, "Bob", "+33 6 39 98 00 01"));
        assert_eq!(heard("telephony", json!({ "event": "missedCall", "phoneNumber": "0639980001", "contactName": "+33639980001" })), of(Stage::Missed, "", "0639980001"));
        assert_eq!(heard("telephony", json!({ "event": "ringing" })), of(Stage::Rings, "", ""));
        assert_eq!(heard("telephony", json!({ "event": "ringing", "isCancel": "true" })), Some(Said::CallOver));
        assert_eq!(heard("telephony", json!({ "event": "sms", "phoneNumber": "1" })), None);
    }
    #[test]
    fn what_is_shared() {
        assert_eq!(
            heard("share.request", json!({ "filename": "/sdcard/DCIM/cat.jpg", "lastModified": 1_798_440_000_000i64 })),
            Some(Said::File(File { name: "cat.jpg".into(), at: Some(1_798_440_000) }))
        );
        assert_eq!(heard("share.request", json!({ "url": "https://example.org/a?b=c" })), Some(Said::Link("https://example.org/a?b=c".into())));
        assert_eq!(heard("share.request", json!({ "text": "Milk\nBread" })), Some(Said::Words("Milk\nBread".into())));
        assert_eq!(heard("clipboard", json!({ "content": "abc" })), Some(Said::Clip("abc".into())));
        assert_eq!(heard("clipboard", json!({ "content": "" })), None);
        // Nothing but pages of the web.
        for bad in ["file:///C:/Windows/notepad.exe", "ms-settings:about", "https://", "javascript:alert(1)", "https://a b", "https://a\"b", "\\\\host\\share", "C:\\a.exe"] {
            assert_eq!(heard("share.request", json!({ "url": bad })), None, "{bad}");
        }
    }
    #[test]
    fn names_of_files_stay_in_their_folder() {
        for (from, to) in [
            ("cat.jpg", "cat.jpg"),
            ("../../a.txt", "a.txt"),
            ("..\\..\\a.txt", "a.txt"),
            ("C:\\Windows\\a.txt", "a.txt"),
            ("..", "file"),
            ("", "file"),
            ("a/", "file"),
            ("a:b.txt", "a_b.txt"),
            ("what?.txt. . ", "what_.txt"),
            ("invoice\u{202e}fdp.exe", "invoicefdp.exe"),
            ("con", "_con"),
            ("NUL.txt", "_NUL.txt"),
            ("com1.a.b", "_com1.a.b"),
            ("com10.txt", "com10.txt"),
            (".profile", ".profile"),
            ("a\nb.txt", "ab.txt"),
        ] {
            assert_eq!(file_name(from), to, "{from:?}");
        }
        let long = file_name(&format!("{}.jpeg", "é".repeat(400)));
        assert_eq!((long.chars().count(), long.ends_with("é.jpeg")), (150, true));
        assert_eq!(another("cat.jpg", 2), "cat (2).jpg");
        assert_eq!(another("a.tar.gz", 1), "a.tar (1).gz");
        assert_eq!(another(".profile", 1), ".profile (1)");
        assert_eq!(another("notes", 3), "notes (3)");
    }
    #[test]
    fn everything_we_ask_for_is_announced() {
        let all = [
            Ask::Notes,
            Ask::Dismiss("a".into()),
            Ask::Reply("a".into(), "b".into()),
            Ask::Press("a".into(), "b".into()),
            Ask::Silence,
            Ask::Ring,
            Ask::Threads,
            Ask::Thread { id: 4, before: None, many: 30 },
            Ask::Text { to: vec!["+33639980001".into()], words: "Hi".into(), card: Some(1) },
            Ask::People,
            Ask::Cards(vec!["1".into()]),
            Ask::Clip("a".into()),
            Ask::Words("a".into()),
            Ask::Link("https://example.org".into()),
        ];
        for a in &all {
            assert!(SAID.contains(&a.packet().kind.as_str()), "{a:?}");
        }
        assert_eq!(Value::Object(all[7].packet().body), json!({ "threadID": 4, "rangeStartTimestamp": -1, "numberToRequest": 30 }));
        assert_eq!(Value::Object(all[8].packet().body), json!({ "version": 2, "addresses": [{ "address": "+33639980001" }], "messageBody": "Hi", "subID": 1 }));
    }
    #[test]
    fn files_are_offered() {
        let p = offer("cat.jpg", 12, Some(1_798_440_000), 1739, 2, 40);
        assert_eq!((p.load, p.number("lastModified"), p.number("numberOfFiles")), (Some(Load { size: Some(12), port: 1739 }), Some(1_798_440_000_000), Some(2)));
        assert_eq!(offer("empty", 0, None, 1739, 1, 0).load, None);
    }
}
