//! What Discord and the shell tell each other: JSON in frames, through a pipe that never leaves this computer.
//!
//! Discord writes down how at <https://docs.discord.com/developers/topics/rpc>. It listens to programs which the user has
//! registered there and has let in. The key to that comes from the web, and to fetch it is not the business of this file.
use crate::mime::{clean, to_base64};
use crate::search::encode;
use serde_json::{json, Value};

/// What a frame is: the first word, something that is said, the last word, the question whether somebody is there, and
/// the answer to it.
const HELLO: u32 = 0;
const SAID: u32 = 1;
const BYE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;
/// Nothing Discord has to say is longer than this.
const LIMIT: usize = 8 << 20;
/// What the user is asked to allow: to lead Discord from here, to see and change what has to do with the voice, and to
/// know who the user is.
const SCOPES: [&str; 4] = ["rpc", "rpc.voice.read", "rpc.voice.write", "identify"];
/// What to hear of all the time, and what of the room the user is in.
const NEWS: [&str; 3] = ["VOICE_SETTINGS_UPDATE", "VOICE_CHANNEL_SELECT", "VOICE_CONNECTION_STATUS"];
const ROOM_NEWS: [&str; 5] = ["VOICE_STATE_CREATE", "VOICE_STATE_UPDATE", "VOICE_STATE_DELETE", "SPEAKING_START", "SPEAKING_STOP"];
/// It wants an address for applications to have, but whoever asks in this way is never sent there.
pub const ADDRESS: &str = "https://127.0.0.1";
/// Where the user registers an application.
pub const DESK: &str = "https://discord.com/developers/applications";
/// Where keys are to be had, and where they are given back.
pub const KEYS: &str = "https://discord.com/api/oauth2/token";
pub const BACK: &str = "https://discord.com/api/oauth2/token/revoke";

fn frame(op: u32, body: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(8 + body.len());
    b.extend(op.to_le_bytes());
    b.extend((body.len() as u32).to_le_bytes());
    b.extend(body);
    b
}
/// Whoever is at the other end is not Discord.
#[derive(Debug, PartialEq)]
pub struct Nonsense;
/// Puts together what comes out of the pipe.
#[derive(Default)]
pub struct Frames(Vec<u8>);
impl Frames {
    pub fn add(&mut self, b: &[u8]) {
        self.0.extend(b);
    }
    /// The next one, once all of it is here.
    pub fn cut(&mut self) -> Result<Option<(u32, Vec<u8>)>, Nonsense> {
        let Some((head, rest)) = self.0.split_first_chunk::<8>() else { return Ok(None) };
        let (op, n) = (u32::from_le_bytes([head[0], head[1], head[2], head[3]]), u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize);
        if op > PONG || n > LIMIT {
            return Err(Nonsense);
        }
        if rest.len() < n {
            return Ok(None);
        }
        let body = rest[..n].to_vec();
        self.0.drain(..8 + n);
        Ok(Some((op, body)))
    }
}

/// The number of an application, as somebody has typed or pasted it in.
pub fn app_id(s: &str) -> Option<String> {
    let s = s.trim();
    ((17..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.into())
}

/// Bytes in letters that may stand in an address.
pub fn letters(b: &[u8]) -> String {
    to_base64(b).trim_end_matches('=').replace('+', "-").replace('/', "_")
}
/// What lets us in, and what the next one can be had with.
#[derive(Debug, PartialEq)]
pub struct Key {
    pub key: String,
    pub next: Option<String>,
}
/// The form in which a code is handed in for a key. The secret shows that it was us who asked (RFC 7636).
pub fn with_code(app: &str, code: &str, secret: &str, address: bool) -> String {
    let address = if address { format!("&redirect_uri={}", encode(ADDRESS)) } else { String::new() };
    format!("grant_type=authorization_code&client_id={app}&code={}&code_verifier={}{address}", encode(code), encode(secret))
}
pub fn with_old(app: &str, next: &str) -> String {
    format!("grant_type=refresh_token&client_id={app}&refresh_token={}", encode(next))
}
/// What the server says to that.
pub fn key(answer: &str) -> Result<Key, No> {
    let v: Value = serde_json::from_str(answer).unwrap_or_default();
    let of = |name: &str| v[name].as_str().filter(|s| !s.is_empty()).map(String::from);
    match of("access_token") {
        Some(key) => Ok(Key { key, next: of("refresh_token") }),
        None => Err(No::of(0, &["error", "error_description", "message"].into_iter().filter_map(of).collect::<Vec<_>>().join(": "))),
    }
}

/// Somebody in the same room.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    pub id: String,
    pub name: String,
    /// What their picture is called, if they have one.
    pub face: Option<String>,
    /// Nobody hears them.
    pub mute: bool,
    /// They hear nobody.
    pub deaf: bool,
    pub talks: bool,
}
impl Person {
    fn of(v: &Value) -> Option<Person> {
        let (user, voice) = (&v["user"], &v["voice_state"]);
        let id = number(&user["id"])?;
        let name = [&v["nick"], &user["global_name"], &user["username"]].into_iter().map(name).find(|n| !n.is_empty())?;
        let any = |all: &[&str]| all.iter().any(|k| voice[*k] == true);
        let face = user["avatar"].as_str().filter(|a| !a.is_empty() && a.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')).map(Into::into);
        Some(Person { id, name, face, mute: any(&["mute", "self_mute", "suppress"]), deaf: any(&["deaf", "self_deaf"]), talks: false })
    }
    /// Where the picture can be had.
    pub fn picture(&self) -> Option<String> {
        Some(format!("https://cdn.discordapp.com/avatars/{}/{}.png?size=64", self.id, self.face.as_ref()?))
    }
}
/// Discord counts everything there is, and writes the numbers as text.
fn number(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())).map(Into::into)
}
fn name(v: &Value) -> String {
    clean(v.as_str().unwrap_or("")).trim().chars().take(80).collect()
}

/// Where the user talks with others.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Room {
    pub id: String,
    /// Empty when friends call each other.
    pub name: String,
    /// The server it belongs to, and what that is called.
    pub server: Option<(String, String)>,
    /// In the order of their names, and the user is one of them.
    pub people: Vec<Person>,
    /// The voices get through.
    pub linked: bool,
    /// We were there when the user came in.
    pub began: bool,
}
impl Room {
    /// What to call it, for the user with this number.
    pub fn title(&self, me: &str) -> String {
        if !self.name.is_empty() {
            return self.name.clone();
        }
        self.people.iter().filter(|p| p.id != me).map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ")
    }
    /// The way there in Discord.
    pub fn address(&self) -> String {
        format!("discord://-/channels/{}/{}", self.server.as_ref().map_or("@me", |s| &s.0), self.id)
    }
    fn put(&mut self, p: Person) {
        let talks = self.people.iter().find(|x| x.id == p.id).is_some_and(|x| x.talks);
        self.people.retain(|x| x.id != p.id);
        let key = |p: &Person| (p.name.to_lowercase(), p.id.clone());
        let at = self.people.partition_point(|x| key(x) < key(&p));
        // Whoever is muted is not told to have stopped.
        self.people.insert(at, Person { talks: talks && !p.mute, ..p });
    }
}

/// The microphone, or what the others come out of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Side {
    /// The one in use.
    pub device: String,
    /// What there is: how Discord calls it, and its name.
    pub all: Vec<(String, String)>,
    /// In percent. The others can be made twice as loud as they are.
    pub level: f32,
}
impl Side {
    /// Discord goes along with Windows as long as the user has not chosen one.
    pub const FOLLOWS: &str = "default";
    fn learn(&mut self, v: &Value) {
        if let Some(d) = v["device_id"].as_str() {
            self.device = d.into();
        }
        if let Some(all) = v["available_devices"].as_array() {
            self.all = all.iter().filter_map(|d| Some((d["id"].as_str()?.to_string(), name(&d["name"])))).collect();
        }
        if let Some(n) = v["volume"].as_f64() {
            self.level = n.clamp(0.0, 200.0) as f32;
        }
    }
    /// The one in use, as long as it is there.
    pub fn now(&self) -> Option<&(String, String)> {
        self.all.iter().find(|d| d.0 == self.device)
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Voice {
    pub mute: bool,
    pub deaf: bool,
    pub mic: Side,
    pub ears: Side,
}
impl Voice {
    /// Only what has changed may be in there.
    fn learn(&mut self, v: &Value) {
        self.mute = v["mute"].as_bool().unwrap_or(self.mute);
        self.deaf = v["deaf"].as_bool().unwrap_or(self.deaf);
        self.mic.learn(&v["input"]);
        self.ears.learn(&v["output"]);
    }
    /// Whoever hears nobody is not heard either.
    pub fn silent(&self) -> bool {
        self.mute || self.deaf
    }
}
/// What the user wants to be different.
#[derive(Clone, Debug, PartialEq)]
pub enum Set {
    Mute(bool),
    Deaf(bool),
    Mic(String),
    Ears(String),
    MicLevel(f32),
    EarsLevel(f32),
}

/// Why it does not let us in.
#[derive(Clone, Debug, PartialEq)]
pub enum No {
    /// It does not know this application.
    App,
    /// The user does not want to.
    User,
    /// The application has no address.
    Address,
    /// It wants a secret from the application, unless that is said to be a public one.
    Private,
    /// What the user has agreed to does not hold any more.
    Over,
    /// Its own words.
    Else(String),
}
impl No {
    pub fn of(code: i64, words: &str) -> No {
        let has = |w: &str| words.contains(w);
        match code {
            4000 | 4007 => No::App,
            _ if has("access_denied") => No::User,
            _ if has("invalid_client") => No::Private,
            _ if has("redirect_uri") => No::Address,
            _ if has("invalid_grant") => No::Over,
            _ => No::Else(clean(words)),
        }
    }
}

/// What there is to be done after something was heard.
#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    /// This goes into the pipe.
    Say(Vec<u8>),
    /// It is there and wants to know who we are.
    Greets,
    /// The user has agreed. A key can be had for this.
    Code(String),
    /// It does not take the key: they get old after a week.
    Stale,
    /// It takes the key.
    In,
    No(No),
    /// Something the user wanted has not been done. What it says about that.
    Not(String),
}

/// A conversation with Discord, and what has come out of it so far.
#[derive(Default)]
pub struct Session {
    app: String,
    asked: u32,
    /// The last question was one the user need not have seen.
    quiet: bool,
    /// The room whose people we hear of.
    hears: Option<String>,
    /// The last one the user has gone to since.
    came: Option<String>,
    /// Who the user is, by number and by name.
    pub me: String,
    pub name: String,
    pub voice: Voice,
    pub room: Option<Room>,
}
impl Session {
    /// It begins with this.
    pub fn new(app: &str) -> (Session, Vec<u8>) {
        (Session { app: app.into(), ..Default::default() }, frame(HELLO, json!({ "v": 1, "client_id": app }).to_string().as_bytes()))
    }
    fn say(&mut self, cmd: &str, evt: Option<&str>, args: Value) -> Vec<u8> {
        self.asked += 1;
        let mut v = json!({ "cmd": cmd, "args": args, "nonce": self.asked.to_string() });
        if let Some(e) = evt {
            v["evt"] = e.into();
        }
        frame(SAID, v.to_string().as_bytes())
    }
    /// Ask the user, in a window of Discord. The code that comes back is of use to nobody who does not know what the
    /// challenge was made of. Quietly means that somebody who has agreed before is not asked again.
    pub fn ask(&mut self, challenge: &str, quietly: bool) -> Vec<u8> {
        self.quiet = quietly;
        let mut v = json!({ "client_id": self.app, "scopes": SCOPES, "code_challenge": challenge, "code_challenge_method": "S256" });
        if quietly {
            v["prompt"] = "none".into();
        }
        self.say("AUTHORIZE", None, v)
    }
    pub fn show(&mut self, key: &str) -> Vec<u8> {
        self.say("AUTHENTICATE", None, json!({ "access_token": key }))
    }
    pub fn set(&mut self, what: &Set) -> Vec<u8> {
        let v = match what {
            // To be heard while hearing nobody is not possible.
            Set::Mute(false) if self.voice.deaf => json!({ "mute": false, "deaf": false }),
            Set::Mute(on) => json!({ "mute": on }),
            Set::Deaf(on) => json!({ "deaf": on }),
            Set::Mic(d) => json!({ "input": { "device_id": d } }),
            Set::Ears(d) => json!({ "output": { "device_id": d } }),
            Set::MicLevel(v) => json!({ "input": { "volume": v.clamp(0.0, 100.0) } }),
            Set::EarsLevel(v) => json!({ "output": { "volume": v.clamp(0.0, 200.0) } }),
        };
        self.say("SET_VOICE_SETTINGS", None, v)
    }
    pub fn hang_up(&mut self) -> Vec<u8> {
        self.say("SELECT_VOICE_CHANNEL", None, json!({ "channel_id": null }))
    }
    fn look(&mut self) -> Next {
        Next::Say(self.say("GET_SELECTED_VOICE_CHANNEL", None, json!({})))
    }
    /// Hear of the people in this room from now on, and not of those in the last one any more.
    fn listen(&mut self, room: Option<String>) -> Vec<Next> {
        let mut out = vec![];
        if self.hears != room {
            let old = std::mem::replace(&mut self.hears, room.clone());
            for (what, id) in [("UNSUBSCRIBE", old), ("SUBSCRIBE", room)] {
                for e in ROOM_NEWS {
                    out.extend(id.as_ref().map(|id| Next::Say(self.say(what, Some(e), json!({ "channel_id": id })))));
                }
            }
        }
        out
    }

    pub fn hear(&mut self, op: u32, body: &[u8]) -> Vec<Next> {
        let v: Value = serde_json::from_slice(body).unwrap_or_default();
        match op {
            PING => vec![Next::Say(frame(PONG, body))],
            BYE => vec![Next::No(No::of(v["code"].as_i64().unwrap_or(0), v["message"].as_str().unwrap_or("")))],
            SAID => self.said(&v),
            _ => vec![],
        }
    }
    fn said(&mut self, v: &Value) -> Vec<Next> {
        let (cmd, evt, data) = (v["cmd"].as_str().unwrap_or(""), v["evt"].as_str().unwrap_or(""), &v["data"]);
        if evt == "ERROR" {
            let (code, words) = (data["code"].as_i64().unwrap_or(0), data["message"].as_str().unwrap_or(""));
            return match cmd {
                "AUTHENTICATE" => vec![Next::Stale],
                "AUTHORIZE" | "DISPATCH" => vec![Next::No(match No::of(code, words) {
                    // Nobody has refused anything. What was agreed to before is gone.
                    No::User | No::Else(_) if self.quiet => No::Over,
                    why => why,
                })],
                "SET_VOICE_SETTINGS" | "SELECT_VOICE_CHANNEL" => vec![Next::Not(clean(words))],
                _ => vec![],
            };
        }
        match (cmd, evt) {
            ("DISPATCH", "READY") => {
                self.me = number(&data["user"]["id"]).unwrap_or_default();
                return vec![Next::Greets];
            }
            ("AUTHORIZE", _) => return data["code"].as_str().map(|c| Next::Code(c.into())).into_iter().collect(),
            ("AUTHENTICATE", _) => {
                let user = &data["user"];
                self.me = number(&user["id"]).unwrap_or(std::mem::take(&mut self.me));
                self.name = [&user["global_name"], &user["username"]].into_iter().map(name).find(|n| !n.is_empty()).unwrap_or_default();
                let mut out = vec![Next::In];
                out.extend(NEWS.map(|e| Next::Say(self.say("SUBSCRIBE", Some(e), json!({})))));
                out.push(Next::Say(self.say("GET_VOICE_SETTINGS", None, json!({}))));
                out.push(self.look());
                return out;
            }
            ("GET_VOICE_SETTINGS" | "SET_VOICE_SETTINGS", _) | ("DISPATCH", "VOICE_SETTINGS_UPDATE") => self.voice.learn(data),
            ("GET_SELECTED_VOICE_CHANNEL", _) => return self.enter(data),
            ("DISPATCH", "VOICE_CHANNEL_SELECT") => {
                let id = number(&data["channel_id"]);
                if id.is_none() {
                    self.room = None;
                }
                self.came = id.clone();
                let mut out = self.listen(id.clone());
                out.extend(id.map(|_| self.look()));
                return out;
            }
            ("GET_GUILD", _) => {
                if let Some(s) = self.room.as_mut().and_then(|r| r.server.as_mut()).filter(|s| data["id"] == *s.0) {
                    s.1 = name(&data["name"]);
                }
            }
            ("DISPATCH", _) => {
                if let Some(r) = &mut self.room {
                    news(r, evt, data);
                }
            }
            _ => {}
        }
        vec![]
    }
    /// The room the user is in, with everybody who is there.
    fn enter(&mut self, v: &Value) -> Vec<Next> {
        let Some(id) = number(&v["id"]) else {
            self.room = None;
            return self.listen(None);
        };
        let old = self.room.take().filter(|r| r.id == id);
        let mut r = Room { linked: old.as_ref().is_none_or(|r| r.linked), name: name(&v["name"]), began: self.came.as_ref() == Some(&id), id: id.clone(), ..Default::default() };
        // Those who are talking just now have been said to, and it is not in here.
        r.people = old.as_ref().map_or(vec![], |r| r.people.clone());
        let now: Vec<Person> = v["voice_states"].as_array().into_iter().flatten().filter_map(Person::of).collect();
        r.people.retain(|p| now.iter().any(|n| n.id == p.id));
        now.into_iter().for_each(|p| r.put(p));
        r.server = number(&v["guild_id"]).map(|g| (g, old.and_then(|r| r.server).map_or(String::new(), |s| s.1)));
        let server = r.server.as_ref().filter(|s| s.1.is_empty()).map(|s| s.0.clone());
        self.room = Some(r);
        // Whoever has come before we hear of it is found by looking again.
        let mut out = self.listen(Some(id));
        if !out.is_empty() {
            out.push(self.look());
        }
        out.extend(server.map(|g| Next::Say(self.say("GET_GUILD", None, json!({ "guild_id": g })))));
        out
    }
}
/// Something has happened in the room.
fn news(r: &mut Room, evt: &str, v: &Value) {
    match evt {
        "VOICE_STATE_CREATE" | "VOICE_STATE_UPDATE" => {
            if let Some(p) = Person::of(v) {
                r.put(p);
            }
        }
        "VOICE_STATE_DELETE" => r.people.retain(|p| v["user"]["id"] != *p.id),
        "SPEAKING_START" | "SPEAKING_STOP" => {
            if let Some(p) = r.people.iter_mut().find(|p| v["user_id"] == *p.id) {
                p.talks = evt == "SPEAKING_START";
            }
        }
        "VOICE_CONNECTION_STATUS" => r.linked = matches!(v["state"].as_str(), Some("VOICE_CONNECTED" | "CONNECTED")),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "990000000000000001";
    const ME: &str = "100000000000000001";
    const MIRA: &str = "100000000000000002";
    const PIER: &str = "200000000000000001";
    const DOCK: &str = "200000000000000002";
    const SERVER: &str = "300000000000000001";

    fn read(b: &[u8]) -> (u32, Value) {
        let mut f = Frames::default();
        f.add(b);
        let (op, body) = f.cut().unwrap().unwrap();
        (op, serde_json::from_slice(&body).unwrap())
    }
    /// What is said, in short.
    fn said(all: &[Next]) -> Vec<String> {
        all.iter()
            .map(|n| match n {
                Next::Say(b) => {
                    let v = read(b).1;
                    let on = v["args"]["channel_id"].as_str().or(v["args"]["guild_id"].as_str()).unwrap_or("");
                    format!("{} {} {on}", v["cmd"].as_str().unwrap(), v["evt"].as_str().unwrap_or("")).split_whitespace().collect::<Vec<_>>().join(" ")
                }
                n => format!("{n:?}"),
            })
            .collect()
    }
    fn hears(s: &mut Session, v: Value) -> Vec<Next> {
        s.hear(SAID, v.to_string().as_bytes())
    }
    fn news(s: &mut Session, evt: &str, data: Value) -> Vec<Next> {
        hears(s, json!({ "cmd": "DISPATCH", "evt": evt, "data": data }))
    }
    fn person(id: &str, name: &str, mute: bool) -> Value {
        json!({ "nick": name, "volume": 100, "mute": false, "user": { "id": id, "username": name.to_lowercase(), "avatar": null },
            "voice_state": { "mute": false, "deaf": false, "self_mute": mute, "self_deaf": false, "suppress": false } })
    }
    fn room(id: &str, name: &str, people: Vec<Value>) -> Value {
        json!({ "cmd": "GET_SELECTED_VOICE_CHANNEL", "data": { "id": id, "guild_id": SERVER, "name": name, "type": 2, "voice_states": people } })
    }
    /// One who has been let in, and is not in a call.
    fn inside() -> Session {
        let mut s = Session::new(APP).0;
        news(&mut s, "READY", json!({ "v": 1, "user": { "id": ME } }));
        hears(&mut s, json!({ "cmd": "AUTHENTICATE", "data": { "user": { "id": ME, "username": "ada", "global_name": "Ada" } } }));
        s
    }

    #[test]
    fn frames_come_in_pieces() {
        let (_, hello) = Session::new(APP);
        assert_eq!(hello[..8], [0, 0, 0, 0, 40, 0, 0, 0]);
        assert_eq!(read(&hello), (HELLO, json!({ "v": 1, "client_id": APP })));
        let mut f = Frames::default();
        let all = [frame(SAID, b"{}"), frame(PING, b"[1]")].concat();
        for b in &all[..9] {
            f.add(&[*b]);
            assert_eq!(f.cut(), Ok(None));
        }
        f.add(&all[9..]);
        assert_eq!(f.cut(), Ok(Some((SAID, b"{}".to_vec()))));
        assert_eq!(f.cut(), Ok(Some((PING, b"[1]".to_vec()))));
        assert_eq!(f.cut(), Ok(None));
        // Somebody else is at the pipe.
        for b in [*b"HTTP/1.1", [1, 0, 0, 0, 0, 0, 0, 1]] {
            let mut f = Frames::default();
            f.add(&b);
            assert_eq!(f.cut(), Err(Nonsense));
        }
    }
    #[test]
    fn numbers_of_applications() {
        assert_eq!(app_id(" 990000000000000001\n").as_deref(), Some(APP));
        assert_eq!([app_id(""), app_id("99"), app_id("sheer"), app_id("99000000000000000x"), app_id("https://discord.com/developers/applications")], [const { None }; 5]);
    }
    #[test]
    fn a_code_becomes_a_key() {
        // The example from RFC 7636.
        assert_eq!(
            letters(&[116, 24, 223, 180, 151, 153, 224, 37, 79, 250, 96, 125, 216, 173, 187, 186, 22, 212, 37, 77, 105, 214, 191, 240, 91, 88, 5, 88, 83, 132, 141, 121]),
            "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
        );
        assert_eq!(with_code(APP, "a&b", "x-_", false), format!("grant_type=authorization_code&client_id={APP}&code=a%26b&code_verifier=x-_"));
        assert!(with_code(APP, "a", "x", true).ends_with("&redirect_uri=https%3A%2F%2F127.0.0.1"));
        assert_eq!(with_old(APP, "n"), format!("grant_type=refresh_token&client_id={APP}&refresh_token=n"));
        assert_eq!(key(r#"{"access_token":"k","token_type":"Bearer","expires_in":604800,"refresh_token":"n","scope":"rpc"}"#), Ok(Key { key: "k".into(), next: Some("n".into()) }));
        assert_eq!(key(r#"{"error":"invalid_client"}"#), Err(No::Private));
        assert_eq!(key(r#"{"error":"invalid_grant","error_description":"Invalid \"code\" in request."}"#), Err(No::Over));
        assert_eq!(key(r#"{"error":"invalid_request","error_description":"Invalid \"redirect_uri\" in request."}"#), Err(No::Address));
        assert_eq!(key("<html>"), Err(No::Else(String::new())));
    }
    #[test]
    fn it_asks_the_user_once() {
        let (mut s, _) = Session::new(APP);
        assert_eq!(news(&mut s, "READY", json!({ "v": 1, "user": { "id": ME, "username": "ada" } })), [Next::Greets]);
        let v = read(&s.ask("abc", false)).1;
        assert_eq!((&v["cmd"], &v["args"]["client_id"], &v["args"]["code_challenge"], &v["args"]["code_challenge_method"]), (&json!("AUTHORIZE"), &json!(APP), &json!("abc"), &json!("S256")));
        assert_eq!((&v["args"]["scopes"], &v["args"]["prompt"]), (&json!(SCOPES), &Value::Null));
        assert_eq!(read(&s.ask("abc", true)).1["args"]["prompt"], "none");
        assert_eq!(hears(&mut s, json!({ "cmd": "AUTHORIZE", "data": { "code": "xyz" }, "evt": null })), [Next::Code("xyz".into())]);
        assert_eq!(read(&s.show("key")).1["args"], json!({ "access_token": "key" }));
        let next = hears(&mut s, json!({ "cmd": "AUTHENTICATE", "data": { "user": { "id": ME, "username": "ada", "global_name": "Ada" }, "scopes": ["rpc"] } }));
        assert_eq!(said(&next), ["In", "SUBSCRIBE VOICE_SETTINGS_UPDATE", "SUBSCRIBE VOICE_CHANNEL_SELECT", "SUBSCRIBE VOICE_CONNECTION_STATUS", "GET_VOICE_SETTINGS", "GET_SELECTED_VOICE_CHANNEL"]);
        assert_eq!((s.me.as_str(), s.name.as_str()), (ME, "Ada"));
    }
    #[test]
    fn it_says_no() {
        let (mut s, _) = Session::new(APP);
        let no = |cmd: &str, code: i64, words: &str| json!({ "cmd": cmd, "evt": "ERROR", "data": { "code": code, "message": words } });
        assert_eq!(hears(&mut s, no("AUTHENTICATE", 4009, "Invalid access token")), [Next::Stale]);
        assert_eq!(hears(&mut s, no("AUTHORIZE", 5000, "OAuth2 Error: access_denied: The user said no")), [Next::No(No::User)]);
        assert_eq!(hears(&mut s, no("AUTHORIZE", 5000, "OAuth2 Error: invalid_request: Missing \"redirect_uri\" in request.")), [Next::No(No::Address)]);
        assert_eq!(hears(&mut s, no("AUTHORIZE", 5000, "OAuth2 Error: invalid_scope")), [Next::No(No::Else("OAuth2 Error: invalid_scope".into()))]);
        assert_eq!(s.hear(BYE, br#"{"code":4000,"message":"Invalid Client ID"}"#), [Next::No(No::App)]);
        // The user has not been asked, so it was not them.
        s.ask("abc", true);
        assert_eq!(hears(&mut s, no("AUTHORIZE", 5000, "OAuth2 Error: access_denied")), [Next::No(No::Over)]);
        assert_eq!(hears(&mut s, no("AUTHORIZE", 5000, "OAuth2 Error: invalid_request: redirect_uri")), [Next::No(No::Address)]);
        assert_eq!(hears(&mut s, no("SET_VOICE_SETTINGS", 4000, "Somebody else does")), [Next::Not("Somebody else does".into())]);
        assert_eq!(hears(&mut s, no("GET_GUILD", 4003, "?")), []);
        // And is asked whether it is still there.
        assert_eq!(s.hear(PING, b"[7]"), [Next::Say(frame(PONG, b"[7]"))]);
        assert_eq!((s.hear(SAID, b"no json"), s.hear(9, b"{}")), (vec![], vec![]));
    }
    #[test]
    fn a_call_from_beginning_to_end() {
        let mut s = inside();
        assert_eq!(hears(&mut s, json!({ "cmd": "GET_SELECTED_VOICE_CHANNEL", "data": null })), []);
        assert_eq!(s.room, None);
        let next = news(&mut s, "VOICE_CHANNEL_SELECT", json!({ "channel_id": PIER, "guild_id": SERVER }));
        let of = |what: &str, room: &str| ROOM_NEWS.map(|e| format!("{what} {e} {room}")).to_vec();
        assert_eq!(said(&next), [of("SUBSCRIBE", PIER), vec!["GET_SELECTED_VOICE_CHANNEL".into()]].concat());
        assert_eq!(said(&hears(&mut s, room(PIER, "Pier", vec![person(ME, "ada", true), person(MIRA, "Mira", false)]))), [format!("GET_GUILD {SERVER}")]);
        hears(&mut s, json!({ "cmd": "GET_GUILD", "data": { "id": SERVER, "name": "Harbour" } }));
        let r = s.room.clone().unwrap();
        assert_eq!((r.title(ME).as_str(), r.server.as_ref().unwrap().1.as_str(), r.linked, r.began), ("Pier", "Harbour", true, true));
        assert_eq!(r.address(), format!("discord://-/channels/{SERVER}/{PIER}"));
        assert_eq!(r.people.iter().map(|p| (p.name.as_str(), p.mute, p.talks)).collect::<Vec<_>>(), [("ada", true, false), ("Mira", false, false)]);
        // Mira talks, and is still said to after somebody has come and she has changed something.
        news(&mut s, "SPEAKING_START", json!({ "user_id": MIRA }));
        news(&mut s, "SPEAKING_START", json!({ "user_id": "5" }));
        news(&mut s, "VOICE_STATE_CREATE", person("100000000000000003", "Jonas", false));
        news(&mut s, "VOICE_STATE_UPDATE", person(MIRA, "Mira S.", false));
        news(&mut s, "VOICE_CONNECTION_STATUS", json!({ "state": "VOICE_CONNECTING" }));
        assert_eq!(hears(&mut s, room(PIER, "Pier", vec![person(ME, "ada", true), person(MIRA, "Mira S.", false), person("100000000000000003", "Jonas", false)])), []);
        let r = s.room.clone().unwrap();
        assert_eq!(r.people.iter().map(|p| (p.name.as_str(), p.talks)).collect::<Vec<_>>(), [("ada", false), ("Jonas", false), ("Mira S.", true)]);
        assert!(!r.linked && r.began && r.server.unwrap().1 == "Harbour");
        // Muted in the middle of a sentence.
        news(&mut s, "VOICE_STATE_UPDATE", person(MIRA, "Mira", true));
        news(&mut s, "VOICE_STATE_DELETE", json!({ "user": { "id": "100000000000000003" } }));
        assert_eq!(s.room.as_ref().unwrap().people.iter().map(|p| (p.name.as_str(), p.talks)).collect::<Vec<_>>(), [("ada", false), ("Mira", false)]);
        // Over to another room, and out of it.
        let next = news(&mut s, "VOICE_CHANNEL_SELECT", json!({ "channel_id": DOCK, "guild_id": SERVER }));
        assert_eq!(said(&next), [of("UNSUBSCRIBE", PIER), of("SUBSCRIBE", DOCK), vec!["GET_SELECTED_VOICE_CHANNEL".into()]].concat());
        assert_eq!(s.room.as_ref().unwrap().id, PIER);
        hears(&mut s, room(DOCK, "Dock", vec![person(ME, "ada", false)]));
        assert_eq!(s.room.as_ref().unwrap().title(ME), "Dock");
        assert_eq!(read(&s.hang_up()).1["args"], json!({ "channel_id": null }));
        assert_eq!(said(&news(&mut s, "VOICE_CHANNEL_SELECT", json!({ "channel_id": null, "guild_id": null }))), of("UNSUBSCRIBE", DOCK));
        assert_eq!(s.room, None);
    }
    #[test]
    fn in_a_call_before_we_came() {
        let mut s = inside();
        let next = hears(&mut s, room(PIER, "Pier", vec![person(ME, "ada", false)]));
        let n = next.len();
        assert_eq!((n, said(&next)[n - 2..].to_vec()), (7, vec!["GET_SELECTED_VOICE_CHANNEL".to_string(), format!("GET_GUILD {SERVER}")]));
        assert!(!s.room.unwrap().began);
    }
    #[test]
    fn friends_call_each_other() {
        let mut s = inside();
        let mut v = room(PIER, "", vec![person(ME, "ada", false), person("100000000000000004", "Sam", false), person(MIRA, "Mira", false)]);
        v["data"]["guild_id"] = Value::Null;
        hears(&mut s, v);
        let r = s.room.as_ref().unwrap();
        assert_eq!((r.title(ME).as_str(), r.address()), ("Mira, Sam", format!("discord://-/channels/@me/{PIER}")));
    }
    #[test]
    fn people_and_their_pictures() {
        let mut v = person(MIRA, "", false);
        v["user"] = json!({ "id": MIRA, "username": "mira", "global_name": "Mira\u{202e} Santos ", "avatar": "a_0123abc" });
        v["voice_state"]["self_deaf"] = true.into();
        let p = Person::of(&v).unwrap();
        assert_eq!((p.name.as_str(), p.mute, p.deaf), ("Mira Santos", false, true));
        assert_eq!(p.picture().unwrap(), format!("https://cdn.discordapp.com/avatars/{MIRA}/a_0123abc.png?size=64"));
        v["user"]["avatar"] = "../../x".into();
        assert_eq!(Person::of(&v).unwrap().picture(), None);
        v["user"]["id"] = "me".into();
        assert_eq!(Person::of(&v), None);
    }
    #[test]
    fn the_microphone_and_the_others() {
        let mut s = inside();
        let all = json!([{ "id": "default", "name": "Default" }, { "id": "{1}", "name": "Desk microphone" }]);
        let next = json!({ "cmd": "GET_VOICE_SETTINGS", "data": { "mute": false, "deaf": true, "input": { "device_id": "{1}", "volume": 80.5, "available_devices": all },
            "output": { "device_id": "default", "volume": 150, "available_devices": all }, "mode": { "type": "VOICE_ACTIVITY" } } });
        hears(&mut s, next);
        assert_eq!((s.voice.mic.now().unwrap().1.as_str(), s.voice.mic.level, s.voice.ears.device.as_str(), s.voice.ears.level), ("Desk microphone", 80.5, Side::FOLLOWS, 150.0));
        assert!(!s.voice.mute && s.voice.deaf && s.voice.silent());
        let mut args = |w| read(&s.set(&w)).1["args"].clone();
        assert_eq!(args(Set::Mute(false)), json!({ "mute": false, "deaf": false }));
        assert_eq!(args(Set::Deaf(false)), json!({ "deaf": false }));
        assert_eq!(args(Set::Mic("default".into())), json!({ "input": { "device_id": "default" } }));
        assert_eq!(args(Set::EarsLevel(300.0)), json!({ "output": { "volume": 200.0 } }));
        // Only what is different.
        news(&mut s, "VOICE_SETTINGS_UPDATE", json!({ "deaf": false, "input": { "volume": 20 } }));
        assert!(!s.voice.silent() && s.voice.mic.level == 20.0 && s.voice.mic.now().unwrap().0 == "{1}");
        assert_eq!(read(&s.set(&Set::Mute(true))).1["args"], json!({ "mute": true }));
    }
}
