//! Claude: hearing that it wants something, saying so, and going there.
use crate::app::{App, Tick};
use crate::jobs as work;
use crate::state::*;
use crate::views::topic;
use crate::win::{call, Call};
use smooth_core::agents::Phase;
use smooth_core::claude::{heard, news, Job, Word};
use smooth_core::config::{Agents, Island};
use smooth_core::i18n::tr;
use smooth_core::store::write_atomic;
use smooth_platform::notify::Note;
use smooth_platform::{util, wins};
use std::io::Read;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How Claude Code calls this program.
pub const HOOK: &str = "--claude-hook";
/// Whoever has touched nothing for so many seconds may not be there.
const AWAY: u32 = 30;
/// A session in the app can be heard of twice, by its hook and by a notification of the app.
const TWICE: Duration = Duration::from_secs(10);

/// Where the hooks leave word, a file for each session.
pub fn folder() -> PathBuf {
    util::data_dir().join("claude")
}

/// The hook itself: write down how the session is, and wake the running copy. Nothing is said to Claude Code.
pub fn hook() {
    let mut json = vec![];
    let _ = std::io::stdin().lock().take(64 << 20).read_to_end(&mut json);
    let (id, now) = match heard(&String::from_utf8_lossy(&json), util::now()) {
        Some(Word::Now(t)) => (t.id.clone(), Some(Job { from: util::callers(), ..t })),
        Some(Word::Over(id)) => (id, None),
        None => return,
    };
    let file = folder().join(format!("{:016x}.json", work::hash(&id)));
    match now {
        Some(t) => {
            let was = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice::<Job>(&b).ok());
            let _ = std::fs::create_dir_all(folder());
            let _ = serde_json::to_vec(&Job::after(was.as_ref(), t)).map(|b| write_atomic(&file, &b));
        }
        None => drop(std::fs::remove_file(&file)),
    }
    call(Call::Claude);
}

/// The sessions there are, the last word first. One whose program is gone has ended without a word.
pub fn jobs() -> Vec<Job> {
    let (up, now) = (util::parents(), util::now());
    let lives = |t: &Job| match t.from[..] {
        [] => true,
        [own] => up.contains_key(&own),
        // Its number may be somebody else's by now, but not with the same one above it.
        [own, above, ..] => up.get(&own) == Some(&above),
    };
    let mut all = vec![];
    for f in std::fs::read_dir(folder()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")) {
        // Read while it is being written, it is there the next time.
        let Some(t) = std::fs::read(&f).ok().and_then(|b| serde_json::from_slice::<Job>(&b).ok()) else { continue };
        if !lives(&t) {
            let _ = std::fs::remove_file(&f);
            continue;
        }
        let grown = Some(&t.record).filter(|r| !r.is_empty()).and_then(|r| work::age(r.as_ref()));
        all.push(Job { phase: t.seen_at(grown, now), ..t });
    }
    all.sort_by_key(|t| (std::cmp::Reverse(t.since), t.id.clone()));
    all
}

impl App {
    pub fn on_claude(&mut self, c: OnClaude) {
        match c {
            OnClaude::Limits(to) => {
                let done = if to == Claude::Code { crate::install::claude_setup() } else { crate::install::claude_undo() };
                match &done {
                    Ok(()) if to == Claude::Code => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Ok(()) => {}
                    Err(e) => self.say(tr("That did not work"), e),
                }
                if done.is_ok() || to == Claude::Off {
                    self.set(|c| c.ai.claude = to != Claude::Off);
                }
                self.after(Tick::Limits, 0);
                self.st.claude_ready = crate::install::claude_ready();
            }
            OnClaude::Listen(on) => {
                match if on { crate::install::claude_listen() } else { crate::install::claude_hush() } {
                    Ok(()) if on => self.say("Claude Code", tr("Connected. It says when it needs you.")),
                    Ok(()) => {}
                    Err(e) => self.say(tr("That did not work"), &e),
                }
                self.st.claude.tells = crate::install::claude_tells();
                self.after(Tick::Claude, 0);
            }
            OnClaude::Go(id) => self.go_to_job(&id),
            OnClaude::App => {
                if let Some(id) = self.st.claude_app().map(|a| a.id.clone()) {
                    self.st.claude.said.clear();
                    self.show(&id);
                }
            }
        }
        self.dirty |= topic::VIEW | topic::LIMITS;
    }

    /// Ask again how it is going, for as long as there is something to be seen of it.
    pub fn look_at_claude(&mut self) {
        if self.st.cfg.ai.tell == Agents::Off {
            self.st.claude = AtWork { tells: self.st.claude.tells, ..Default::default() };
            self.dirty |= topic::LIMITS;
            return;
        }
        self.been_at_claude();
        work::claude(&self.link);
        let (waits, more) = self.st.claude_wants();
        let works = self.st.claude.jobs.iter().flatten().any(|t| t.phase == Phase::Working);
        let open = matches!(self.panel(), Some(What::Widget(Island::Ai)));
        match (waits + more > 0 || open, works) {
            (true, _) => self.after(Tick::Claude, 2000),
            (_, true) => self.after(Tick::Claude, 15_000),
            _ => self.with_the_minute(Tick::Claude),
        }
    }

    /// Sessions have moved on. What matters most is told, unless the user has it in front of them.
    pub fn claude(&mut self, now: Vec<Job>) {
        if self.st.cfg.ai.tell == Agents::Off || self.st.claude.jobs.as_ref() == Some(&now) {
            return;
        }
        let c = &mut self.st.claude;
        c.seen.retain(|s| now.iter().any(|t| (&t.id, t.since) == (&s.0, s.1)));
        let was = c.jobs.replace(now);
        self.dirty |= topic::LIMITS;
        self.been_at_claude();
        // Soon it may be over again.
        self.after(Tick::Claude, 2000);
        let (Some(was), Some(now)) = (was, &self.st.claude.jobs) else { return };
        let mut fresh = news(&was, now);
        fresh.retain(|t| t.phase.wanted(self.st.cfg.ai.tell) && !self.st.claude.seen.contains(&(t.id.clone(), t.since)));
        let Some(t) = fresh.into_iter().max_by_key(|t| t.phase.waits()).cloned() else { return };
        // The app may have been quicker to say so.
        let twice = self.in_claude_app(&t) && self.st.claude.told.is_some_and(|at| at.elapsed() < TWICE);
        if twice || self.quiet() {
            return;
        }
        self.st.claude.told = Some(Instant::now());
        let app = self.st.claude_app().map_or(String::new(), |a| a.id.clone());
        self.say_as("Claude Code", app, t.name(), crate::views::bar::doing(t.phase), To::Job(t.id.clone()), Duration::ZERO);
    }
    /// A notification of the Claude app counts until somebody goes there. Is it still to be told?
    pub fn claude_said(&mut self, n: &Note) -> bool {
        if self.st.cfg.ai.tell == Agents::Off || !self.st.claude_sent(n) {
            return true;
        }
        let told = self.st.claude.told.is_some_and(|at| at.elapsed() < TWICE);
        self.st.claude.told = Some(Instant::now());
        self.st.claude.said.insert(0, n.clone());
        self.been_at_claude();
        self.after(Tick::Claude, 2000);
        self.dirty |= topic::LIMITS;
        !told
    }

    fn in_claude_app(&self, t: &Job) -> bool {
        let app = self.st.claude_app().map(|a| a.id.as_str());
        self.st.wins.iter().any(|w| t.from.contains(&w.pid) && self.st.owner.get(&w.hwnd).map(|o| o.as_str()) == app)
    }
    /// Whatever Claude wants in the window in front has been seen, if there is somebody to see it.
    pub fn been_at_claude(&mut self) {
        let st = &mut self.st;
        if st.claude.said.is_empty() && st.claude.jobs.iter().flatten().next().is_none() || util::idle_seconds() > AWAY {
            return;
        }
        let Some(w) = st.wins.iter().find(|w| w.hwnd == st.active) else { return };
        let app = st.claude_app().map(|a| a.id.clone());
        let before = (st.claude.said.len(), st.claude.seen.len());
        if app.is_some() && st.owner.get(&w.hwnd) == app.as_ref() {
            st.claude.said.clear();
        }
        let there = st.claude.jobs.iter().flatten().filter(|t| t.from.contains(&w.pid) && !matches!(t.phase, Phase::Idle | Phase::Working));
        let there: Vec<_> = there.map(|t| (t.id.clone(), t.since)).collect();
        st.claude.seen.extend(there);
        if before != (st.claude.said.len(), st.claude.seen.len()) {
            self.dirty |= topic::LIMITS;
        }
    }
    /// Bring the window forward in which this session runs.
    fn go_to_job(&mut self, id: &str) {
        self.told(|t| t.to == To::Job(id.into()));
        let Some(t) = self.st.claude.jobs.iter().flatten().find(|t| t.id == id).cloned() else { return };
        self.st.claude.seen.insert((t.id.clone(), t.since));
        let all = |is: &dyn Fn(&wins::Win) -> bool| self.st.wins.iter().filter(|w| is(w)).map(|w| w.hwnd).collect::<Vec<_>>();
        let own = t.from.iter().map(|p| all(&|w| w.pid == *p)).find(|v| !v.is_empty());
        // Windows can hand a console over to a terminal, which then has nothing to do with what runs in it.
        let found = own.unwrap_or_else(|| all(&|w| util::file_stem(&w.exe).eq_ignore_ascii_case("WindowsTerminal")));
        match smooth_core::tasks::to_show(&found, self.st.active) {
            Some(w) => {
                self.close(false);
                wins::activate(w);
            }
            None => self.say(t.name(), tr("Its window was not found")),
        }
    }
}
