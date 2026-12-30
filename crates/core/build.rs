//! Packs the languages. The `@` lines of each file stay as they are, because all of them are read to find the language of
//! Windows. The rest is squeezed, with the English texts apart: they are the same in every file. What this copy adds to a
//! language is in the file of the same name in `ours`, and goes behind what the original has.
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::{env, fs};

/// What `every.rs` says about something that comes again. It is understood as well when somebody types it, also in a language
/// that is only on the keyboard, so it stands among the `@` lines too: `@again every {} days = alle {} Tage`.
const AGAIN: [&str; 13] = [
    "every hour",
    "every {} hours",
    "every {} minutes",
    "every day",
    "every {} days",
    "on working days",
    "every {}",
    "every week",
    "every {} weeks",
    "every month",
    "every {} months",
    "every year",
    "every {} years",
];

fn squeeze(lines: &[&str]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec(lines.join("\n").as_bytes(), 10)
}

fn texts(file: &str) -> impl Iterator<Item = (&str, &str)> {
    file.lines().filter(|l| !l.starts_with('@')).filter_map(|l| l.split_once(" = "))
}

fn main() {
    println!("cargo:rerun-if-changed=src/lang");
    let out = env::var("OUT_DIR").expect("cargo says where to");
    let write = |name: String, what: &[u8]| fs::write(Path::new(&out).join(name), what).expect("the packed languages can be written");
    let mut files: Vec<_> = fs::read_dir("src/lang").expect("src/lang").flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|x| x == "txt")).collect();
    files.sort();
    let whole = |p: &Path| {
        let ours = p.with_file_name("ours").join(p.file_name().unwrap_or_default());
        let own = if ours.exists() { fs::read_to_string(ours).expect("a language is UTF-8") } else { String::new() };
        // The `@` lines first, those of both.
        let all = fs::read_to_string(p).expect("a language is UTF-8") + "\n" + &own;
        let (head, texts): (Vec<_>, Vec<_>) = all.lines().filter(|l| !l.is_empty()).partition(|l| l.starts_with('@'));
        [head, texts].concat().join("\n")
    };
    let files: Vec<_> = files.iter().map(|p| (p.file_stem().unwrap_or_default().to_string_lossy(), whole(p))).collect();

    let mut keys = vec![];
    let mut seen = HashSet::new();
    for (_, all) in &files {
        keys.extend(texts(all).map(|(key, _)| key).filter(|k| seen.insert(*k)));
    }
    write("keys".into(), &squeeze(&keys));
    for (code, all) in &files {
        let own: HashMap<_, _> = texts(all).collect();
        let again = AGAIN.iter().map(|k| format!("@again {k} = {}", own.get(k).unwrap_or(k)));
        let head: Vec<_> = all.lines().take_while(|l| l.starts_with('@')).map(String::from).chain(again).collect();
        write(format!("{code}.head"), head.join("\n").as_bytes());
        // A text that is missing leaves its line empty. English has none at all.
        let lines: Vec<_> = keys.iter().map(|k| own.get(k).map_or("", |v| v.trim())).collect();
        write(format!("{code}.texts"), &if own.is_empty() { vec![] } else { squeeze(&lines) });
    }
}
