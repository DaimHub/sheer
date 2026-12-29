//! Files from the internet: following them on their way, saying when one has come, and what can be done with it then.
use crate::acts::At;
use crate::app::App;
use crate::jobs::{self, Msg};
use crate::state::*;
use crate::ui::bytes;
use crate::views::topic;
use smooth_core::downloads::{base, Load};
use smooth_core::i18n::{plural, tr};
use smooth_core::stash::StashKind;
use smooth_platform::downloads::{self as os, Event, Got};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

impl App {
    pub fn downloads_dir(&self) -> Option<PathBuf> {
        match self.st.cfg.downloads.folder.trim() {
            "" => os::folder(),
            f => Some(f.into()),
        }
    }
    /// Begin, stop or go to another folder, whatever the settings say now.
    pub fn follow_downloads(&mut self) {
        // Nothing of the one before is to arrive any more.
        self.to.downloads = None;
        self.st.downloads.web = vec![];
        self.gather();
        if self.st.cfg.downloads.follow {
            self.to.downloads = self.downloads_dir().and_then(|dir| os::follow(dir, self.link.post(Msg::Download)));
            self.browses();
        }
    }
    pub fn look_at_downloads(&self) {
        if let Some(dir) = self.downloads_dir() {
            jobs::downloaded(&self.link, dir, self.st.downloads.got.clone());
        }
    }
    pub fn downloaded(&mut self, got: Vec<Got>) {
        self.st.downloads.got = got;
        self.dirty |= topic::DOWNLOADS;
    }
    pub fn download(&mut self, e: Event) {
        if self.to.downloads.is_none() {
            // Said before it was switched off.
            return;
        }
        match e {
            Event::Going(v) => {
                self.st.downloads.web = v;
                self.gather();
            }
            Event::Here(g) => self.has_come(g, None),
        }
    }
    /// Put together what is on its way, from browsers and from the phone.
    pub fn gather(&mut self) {
        let phone = self.st.phone.moving.iter().filter(|(m, _)| !m.out && m.state == smooth_phone::State::Going).map(|(m, since)| Load {
            path: m.path.to_string_lossy().into_owned(),
            name: m.name.clone(),
            done: m.done,
            total: m.size.unwrap_or(0),
            speed: (m.done as f64 / since.elapsed().as_secs_f64().max(0.5)) as u64,
            ..Default::default()
        });
        let d = &mut self.st.downloads;
        let all: Vec<Load> = d.web.iter().cloned().chain(phone).collect();
        if all.len() > d.going.len() {
            d.fresh = Some(Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64));
        }
        d.going = all;
        self.dirty |= topic::DOWNLOADS;
    }
    /// `by`: the phone that has sent it. Somebody did that by hand, so it is always told.
    pub fn has_come(&mut self, g: Got, by: Option<&str>) {
        let d = &mut self.st.downloads;
        d.got.retain(|x| x.path != g.path);
        d.got.insert(0, g.clone());
        self.dirty |= topic::DOWNLOADS;
        if by.is_none() && (!self.st.cfg.downloads.tell || self.quiet()) || self.panel() == Some(&What::Downloads) {
            return;
        }
        // Several of them, one right after the other, share the bar.
        let mut all = vec![g.path.clone()];
        if let Some(v) = self.st.telling().find_map(|t| if let To::Downloads(v) = &t.to { Some(v) } else { None }) {
            all.extend(v.iter().filter(|p| **p != g.path).cloned());
        }
        let (title, body) = match all.len() {
            1 => (base(&g.path).into(), format!("{} · {}", by.map_or_else(|| tr("Downloaded").into(), |by| tr("Received from {}").replace("{}", by)), bytes(g.size))),
            n => (plural(n as u64, "file has come", "files have come"), all.iter().map(|p| base(p)).collect::<Vec<_>>().join(", ")),
        };
        self.say_to(&title, &body, To::Downloads(all), Duration::ZERO);
    }
    /// The user has seen what the bar says about this file, or about all of them.
    pub fn seen(&mut self, path: Option<&str>) {
        self.told(|t| matches!(&t.to, To::Downloads(v) if path.is_none_or(|p| v.iter().any(|x| x == p))));
    }
    /// Whether it is still where it came to. If not, that is said.
    fn is_there(&mut self, path: &str) -> bool {
        let there = Path::new(path).exists();
        if !there {
            self.say(base(path), tr("The file is no longer there"));
            self.look_at_downloads();
        }
        there
    }
    pub fn on_download(&mut self, a: OnDownload, at: At) {
        match &a {
            OnDownload::Open(p) | OnDownload::Reveal(p) | OnDownload::Copy(p) | OnDownload::Delete(p) => self.seen(Some(p)),
            _ => self.seen(None),
        }
        match a {
            OnDownload::Seen => {}
            OnDownload::Show => self.act(Act::Toggle(What::Downloads), at),
            OnDownload::Folder => {
                if let Some(dir) = self.downloads_dir() {
                    self.act(Act::Url(dir.to_string_lossy().into_owned()), at);
                }
            }
            OnDownload::Choose => {
                self.close(false);
                jobs::choose_folder(&self.link, Msg::DownloadFolder);
            }
            OnDownload::Open(p) => {
                if self.is_there(&p) {
                    self.act(Act::Url(p), at);
                }
            }
            OnDownload::Reveal(p) => {
                if self.is_there(&p) {
                    self.act(Act::Reveal(p), at);
                }
            }
            OnDownload::Copy(p) => {
                let what = StashKind::Files(vec![p.clone()]);
                if self.is_there(&p) && self.put(&what) {
                    self.keep(what);
                    self.close(true);
                    self.say(tr("Copied"), base(&p));
                }
            }
            OnDownload::Delete(p) => {
                self.st.downloads.got.retain(|g| g.path != p);
                self.dirty |= topic::DOWNLOADS;
                jobs::recycle(&self.link, p.into(), Msg::DownloadGone);
            }
        }
    }
    pub fn download_gone(&mut self, path: &Path, gone: bool) {
        if !gone && path.exists() {
            self.say(base(&path.to_string_lossy()), tr("The file could not be deleted"));
            self.look_at_downloads();
        }
    }
    pub fn downloads_moved(&mut self, dir: String) {
        let ours = os::folder().is_some_and(|f| f == Path::new(&dir));
        self.st.downloads.got.clear();
        self.set(|c| c.downloads.folder = if ours { String::new() } else { dir });
    }
}
