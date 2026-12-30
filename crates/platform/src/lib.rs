//! Everything the shell asks of Windows, one module per feature.
//!
//! Slow or blocking calls run on worker threads and report back through a `Post` closure.
//! Nothing here knows about the interface.
pub mod agents;
pub mod apps;
pub mod ask;
pub mod audio;
pub mod badges;
pub mod beat;
pub mod calendars;
pub mod calls;
pub mod clipboard;
pub mod copilot;
mod counters;
pub mod desk;
pub mod desks;
pub mod discord;
pub mod downloads;
pub mod drives;
pub mod files;
pub mod float;
pub mod glide;
mod gpu;
mod headset;
pub mod hotspot;
pub mod image;
pub mod indicator;
pub mod jumps;
pub mod keyboard;
pub mod keys;
pub mod mail;
pub mod media;
pub mod net;
pub mod night;
pub mod notify;
pub mod opencode;
pub mod place;
pub mod pointer;
pub mod power;
pub mod privacy;
pub mod rim;
pub mod seal;
pub mod signin;
pub mod sqlite;
pub mod stats;
pub mod taskbar;
pub mod tiles;
pub mod tray;
pub mod util;
pub mod vault;
pub mod vpn;
pub mod wallpaper;
pub mod web;
pub mod wins;
pub mod written;

use std::sync::Arc;

/// How a worker thread reports back.
pub type Post<T> = Arc<dyn Fn(T) + Send + Sync>;

pub use windows::core::{Error, Result};
