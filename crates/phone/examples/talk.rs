//! Talks to a phone, or to the original KDE Connect on another computer, from the command line:
//! `cargo run -p smooth-phone --example talk -- <folder> <name> <our address>…`
//!
//! The folder keeps who we are and whom we trust, and gets the files. Then, a line for each: `strangers`, `look`,
//! `greet 10.0.0.2`, `pair`, `yes`, `no`, `forget`, `ring`, `silence`, `notes`, `dismiss <id>`, `reply <id> <words>`,
//! `threads`, `thread <id>`, `text <number> <words>`, `people`, `clip <words>`, `words <words>`, `link <address>`,
//! `send <path>`, `stop <number>`, `quit`. They are for the first one that is around.
use smooth_core::phone::Ask;
use smooth_phone::{start, Cmd, Event, Friend, Kind, Me, Setup, State};
use std::io::BufRead;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
fn bytes(s: &str) -> Vec<u8> {
    (0..s.len() / 2).filter_map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()).collect()
}
fn keep(folder: &Path, all: &[Friend]) {
    let lines: Vec<_> = all.iter().map(|f| format!("{}\t{}\t{}\t{}\t{}", f.id, f.name, f.kind.name(), hex(&f.cert), f.last.map(|a| a.to_string()).unwrap_or_default())).collect();
    std::fs::write(folder.join("friends"), lines.join("\n")).unwrap();
}
fn friends(folder: &Path) -> Vec<Friend> {
    let kept = std::fs::read_to_string(folder.join("friends")).unwrap_or_default();
    let one = |l: &str| {
        let p: Vec<_> = l.split('\t').collect();
        Some(Friend { id: (*p.first()?).into(), name: (*p.get(1)?).into(), kind: Kind::of(p.get(2)?), cert: bytes(p.get(3)?), last: p.get(4)?.parse().ok() })
    };
    kept.lines().filter_map(one).collect()
}

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = PathBuf::from(args.next().expect("a folder"));
    let name = args.next().expect("a name");
    let addresses: Vec<Ipv4Addr> = args.map(|a| a.parse().expect("an address")).collect();
    std::fs::create_dir_all(&folder).unwrap();
    let key = folder.join("key");
    let me = std::fs::read_to_string(&key).ok().and_then(|t| Me::of_text(&t)).unwrap_or_else(|| {
        let me = Me::new(std::time::SystemTime::now().duration_since(std::time::SystemTime::UNIX_EPOCH).unwrap().as_secs() as i64).unwrap();
        std::fs::write(&key, me.to_text()).unwrap();
        me
    });
    println!("we are {} {name}", me.id);
    let first: Arc<Mutex<Option<String>>> = Arc::default();
    let (whom, keeps) = (first.clone(), folder.clone());
    let post = move |e| match e {
        Event::Near(all) => {
            *whom.lock().unwrap() = all.iter().find(|n| n.here).map(|n| n.id.clone());
            println!("near:");
            all.iter().for_each(|n| println!("  {} {:?} {:?} {:?}{}{}", n.id, n.name, n.kind, n.pairing, if n.here { " here" } else { "" }, if n.old { " old" } else { "" }));
        }
        Event::Friends(all) => {
            keep(&keeps, &all);
            println!("friends: {}", all.len());
        }
        Event::Picture(name, b) => println!("picture {name} {} bytes", b.len()),
        Event::Moving(m) if m.state == State::Going && m.done > 0 => {}
        e => println!("{e:?}"),
    };
    let phones = start(Setup { me, name, friends: friends(&folder), folder: folder.join("files"), addresses: Box::new(move || addresses.clone()), port: Setup::PORT }, Arc::new(post));
    for l in std::io::stdin().lock().lines().map_while(Result::ok) {
        let (what, rest) = l.split_once(' ').unwrap_or((&l, ""));
        let (one, two) = rest.split_once(' ').unwrap_or((rest, ""));
        let id = first.lock().unwrap().clone().unwrap_or_default();
        let ask = |a| Cmd::Ask(id.clone(), a);
        phones.tell(match what {
            "strangers" => Cmd::Strangers(true),
            "look" => Cmd::Look,
            "greet" => Cmd::Greet(SocketAddrV4::new(one.parse().unwrap_or(Ipv4Addr::LOCALHOST), Setup::PORT)),
            "pair" => Cmd::Pair(id),
            "yes" => Cmd::Answer(id, true),
            "no" => Cmd::Answer(id, false),
            "forget" => Cmd::Forget(id),
            "ring" => ask(Ask::Ring),
            "silence" => ask(Ask::Silence),
            "notes" => ask(Ask::Notes),
            "dismiss" => ask(Ask::Dismiss(rest.into())),
            "reply" => ask(Ask::Reply(one.into(), two.into())),
            "threads" => ask(Ask::Threads),
            "thread" => ask(Ask::Thread { id: one.parse().unwrap_or(0), before: None, many: 30 }),
            "text" => ask(Ask::Text { to: vec![one.into()], words: two.into(), card: None }),
            "people" => ask(Ask::People),
            "clip" => ask(Ask::Clip(rest.into())),
            "words" => ask(Ask::Words(rest.into())),
            "link" => ask(Ask::Link(rest.into())),
            "send" => Cmd::Send(id, vec![rest.into()]),
            "stop" => Cmd::Stop(one.parse().unwrap_or(0)),
            "quit" => break,
            _ => {
                println!("what?");
                continue;
            }
        });
    }
}
