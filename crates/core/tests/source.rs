//! Rules about the code itself that a compiler does not know.
use std::path::Path;

/// Every source file of the workspace, by its name.
fn files() -> Vec<(String, String)> {
    fn walk(dir: &Path, out: &mut Vec<(String, String)>) {
        for f in std::fs::read_dir(dir).unwrap().flatten() {
            let p = f.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|e| e == "rs") {
                out.push((p.display().to_string(), std::fs::read_to_string(&p).unwrap()));
            }
        }
    }
    let mut out = vec![];
    for c in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("..")).unwrap().flatten() {
        walk(&c.path().join("src"), &mut out);
    }
    assert!(out.len() > 100, "{}", out.len());
    out
}
/// The same without the tests at its end.
fn code() -> Vec<(String, String)> {
    files().into_iter().map(|(name, s)| (name, s.split("#[cfg(test)]\nmod ").next().unwrap().to_string())).collect()
}
/// What stands between the brackets that `s` begins behind.
fn inside(s: &str) -> &str {
    let mut open = 1;
    let end = s.find(|c| {
        open += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        open == 0
    });
    &s[..end.unwrap_or(s.len())]
}
/// Whether it is made of numbers and constants alone.
fn fixed(s: &str) -> bool {
    let names = s.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'));
    names.filter(|n| n.starts_with(|c: char| c.is_alphabetic())).all(|n| n.rsplit("::").next().unwrap().chars().all(|c| !c.is_lowercase()))
}

/// `clamp` ends the program when its limits are the wrong way round, and those that are worked out are, one day. There is
/// `Between` for them.
#[test]
fn only_fixed_limits_are_clamped() {
    assert!(fixed("0.0, 6.0 * 3600.0") && fixed("Look::TINT_MIN, 1.0 - LEAST") && !fixed("r.x, r.right() - wide") && !fixed("0, n as isize - 1"));
    let mut bad = vec![];
    for (name, s) in code() {
        for (i, _) in s.match_indices(".clamp(") {
            let limits = inside(&s[i + 7..]);
            if !fixed(limits) {
                bad.push(format!("{name}:{}: {limits}", s[..i].lines().count()));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The ordinary end of a process is a crash where pictures are kept. `util::end` is the one that is safe.
#[test]
fn there_is_one_way_to_end() {
    let (mut safe, mut bad) = (0, vec![]);
    for (name, s) in code() {
        safe += s.matches("util::end(").count();
        bad.extend(s.match_indices("process::exit(").map(|(i, _)| format!("{name}:{}", s[..i].lines().count())));
    }
    assert!(safe > 5 && bad.is_empty(), "{safe} {bad:#?}");
}

/// Tests also hand us messages that are for no window. `util::by_default` does not bother Windows with those, which never comes back from
/// some of them.
#[test]
fn there_is_one_way_to_leave_a_message_to_windows() {
    let all: Vec<_> = files().into_iter().filter(|(_, s)| s.contains("DefWindowProc") || s.contains("DefDlgProc")).map(|f| f.0).collect();
    assert!(all.len() == 1 && all[0].ends_with("util.rs"), "{all:#?}");
}

/// Each test has a thread of its own, and Windows may never be done with one that ends while the compositor still has work of it. `stage`
/// has one thread for all of them.
#[test]
fn tests_paint_on_one_thread() {
    let (mut n, mut bad) = (0, vec![]);
    for (name, s) in files() {
        let Some((code, tests)) = s.split_once("mod tests {\n") else { continue };
        n += 1;
        for what in ["Gfx::new()", "Gfx::after(", "Compositor::new()", "CreateDispatcherQueueController("] {
            bad.extend(tests.match_indices(what).map(|(i, _)| format!("{name}:{}: {what}", code.lines().count() + tests[..i].lines().count() + 1)));
        }
    }
    assert!(n > 60 && bad.is_empty(), "{n} {bad:#?}");
}

/// The signs come from the icon font of Windows. `signs.txt` has what is in it, by
/// https://learn.microsoft.com/windows/apps/design/iconography/segoe-fluent-icons-font. Anything else is an empty box.
#[test]
fn every_sign_is_in_the_font_of_windows() {
    let hex = |s: &str| u32::from_str_radix(s, 16).unwrap();
    let there: Vec<(u32, u32)> = include_str!("signs.txt").split_whitespace().map(|r| r.split_once('-').unwrap_or((r, r))).map(|(a, b)| (hex(a), hex(b))).collect();
    let (mut bad, mut n) = (vec![], 0);
    for (name, s) in code() {
        for part in s.split("\\u{").skip(1) {
            let Ok(c) = u32::from_str_radix(part.split('}').next().unwrap(), 16) else { continue };
            // The private part of Unicode, which every icon font fills as it likes.
            if (0xE000..=0xF8FF).contains(&c) {
                n += 1;
                if !there.iter().any(|r| (r.0..=r.1).contains(&c)) {
                    bad.push(format!("{name}: {c:X}"));
                }
            }
        }
    }
    assert!(n > 100, "{n}");
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The views, and what they are made with.
fn views() -> impl Iterator<Item = (String, String)> {
    code().into_iter().filter(|(name, _)| name.contains("views") || ["ui.rs", "clips.rs"].iter().any(|f| name.ends_with(f)) && name.contains("shell"))
}
/// Every number in `s` that is followed by a weight: that is the size of a text.
fn sizes(s: &str) -> impl Iterator<Item = (usize, f32)> + '_ {
    [", 400", ", 500", ", 600", ", 700"].into_iter().flat_map(move |w| s.match_indices(w)).filter_map(|(i, _)| {
        let from = s[..i].rfind(|c: char| !(c.is_ascii_digit() || c == '.'))? + 1;
        Some((i, s[from..i].parse().ok()?))
    })
}
/// All that is written has one of the sizes that Smooth writes in, so that what came later looks like the rest.
#[test]
fn texts_have_one_scale_of_sizes() {
    const SCALE: [f32; 23] = [9.0, 10.5, 10.8, 11.0, 11.5, 12.0, 12.5, 13.0, 13.5, 14.0, 14.5, 15.0, 16.0, 17.0, 18.0, 19.0, 20.0, 22.0, 24.0, 26.0, 28.0, 30.0, 38.0];
    let (mut n, mut bad) = (0, vec![]);
    for (name, s) in views() {
        for (i, size) in sizes(&s) {
            n += 1;
            if (5.0..100.0).contains(&size) && !SCALE.contains(&size) {
                bad.push(format!("{name}:{}: {size}", s[..i].lines().count()));
            }
        }
    }
    assert!(n > 300 && bad.is_empty(), "{n} {bad:#?}");
}
/// Colours have names, all in one place.
#[test]
fn colours_are_named_in_one_place() {
    let mut bad = vec![];
    // Pointers, the mark and the signs of the weather are pictures, and what the previews show does not come with the program.
    for (name, s) in code().into_iter().filter(|(n, _)| !["color.rs", "mark.rs", "skies.rs", "pointer.rs", "render.rs"].iter().any(|f| n.ends_with(f))) {
        bad.extend(s.match_indices("rgb(0x").map(|(i, _)| format!("{name}:{}", s[..i].lines().count())));
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// All that is on glass hangs on it and would swing with it, on a panel of the bar everything there is. So a function that moves glass
/// has nothing to do with the springs that go too far. Those are for what is small: icons, rings, what hangs on the pointer.
#[test]
fn glass_never_goes_too_far() {
    // The glass itself, the surface it belongs to, and what takes it over the edge of the screen.
    const GLASS: [&str; 8] = [".glass.", "g.move_to(", "g.vanish(", "s.update(", "s.unfold(", "s.come_back(", "c.enter(", "c.leave("];
    const SWING: [&str; 3] = [".follow()", ".bounce()", ".swing()"];
    let (mut n, mut bad) = (0, vec![]);
    for (name, s) in code() {
        let starts: Vec<_> = s.match_indices("fn ").map(|f| f.0).chain([s.len()]).collect();
        for f in starts.windows(2).map(|w| &s[w[0]..w[1]]).filter(|f| GLASS.iter().any(|g| f.contains(g))) {
            n += 1;
            bad.extend(SWING.iter().filter(|w| f.contains(**w)).map(|w| format!("{name}: {} has {w}", f.lines().next().unwrap())));
        }
    }
    assert!(n > 10 && bad.is_empty(), "{n} {bad:#?}");
}
