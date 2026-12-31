//! Every parser gets damaged versions of what it expects. None may panic or run for long: what
//! they read comes from the network, from other programs and from people.
use smooth_core::date::Date;
use smooth_core::*;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Small and repeatable (xorshift).
struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

fn damage(seed: &str, d: &mut Dice) -> String {
    const BITS: &[&str] = &["€", "ż", "😀", "\u{0}", "\u{301}", "-", "9999999999999999999", "\"", ":", ";", "=", ",", "\n", "", " ", "0", "{", "[", "(", "^", "e", "."];
    let mut c: Vec<char> = seed.chars().collect();
    for _ in 0..1 + d.roll(4) {
        let at = d.roll(c.len() + 1);
        match d.roll(4) {
            0 => c.truncate(at),
            1 if at < c.len() => drop(c.remove(at)),
            2 if at < c.len() => {
                let to = (at + d.roll(12)).min(c.len());
                let piece: Vec<char> = c[at..to].to_vec();
                c.splice(at..at, piece);
            }
            _ => drop(c.splice(at..at, BITS[d.roll(BITS.len())].chars())),
        }
    }
    c.into_iter().collect()
}

/// How many times as much is tried as usual: `GARBAGE=100 cargo test --test garbage`.
fn more() -> usize {
    std::env::var("GARBAGE").ok().and_then(|n| n.parse().ok()).unwrap_or(1)
}
fn feed(seeds: &[&str], f: impl Fn(&str) + Sync) {
    let mut d = Dice(0x9E37_79B9_7F4A_7C15);
    let share = 4000_usize.div_ceil(std::thread::available_parallelism().map_or(1, |n| n.get()));
    for s in seeds {
        f(s);
        for _ in 0..more() {
            let all: Vec<String> = (0..4000).map(|_| damage(s, &mut d)).collect();
            // Some of it takes minutes when it goes one after the other.
            std::thread::scope(|t| all.chunks(share).for_each(|some| drop(t.spawn(|| some.iter().for_each(|x| f(x))))));
        }
    }
}

#[test]
fn calendars() {
    let (from, to) = (Date::new(2026, 12, 1), Date::new(2027, 2, 1));
    feed(
        &[
            "BEGIN:VEVENT\nUID:a\nSUMMARY:Stand\\, up\nDTSTART;TZID=Europe/Warsaw:20261130T093000\nDTEND:20261130T100000Z\nRRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,-1FR;UNTIL=20270101\nEXDATE:20261225T093000\nEND:VEVENT",
            "BEGIN:VEVENT\nSUMMARY:x\nDTSTART;VALUE=DATE:19900315\nDURATION:P1DT2H\nRRULE:FREQ=MONTHLY;COUNT=400;BYDAY=2TU\nRECURRENCE-ID:20261223T093000\nEND:VEVENT",
            "BEGIN:VEVENT\nDTSTART:20260101\nRRULE:FREQ=DAILY\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART:20240229\nRRULE:FREQ=YEARLY\nEND:VEVENT",
            "BEGIN:VCALENDAR\nBEGIN:VTIMEZONE\nTZID:A\nBEGIN:STANDARD\nDTSTART:16010101T020000\nTZOFFSETFROM:-0400\nTZOFFSETTO:-0500\nRRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU\nEND:STANDARD\nBEGIN:DAYLIGHT\nDTSTART:19700308T020000\nTZOFFSETFROM:-0500\nTZOFFSETTO:-0400\nRDATE:20260308T020000\nEND:DAYLIGHT\nEND:VTIMEZONE\nBEGIN:VEVENT\nDTSTART;TZID=\"A\":20261130T093000\nRRULE:FREQ=WEEKLY;UNTIL=20270101T000000Z\nEND:VEVENT",
        ],
        |t| drop(ics::events(t, from, to, &|x| x + 3600)),
    );
}

#[test]
fn network_answers() {
    feed(&[r#"{"results":[{"name":"London","latitude":51.5,"longitude":-0.1,"country":"UK","admin1":"England"}]}"#], |t| drop(feeds::towns(t, "London")));
    feed(
        &[
            r#"{"current":{"time":"2026-12-24T11:15","temperature_2m":1.5,"apparent_temperature":-2,"relative_humidity_2m":80,"wind_speed_10m":12,"weather_code":3,"is_day":1},"hourly":{"time":["2026-12-24T00:00"],"temperature_2m":[1],"weather_code":[61],"precipitation_probability":[40]},"daily":{"time":["2026-12-24"],"temperature_2m_min":[0],"temperature_2m_max":[4],"weather_code":[0],"sunrise":["2026-12-24T07:40"],"sunset":["2026-12-24T15:29"]}}"#,
        ],
        |t| assert!(feeds::weather(t).is_none_or(|w| w.hours(0).len() <= 7 && w.sun().is_none_or(|s| s.1 < 1440))),
    );
    feed(&[r#"{"current":{"european_aqi":44,"us_aqi":63}}"#], |t| assert!(feeds::air(t).is_none_or(|v| v.iter().all(|v| v.is_finite()))));
    feed(&[r#"<td data-date="2026-12-24" id="c-1" data-level="2"></td><tool-tip for="c-1">13 contributions on December 24th.</tool-tip>"#], |t| drop(feeds::contributions(t)));
    feed(&["\"libraryfolders\"\n{\n \"0\"\n {\n  \"path\"\t\t\"C:\\\\Games\"\n }\n}"], |t| assert!(feeds::vdf(t, "path").len() < 100));
}

#[test]
fn downloads_on_their_way() {
    use smooth_core::downloads::*;
    feed(&[r#"{"list":[{"source":{"url":"https://example.org/a.zip"},"target":{"path":"C:\\d\\a.zip","partFilePath":"C:\\d\\a.fWuLArlr.zip.part"},"totalBytes":60000000,"canceled":true}]}"#], |t| {
        drop(firefox(t))
    });
    feed(&["[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=https://ada:secret@www.example.org:80/films?x=1#y\r\nHostUrl=https://cdn.example.net/a.zip\r\n"], |t| assert!(!site(t).contains('/')));
    feed(&[r"C:\d\film.aB3dE6gH.mp4.part", "Unconfirmed 515283.crdownload"], |t| {
        let _ = (guess(t), partial(t), base(t).len());
    });
}

/// Every byte is a letter of this alphabet.
fn alphabet(_: u32, b: &[u8]) -> Option<String> {
    Some(b.iter().map(|c| *c as char).collect())
}

#[test]
fn what_a_mail_server_says() {
    use smooth_core::imap::{Answer, Reader};
    use smooth_core::mail::*;
    let pages = &alphabet;
    let read = AtomicUsize::new(0);
    feed(
        &[
            "* 2 FETCH (UID 9 INTERNALDATE \"24-Dec-2026 06:00:18 +0100\" FLAGS (\\Seen) ENVELOPE (NIL \"=?utf-8?Q?=C3=A9t=C3=A9?= =?iso-8859-1?B?6Q==?=\" ((\"Ada\" NIL \"ada\" \"example.org\")) NIL NIL NIL NIL NIL NIL \"<a@b>\"))\r\n",
            "* 1 FETCH (UID 4 BODYSTRUCTURE (((\"text\" \"plain\" (\"charset\" \"utf-8\" \"format\" \"flowed\") NIL NIL \"base64\" 9 1)(\"text\" \"html\" NIL NIL NIL \"7bit\" 900 9) \"alternative\")(\"application\" \"pdf\" (\"name*\" \"utf-8''%C3%A9.pdf\") NIL NIL \"base64\" 780 NIL (\"attachment\" (\"filename\" \"a.pdf\"))) \"mixed\"))\r\n",
            "* LIST (\\HasNoChildren \\Trash) \"/\" \"[Gmail]/Corbeille\"\r\n* LIST () NIL {7}\r\nArchive\r\na1 OK [CAPABILITY IMAP4rev1 IDLE] done\r\n",
            "+ idling\r\n* 5 EXISTS\r\n* BYE going home\r\na2 NO [AUTHENTICATIONFAILED] who?\r\n",
        ],
        |t| {
            let mut r = Reader::default();
            r.push(t.as_bytes());
            // It comes in pieces, and what is broken off is not the end.
            r.push(b"\r\na9 OK\r\n");
            let mut lines = vec![];
            for _ in 0..50 {
                match r.take() {
                    Ok(Some(Answer::Data(v))) => {
                        let said = v.last().unwrap();
                        if let Some(l) = letter(said, pages) {
                            read.fetch_add(1, Relaxed);
                            assert!(!l.subject.contains(['\n', '\0']) && !l.sender().contains('\n'));
                        }
                        let p = parts(said.after("BODYSTRUCTURE"), pages);
                        let _ = p.files.iter().chain(&p.text).map(Part::bytes).fold(0u64, u64::saturating_add);
                        lines.push(v);
                    }
                    Ok(Some(_)) => {}
                    Ok(None) | Err(_) => break,
                }
            }
            let _ = (folder(&lines, Place::Bin), folder(&lines, Place::Archive));
        },
    );
    assert!(read.load(Relaxed) > 1000, "{read:?}");
}

#[test]
fn letters_to_read() {
    use smooth_core::{mail, mime, reading};
    let look = |v: Vec<reading::Line>| {
        for l in &v {
            let n = l.text.chars().count();
            let mut end = 0;
            for (a, b, url) in &l.links {
                assert!(end <= *a && a < b && *b <= n && url.starts_with("http") && !url.contains(char::is_whitespace), "{l:?}");
                assert!(!reading::site(url).contains('/'));
                end = *b;
            }
        }
        let _ = reading::joined(&v);
    };
    feed(
        &[
            "<html><head><style>a{b:c}</style><title>x</title></head><body><h1>Hello&nbsp;you</h1><p>See <a href=\"https://example.org/a?b=1&amp;c=2\">the <b>plan</b></a>,<br>and <a href='javascript:x'>this</a>.</p><blockquote>Then<blockquote>before</blockquote></blockquote><ul><li>one<li>two</ul><table><tr><td>a</td><td>b</td></tr></table><div style=\"display:none\">hidden</div><!-- no --></body></html>",
            "&lt;&#233;&#x1F600;&hellip;&#0;&#xD800;&bogus;&<script>if(a<b){}</script><pre> a\n  b</pre>",
        ],
        |t| look(reading::page(t)),
    );
    feed(&["Hello,\n> > before https://example.org/plan_(1)?a=1, and\n> then \nhttp://b.example \nmore\n-- \nAda"], |t| {
        for (flowed, no_space) in [(false, false), (true, false), (true, true)] {
            look(reading::plain(t, flowed, no_space));
        }
    });
    feed(&["=?utf-8?Q?=C3=A9t=C3=A9_?= =?iso-8859-1?B?6Q==?= b =?x?y?z?=", "utf-8'fr'%C3%A9%20.pdf", "=C3=A9=\r\n 6Q==\r\n"], |t| {
        let b = t.as_bytes();
        let _ = (mime::words(b, &alphabet), mime::percent(b, &alphabet), mime::unpack(b, "quoted-printable"), mime::to_base64(&mime::unpack(b, "base64")));
        assert!(!mime::words(b, &|_, _| None).contains('\n'));
    });
    feed(&["ada.b@example.org", "Ada <ada@yahoo.fr>"], |t| {
        let _ = (mail::service(t), mail::taken_by(&[t.into()]), mail::at_host(t));
        assert!(mail::domain(t).is_none_or(|d| d.contains('.') && !d.contains(['@', '/', ' '])));
    });
}

#[test]
fn what_a_phone_says() {
    use phone::{Device, Packet, Said, Trust};
    let lines = [
        r#"{"id":1,"type":"kdeconnect.identity","body":{"deviceId":"740bd4b9_b418_4ee4_97d6_caf1da8151be","deviceName":"Ada's phone","deviceType":"phone","protocolVersion":8,"incomingCapabilities":["kdeconnect.ping"],"tcpPort":1716,"targetDeviceId":"x","targetProtocolVersion":8}}"#,
        r#"{"id":1,"type":"kdeconnect.pair","body":{"pair":true,"timestamp":1798440000}}"#,
        r#"{"id":1,"type":"kdeconnect.notification","body":{"id":"0|a|1","appName":"Chat","title":"Ola","text":"See you","ticker":"Ola: See you","isClearable":true,"requestReplyId":"r","time":"1798440000000","actions":["Read"],"payloadHash":"abc","groupName":"Boat","conversation":[{"sender":"Ola","content":"Hi"},{"content":"There"}]},"payloadSize":120,"payloadTransferInfo":{"port":1739}}"#,
        r#"{"id":1,"type":"kdeconnect.telephony","body":{"event":"ringing","phoneNumber":"+33612345678","contactName":"Ola","isCancel":"true"}}"#,
        r#"{"id":1,"type":"kdeconnect.connectivity_report","body":{"signalStrengths":{"6":{"networkType":"LTE","signalStrength":3},"7":{"networkType":"5G","signalStrength":4}}}}"#,
        r#"{"id":1,"type":"kdeconnect.battery","body":{"currentCharge":82,"isCharging":true,"thresholdEvent":0}}"#,
        r#"{"id":1,"type":"kdeconnect.contacts.response_vcards","body":{"uids":["1"],"1":"BEGIN:VCARD\nFN:Ada\nTEL:1\nEND:VCARD"}}"#,
        r#"{"id":1,"type":"kdeconnect.share.request","body":{"filename":"../a:b.txt","lastModified":1798440000000,"numberOfFiles":1,"totalPayloadSize":3},"payloadSize":3,"payloadTransferInfo":{"port":1740}}"#,
    ];
    feed(&lines, |t| {
        let Some(p) = Packet::read(t.as_bytes()) else { return };
        let _ = (Device::read(&p), Trust::read(&p));
        // A number that is far too long is read a little differently each time.
        if !p.body.values().any(|v| v.is_f64()) {
            assert_eq!(Packet::read(&p.line(5)), Some(p.clone()));
        }
        match Said::of(&p) {
            Some(Said::File(f)) => assert!(!f.name.contains(['/', '\\', ':', '\0']) && !f.name.is_empty() && f.name != ".."),
            Some(Said::Link(l)) => assert!(l.trim_start().get(..4).is_some_and(|h| h.eq_ignore_ascii_case("http"))),
            _ => {}
        }
    });
    feed(&["../../a/b.txt", "C:\\Windows\\nul.txt", "com¹.tar.gz", "a\u{202e}txt.exe. ."], |t| {
        let n = phone::file_name(t);
        assert!(!n.is_empty() && !n.contains(['/', '\\', ':', '"', '|', '*', '?', '<', '>']) && !n.ends_with(['.', ' ']) && n.chars().count() <= 151, "{n}");
    });
}

#[test]
fn what_discord_says() {
    use discord::{key, Frames, Next, Session};
    let room = r#"{"cmd":"GET_SELECTED_VOICE_CHANNEL","data":{"id":"200000000000000001","guild_id":"300000000000000001","name":"Pier","voice_states":[{"nick":"Mira","user":{"id":"100000000000000002","username":"mira","avatar":"a_0123abc"},"voice_state":{"self_mute":true}}]}}"#;
    let lines = [
        room,
        r#"{"cmd":"DISPATCH","evt":"READY","data":{"v":1,"user":{"id":"100000000000000001","username":"ada"}}}"#,
        r#"{"cmd":"AUTHORIZE","evt":"ERROR","data":{"code":5000,"message":"OAuth2 Error: access_denied"},"nonce":"1"}"#,
        r#"{"cmd":"AUTHENTICATE","data":{"user":{"id":"100000000000000001","username":"ada","global_name":"Ada"}}}"#,
        r#"{"cmd":"GET_VOICE_SETTINGS","data":{"mute":false,"deaf":true,"input":{"device_id":"{1}","volume":80.5,"available_devices":[{"id":"{1}","name":"Desk"}]},"output":{"volume":150}}}"#,
        r#"{"cmd":"DISPATCH","evt":"VOICE_CHANNEL_SELECT","data":{"channel_id":"200000000000000002","guild_id":null}}"#,
        r#"{"cmd":"DISPATCH","evt":"VOICE_STATE_UPDATE","data":{"nick":"Mira","user":{"id":"100000000000000003","username":"mira","avatar":"b2"},"voice_state":{"deaf":true}}}"#,
    ];
    let safe = |s: &str, also: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || also.contains(c));
    feed(&lines, |t| {
        let (mut s, _) = Session::new("990000000000000001");
        for t in [room, t] {
            for n in s.hear(1, t.as_bytes()) {
                if let Next::Say(b) = n {
                    let mut f = Frames::default();
                    f.add(&b);
                    assert!(matches!(f.cut(), Ok(Some(_))) && f.cut() == Ok(None));
                }
            }
        }
        assert!([&s.voice.mic, &s.voice.ears].iter().all(|v| (0.0..=200.0).contains(&v.level)));
        // These become part of addresses.
        if let Some(r) = &s.room {
            assert!(safe(r.address().strip_prefix("discord://-/channels/").unwrap(), "@/"));
            for p in r.people.iter().filter_map(|p| p.picture()) {
                let p = p.strip_prefix("https://cdn.discordapp.com/avatars/").and_then(|p| p.strip_suffix(".png?size=64")).unwrap();
                assert!(safe(p, "_/") && p.matches('/').count() == 1, "{p}");
            }
        }
    });
    feed(&[r#"{"access_token":"k","token_type":"Bearer","refresh_token":"n"}"#, r#"{"error":"invalid_grant","error_description":"Invalid"}"#], |t| drop(key(t)));
    feed(&["\u{1}\0\0\0\u{2}\0\0\0{}\u{3}\0\0\0\u{3}\0\0\0[1]"], |t| {
        let mut f = Frames::default();
        f.add(t.as_bytes());
        while let Ok(Some(_)) = f.cut() {}
    });
}

#[test]
fn text_messages() {
    use texts::{pretty, same, People, Text, Threads};
    feed(
        &[
            r#"{"event":1,"body":"Hello","addresses":[{"address":"+33612345678"},{"address":"Bank"}],"date":1798440000000,"type":1,"thread_id":7,"read":0,"_id":3,"sub_id":1}"#,
            r#"{"event":3,"body":"","addresses":[{"address":"0612345678"}],"date":"1798440000000","type":2,"thread_id":"7","read":1,"_id":4,"sub_id":-1,"attachments":[{"part_id":9,"mime_type":"image/png","encoded_thumbnail":"iVBORw0KGgo=","unique_identifier":"a.png"}]}"#,
        ],
        |t| {
            let Ok(v) = serde_json::from_str(t) else { return };
            let Some(x) = Text::read(&v) else { return };
            let mut all = Threads::default();
            let _ = (all.add(vec![x.clone()]), all.add(vec![x.clone()]));
            all.write(x.thread, "Yes", 1_798_440_001_000);
            let _ = (all.with(&x.who), all.get(x.thread).and_then(|t| t.last()), People::default().call_all(&x.who));
        },
    );
    feed(
        &[
            "BEGIN:VCARD\r\nVERSION:2.1\r\nN;CHARSET=UTF-8;ENCODING=QUOTED-PRINTABLE:=C3=89lise;;;;\r\nTEL;CELL:+33 6 12 34 56 78\r\nEND:VCARD",
            "BEGIN:VCARD\nVERSION:3.0\nFN:Ada\\, B\nitem1.TEL;TYPE=home:01 02 03 04 05\n 06\nEND:VCARD\n",
        ],
        |t| {
            let mut p = People::default();
            p.add(t);
            let _ = (p.call("+33612345678"), p.name("0102030405"));
        },
    );
    feed(&["+33 (0)6 12 34 56 78", "0033612345678", "36180", "Bank"], |t| {
        let _ = (pretty(t), same(t, "0612345678"), same("+33612345678", t));
        assert!(t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) || same(t, t));
    });
}

#[test]
fn releases() {
    feed(
        &[
            r##"{"tag_name":"v0.3.0","html_url":"https://github.com/fursonek/smooth/releases/tag/v0.3.0","body":"Hi\n## New\n- **a** [b](c) `d`\n  e","assets":[{"name":"sheer.exe","size":3000000,"digest":"sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad","url":"https://api.github.com/repos/fursonek/smooth/releases/assets/1","browser_download_url":"https://github.com/fursonek/smooth/releases/download/v0.3.0/smooth.exe"}]}"##,
        ],
        |t| drop(release::read(t, "fursonek/smooth")),
    );
}

#[test]
fn copilot_sessions() {
    feed(
        &[
            r#"{"type":"assistant.message","data":{"content":"x","toolRequests":[{"name":"view"}]},"id":"a","agentId":"b"}"#,
            r#"{"type":"tool.execution_start","data":{"toolCallId":"q","toolName":"ask_user"},"id":"c"}"#,
        ],
        |t| {
            let mut s = copilot::Session::new(true);
            t.lines().for_each(|l| s.read(l));
            let _ = (s.phase(true), s.phase(false));
        },
    );
    feed(&["name: |-\n  Dark theme\ncwd: C:\\notes\nrepository: 'me/notes'", "name: \"a\\n\"\ncwd: '"], |t| drop(copilot::about(t)));
}

#[test]
fn plan_limits() {
    let look = |p: usage::Plan| {
        for w in &p.windows {
            let _ = (w.current(1_782_290_000), w.runs_out(1_782_290_000), w.gone(1_782_290_000));
        }
        let _ = p.main(Default::default(), 1_782_290_000);
        let money = p.balance.into_iter().chain(p.windows.iter().filter_map(|w| w.money(0.3)));
        money.for_each(|m| assert!(m.text().len() < 60));
    };
    feed(&[r#"{"rate_limits":{"five_hour":{"used_percentage":58.2,"resets_at":1782300000},"seven_day":{"used_percentage":34,"resets_at":1782900000}},"model":{"display_name":"x"}}"#], |t| {
        usage::claude(t, 1_782_290_000).into_iter().for_each(look)
    });
    feed(&[r#"{"version":2,"samples":[{"t":1782280000000,"org":"x","u":{"fh":9,"sd":28}},{"t":1782289000000,"org":"x","u":{"fh":12,"sd":28}}]}"#], |t| {
        usage::claude_app(t, 1_782_290_000).into_iter().for_each(look)
    });
    feed(
        &[
            r#"{"displayName":"Work","driver":"cursor","instanceId":"cursor_work","enabled":true,"usageLimits":{"checkedAt":"2026-12-24T21:05:33.309Z","windows":[{"label":"Overall","usedPercent":66.6,"resetsAt":"2027-01-16T12:10:54.000Z","windowDurationMins":44640}],"resetCredits":{"availableCount":1}}}"#,
            r#"[{"name":"Budget","windows":[{"label":"Tokens","used":40,"of":200,"resets_at":"2027-02-01T00:00:00+02:00","minutes":43200,"currency":"USD"}],"balance":12.5,"currency":"EUR"}]"#,
            r#"{"is_available":true,"balance_infos":[{"currency":"CNY","total_balance":"110.00"}]}"#,
            r#"{"data":{"total_credits":100.5,"total_usage":25.75}}"#,
            r#"{"status":"SUCCESS","command":{"data":{"groups":[{"name":"Gemini Models","buckets":[{"window":"5h","remaining_fraction":0.76,"reset_time":"2026-12-26T17:53:51Z"}]}]}}}"#,
        ],
        |t| usage::own(t, "file", 0).into_iter().for_each(look),
    );
    feed(
        &[
            r#"{"usage_report":{"rate_limits":{"limits":[{"group":"session","percent":32,"resets_at":"2026-12-24T21:05:33+00:00","scope":null},{"group":"weekly","percent":7,"scope":{"model":{"display_name":"Opus"}}}]}}}"#,
            r#"{"usage_report":{"rate_limits":{"limits":[],"extra_usage":{"is_enabled":true,"monthly_limit":100000,"used_credits":25000,"utilization":25.0,"currency":"USD"}}}}"#,
        ],
        |t| {
            if let usage::Report::Limits(p) = usage::claude_report(t, 0) {
                look(p)
            }
        },
    );
    feed(
        &[
            r#"{"rateLimits":{"limitId":"codex","primary":{"usedPercent":19,"windowDurationMins":300,"resetsAt":1782300000},"individualLimit":{"unit":"usd","used":"12.5","limit":"50","resetsAt":1782300000}}}"#,
        ],
        |t| {
            if let Ok(usage::Report::Limits(p)) = serde_json::from_str(t).map(|v| usage::codex_report(&v, 0)) {
                look(p)
            }
        },
    );
    feed(
        &[
            r#"{"version":1,"series":{"local|claude|me|fableWeekly":{"windowMinutes":10080,"points":[[1782280000000,1,1782300000000]]},"local|antigravity|default|3p-5h":{"points":[[1782280000000,34.5,null]]}}}"#,
        ],
        |t| usage::orca(t).into_iter().for_each(look),
    );
    feed(&[r#"<toast><visual><image placement="appLogoOverride" hint-crop="circle" src="file:///C%3A/a%C4%85.png"/></visual></toast>"#], |t| drop(smooth_core::toast::face(t)));
    feed(&[r#"<toast><visual><text>a</text><text placement="attribution">www.a.example</text></visual></toast>"#], |t| drop((smooth_core::toast::lines(t, &[]), smooth_core::toast::source(t, &[]))));
    feed(&[r#"<toast activationType="protocol" launch="ms-settings:a&amp;b"><visual/></toast>"#], |t| drop(smooth_core::toast::click(t)));
    feed(&[r#"<Application Id="App"><a:ToastNotificationActivation ToastActivatorCLSID="849d5497-0c74-4be8-a4e0-6f1b2a4f2c11"/></Application>"#], |t| drop(smooth_core::toast::listener(t, "App")));
    feed(
        &[
            r#"{"timestamp":"2026-12-24T10:00:00Z","type":"event_msg","payload":{"type":"token_count","rate_limits":{"primary":{"used_percent":81.0,"window_minutes":300,"resets_at":1782300000},"secondary":{"used_percent":61.0,"window_minutes":10080,"resets_in_seconds":4000},"plan_type":"plus"}}}"#,
        ],
        |t| drop(usage::codex(t, 0)),
    );
}

#[test]
fn hooks_of_claude() {
    use smooth_core::claude;
    feed(
        &[
            r#"{"session_id":"00893aaf-19fa","transcript_path":"C:\\Users\\a\\.claude\\projects\\x\\00893aaf.jsonl","cwd":"C:\\work\\harbour","permission_mode":"default","hook_event_name":"Notification","message":"Claude needs your permission to use Bash","notification_type":"permission_prompt"}"#,
            r#"{"session_id":"00893aaf-19fa","cwd":"/home/a/é","hook_event_name":"PreToolUse","tool_name":"AskUserQuestion","tool_input":{"questions":[{"question":"Which one?"}]}}"#,
            r#"{"session_id":"00893aaf-19fa","hook_event_name":"SessionEnd","reason":"other"}"#,
        ],
        |t| {
            if let Some(claude::Word::Now(s)) = claude::heard(t, 1_782_290_000) {
                let _ = (s.name().len(), claude::Job::after(Some(&s), s.clone()), s.seen_at(Some(0), i64::MAX));
            }
        },
    );
    // Our own file, which others may have written to.
    feed(&[r#"{"id":"00893aaf-19fa","folder":"C:\\work\\harbour","phase":"Approval","since":1782290000,"record":"C:\\a.jsonl","from":[4711,12]}"#], |t| {
        if let Ok(s) = serde_json::from_str::<claude::Job>(t) {
            let _ = (s.name().len(), claude::Job::after(Some(&s), s.clone()), s.seen_at(Some(i64::MAX), 0), claude::news(std::slice::from_ref(&s), std::slice::from_ref(&s)).len());
        }
    });
}

#[test]
fn typed_text() {
    let today = Date::new(2026, 12, 24);
    i18n::set_typed(&["pl-PL".into(), "fr-FR".into()]);
    let when = [
        "Loyer le 5 de chaque mois à 9h",
        "Sport les lundis et jeudis soir",
        "Call Sam in 2 hours 15 minutes",
        "Poubelles un mardi sur deux",
        "Dentiste lundi 28/12/2026 14h30",
        "Rappelle-moi d'y aller dans 1h30",
    ];
    feed(&when, |t| {
        let _ = (quickadd::parse(t, today.at(600), today), quickadd::parse_todo(t, today.at(600), today), quickadd::duration(t), quickadd::reminder(t));
    });
    feed(&["timer 25 min", "minuteur 1h 30", "10分タイマー", "note: the code of the door", "Note l'heure"], |t| {
        let _ = (quickadd::timer(t), quickadd::jot(t).map(|j| (j.0.len(), j.1)));
    });
    i18n::set_typed(&["ja", "ko", "vi", "es", "fr"].map(String::from));
    feed(
        &[
            "Dentist at 3 pm tomorrow",
            "Dentysta jutro o 15:30",
            "Obiad w czwartek 12.00",
            "1h 30m",
            "Dentist on Tuesday, the 5th of January 2027",
            "Trip 2027-05-05",
            "2028年1月5日に歯医者",
            "1월 5일 오후 3시",
            "Nha sĩ ngày 5 tháng 1 năm 2028",
            "5 de enero",
        ],
        |t| {
            let _ = (quickadd::parse(t, today.at(600), today), quickadd::parse_todo(t, today.at(600), today), quickadd::duration(t), quickadd::reminder(t));
        },
    );
    feed(&["tomorrow + 90 days", "24.12. - 2026-01-01", "friday - today"], |t| {
        let _ = quickadd::sum(t, today);
    });
    feed(&["2*(3+4)^2/sqrt(2)", "15% of 80", "-2^-3^2", "1,234.5+1,00,000"], |t| {
        drop((calc::eval(t, false, false).map(|v| calc::show(v, false)), calc::eval(t, true, true).map(|v| calc::show(v, true))))
    });
    feed(&["5'7\" in cm", "3 h 20 en minutes", "72 °F", "30 mpg in l/100 km", "1,234.5 Go to To", "5マイルをkmに"], |t| {
        for (comma, american) in [(false, false), (true, true)] {
            if let Some(a) = convert::read(t, comma, comma, american) {
                assert!(!a.shown.is_empty() && !a.number.contains("NaN"), "{t}");
            }
        }
    });
    feed(&["Your code is 482 913", "Kod: 4829-13, ważny 5 minut", "G-482913 is your verification code"], |t| drop(codes::find(t)));
    feed(&["yt lo fi", "github.com/x?a=b", "wiki Łódź"], |t| {
        let _ = (search::score(t, "Visual Studio Code"), search::score("code", t), search::shortcut(t), search::as_url(t), search::encode(t));
    });
    let text = toml_of(&config::Config::default());
    feed(&[&text], |t| {
        let c = config::Config::parse(t);
        assert!(c.bar.zone(config::Island::Apps).is_some() && (config::Look::TINT_MIN..=1.0).contains(&c.look.tint));
    });
}

#[test]
fn what_programs_say_about_themselves() {
    // How they want to be removed.
    feed(&[r#""C:\Program Files\Ada\unins000.exe" /SILENT /LOG="a b""#, r"C:\Program Files\Ada\remove me.exe -x", r"MsiExec.exe /I{0A1B-2C}", "rundll32 a.dll,B"], |t| {
        for there in [true, false] {
            let (program, rest) = removal::split(t, |_| there);
            assert!(program.len() + rest.len() <= t.len(), "{t:?}");
        }
        let _ = removal::msi(t);
    });
    // The titles of their windows.
    let recent = [("harbour.docx".to_string(), r"C:\Docs\harbour.docx".to_string())];
    feed(&["harbour.docx - Word", "*notes – Editor", "New tab - Browser (InPrivate)", r"C:\Docs - Explorer"], |t| {
        let _ = (desk::document(t, &recent), desk::folder(t, &recent), desk::private(t), desk::browser(t).is_some(), desk::starts_again(t));
        let _ = tasks::match_app(t, t, &[(t, t), ("Ada", r"C:\a.exe")]);
        let _ = tasks::media_owner(t, [(t, "x", t)].into_iter());
    });
    // What is copied, and the first line of a note, which becomes the name of a file.
    feed(&["Courses\n- [x] lait\n- [ ] pain", "#ff8800", "https://a.test/b?c=d", "abcd efgh ijkl mnop", "../con.txt"], |t| {
        let _ = (secrets::looks_secret(t), stash::is_picture(t), pad::lines(t).len());
        let n = memo::name(t);
        assert!(!n.contains(['/', '\\', ':', '"', '|', '*', '?', '<', '>', '\n']) && !n.ends_with(['.', ' ']), "{t:?} is called {n:?}");
        let _ = (texts::pretty(t), texts::same(t, "+33612345678"));
    });
}

#[test]
fn shortcuts() {
    use keys::{Chord, Does};
    feed(&["alt+space", "Win + Ctrl + Alt + Shift + F12", "num5", "key-226", "win"], |t| {
        if let Some(c) = Chord::parse(t) {
            // However it was typed, what was understood is written down in a way that is understood again.
            assert_eq!(Chord::parse(&c.write()), Some(c), "{t:?}");
        }
    });
    let mut c = config::Config::default();
    c.keys.own.extend([("start", "alt+space"), ("mail", ""), ("app", "ctrl+alt+1")].map(|(d, k)| (d.into(), k.into())));
    feed(&[&toml_of(&c)], |t| {
        let c = config::Config::parse(t);
        assert!(Does::ALL.iter().all(|d| c.chords(*d).iter().all(|k| k.key != 0 || *k == Chord::WIN)));
        let _ = (c.win_alone(), Does::ALL.map(|d| c.may_have(d, Chord::WIN)));
    });
}

fn toml_of(c: &config::Config) -> String {
    let p = std::env::temp_dir().join(format!("smooth-garbage-{}.toml", std::process::id()));
    c.save(&p).unwrap();
    let t = std::fs::read_to_string(&p).unwrap();
    let _ = std::fs::remove_file(p);
    t
}

#[test]
fn text_fields() {
    use edit::{Move, TextBox};
    let mut d = Dice(7);
    let mut t = TextBox::new("zażółć 😀 gęślą\u{301} jaźń");
    for _ in 0..20_000 * more() {
        let m = [Move::Left, Move::Right, Move::WordLeft, Move::WordRight, Move::Start, Move::End][d.roll(6)];
        match d.roll(6) {
            0 => t.insert(["a", "", "😀\u{301}", "x y\nz", "ż"][d.roll(5)]),
            1 => t.delete(m),
            2 => t.place(d.roll(60), d.roll(2) == 0),
            3 => t.select_all(),
            _ => t.go(m, d.roll(2) == 0),
        }
        let (a, b) = t.selection();
        assert!(a <= b && b <= t.len());
        let _ = (t.selected(), t.before(b));
    }
}
