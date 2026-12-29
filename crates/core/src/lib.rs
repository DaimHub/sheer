//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod bubble;
pub mod calc;
pub mod call;
pub mod claude;
pub mod codes;
pub mod config;
pub mod convert;
pub mod date;
pub mod desk;
pub mod discord;
pub mod downloads;
pub mod edit;
pub mod every;
pub mod feeds;
pub mod float;
pub mod halves;
pub mod i18n;
pub mod ics;
pub mod imap;
pub mod keys;
pub mod layout;
pub mod looks;
pub mod mail;
pub mod mark;
pub mod memo;
pub mod mime;
pub mod notice;
pub mod pad;
pub mod phone;
pub mod pointer;
pub mod quickadd;
pub mod reading;
pub mod release;
pub mod removal;
pub mod rim;
pub mod search;
pub mod shelf;
pub mod signs;
pub mod skies;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod texts;
pub mod tiles;
pub mod toast;
pub mod tray_menu;
pub mod usage;
pub mod written;

pub use smooth_shapes::{color, geom, rect, Between, Rect};

/// The one place the product name lives.
pub const APP: &str = "Sheer";
/// The version of Smooth this is built on. That of this program is the one in `Cargo.toml`.
pub const BASE: &str = "0.6.0";
/// What the program answers to `--version`. Others of its versions go by this, so it may only get longer at the end.
pub fn says() -> String {
    format!("{APP} {} (Smooth {BASE})", env!("CARGO_PKG_VERSION"))
}
