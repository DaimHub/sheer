//! What the sessions of Claude Code on this computer are up to, as its hooks tell it. Of what is said in them nothing is kept.
use crate::agents::Phase;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Job {
    pub id: String,
    /// The folder it works in.
    pub folder: String,
    pub phase: Phase,
    /// Since when, Unix seconds.
    pub since: i64,
    /// Its own file, which grows as long as something happens.
    pub record: String,
    /// The programs it was started from, the nearest one first.
    pub from: Vec<u32>,
}

/// What a hook has come to say.
#[derive(Clone, Debug, PartialEq)]
pub enum Word {
    Now(Job),
    /// The session with this id has ended.
    Over(String),
}

/// As long as this the same question may come in twice, by two hooks.
const TWICE: i64 = 12;
/// A record that has not grown for so long belongs to a session that was stopped: no hook says so.
const SILENT: i64 = 300;

/// What Claude Code passes to a hook on stdin. `None` when it is nothing that matters here.
pub fn heard(json: &str, now: i64) -> Option<Word> {
    let v: Value = serde_json::from_str(json).ok()?;
    let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default();
    let id = text("session_id").to_string();
    if id.is_empty() {
        return None;
    }
    let phase = match (text("hook_event_name"), text("tool_name"), text("notification_type")) {
        ("SessionEnd", ..) => return Some(Word::Over(id)),
        ("UserPromptSubmit" | "PostToolUse" | "PostToolUseFailure", ..) => Phase::Working,
        ("Stop", ..) => Phase::Done,
        ("PreToolUse", "AskUserQuestion", _) => Phase::Question,
        ("PreToolUse", "ExitPlanMode", _) => Phase::Approval,
        ("Notification", _, "permission_prompt") => Phase::Approval,
        ("Notification", _, "elicitation_dialog" | "elicitation_url_dialog" | "agent_needs_input" | "quota_auto_resume_stale") => Phase::Question,
        // Older versions do not say of what kind it is.
        ("Notification", _, "") if text("message").contains("permission") => Phase::Approval,
        _ => return None,
    };
    Some(Word::Now(Job { id, folder: text("cwd").into(), phase, since: now, record: text("transcript_path").into(), from: vec![] }))
}

impl Job {
    /// The name of its folder.
    pub fn name(&self) -> &str {
        let last = self.folder.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or_default();
        if last.is_empty() {
            "Claude Code"
        } else {
            last
        }
    }
    /// How it is after this word. A question that was heard of a moment ago is still the same one.
    pub fn after(was: Option<&Job>, now: Job) -> Job {
        match was {
            Some(w) if w.phase.waits() && now.phase.waits() && (0..=TWICE).contains(&now.since.saturating_sub(w.since)) => Job { phase: w.phase, since: w.since, ..now },
            _ => now,
        }
    }
    /// How it is when its record was last written to at `grown`. An answer given in the program itself comes with no word: the
    /// record goes on, that is all.
    pub fn seen_at(&self, grown: Option<i64>, now: i64) -> Phase {
        let grown = grown.unwrap_or(self.since).max(self.since);
        match self.phase {
            p if p.waits() && grown.saturating_sub(self.since) > 2 => Phase::Working,
            Phase::Working if now.saturating_sub(grown) > SILENT => Phase::Idle,
            p => p,
        }
    }
}

/// What has changed since the last look that may be worth a word. Of a session heard of for the first time only what it asks.
pub fn news<'a>(was: &[Job], now: &'a [Job]) -> Vec<&'a Job> {
    now.iter()
        .filter(|s| {
            let before = was.iter().find(|b| b.id == s.id);
            match s.phase {
                Phase::Idle | Phase::Working => false,
                p if p.waits() => before.is_none_or(|b| (b.phase, b.since) != (s.phase, s.since)),
                _ => before.is_some_and(|b| (b.phase, b.since) != (s.phase, s.since)),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::slice::from_ref;
    fn say(event: &str, more: &str) -> String {
        format!(r#"{{"session_id":"abc","transcript_path":"C:\\Users\\a\\.claude\\projects\\x\\abc.jsonl","cwd":"C:\\work\\harbour","hook_event_name":"{event}"{more}}}"#)
    }
    fn phase(event: &str, more: &str) -> Option<Phase> {
        match heard(&say(event, more), 1000)? {
            Word::Now(s) => Some(s.phase),
            Word::Over(_) => None,
        }
    }
    fn at(phase: Phase, since: i64) -> Job {
        Job { id: "abc".into(), phase, since, ..Default::default() }
    }

    #[test]
    fn each_hook_has_its_meaning() {
        assert_eq!(phase("UserPromptSubmit", r#","prompt":"private words""#), Some(Phase::Working));
        assert_eq!(phase("Stop", r#","last_assistant_message":"private words""#), Some(Phase::Done));
        assert_eq!(phase("PreToolUse", r#","tool_name":"AskUserQuestion""#), Some(Phase::Question));
        assert_eq!(phase("PreToolUse", r#","tool_name":"ExitPlanMode""#), Some(Phase::Approval));
        assert_eq!(phase("PreToolUse", r#","tool_name":"Bash""#), None, "it may do that by itself");
        assert_eq!(phase("PostToolUse", r#","tool_name":"AskUserQuestion""#), Some(Phase::Working));
        for (kind, p) in [("permission_prompt", Some(Phase::Approval)), ("elicitation_dialog", Some(Phase::Question)), ("idle_prompt", None), ("auth_success", None), ("of tomorrow", None)] {
            assert_eq!(phase("Notification", &format!(r#","notification_type":"{kind}""#)), p, "{kind}");
        }
        assert_eq!(phase("Notification", r#","message":"Claude needs your permission to use Bash""#), Some(Phase::Approval));
        assert_eq!(phase("Notification", r#","message":"Claude is waiting for your input""#), None);
        assert_eq!(heard(&say("SessionEnd", r#","reason":"other""#), 0), Some(Word::Over("abc".into())));
        assert_eq!(heard(r#"{"hook_event_name":"Stop"}"#, 0), None, "of which session?");
    }
    #[test]
    fn nothing_said_in_a_session_is_kept() {
        for (event, more) in [("UserPromptSubmit", r#","prompt":"private words""#), ("Stop", r#","last_assistant_message":"private words""#)] {
            let Some(Word::Now(s)) = heard(&say(event, more), 1000) else { panic!() };
            assert!(!serde_json::to_string(&s).unwrap().contains("private"));
            assert_eq!((s.name(), s.since), ("harbour", 1000));
        }
    }
    #[test]
    fn a_folder_has_a_name() {
        let name = |f: &str| Job { folder: f.into(), ..Default::default() }.name().to_string();
        assert_eq!([name(r"C:\work\harbour\"), name("/home/a/harbour"), name("harbour"), name("C:\\"), name("")], ["harbour", "harbour", "harbour", "C:", "Claude Code"]);
    }
    #[test]
    fn one_question_is_told_once() {
        // The question itself, and six seconds later that it is waiting for an answer.
        let first = at(Phase::Question, 1000);
        let same = Job::after(Some(&first), at(Phase::Approval, 1006));
        assert_eq!((same.phase, same.since), (Phase::Question, 1000));
        assert!(news(from_ref(&first), &[same]).is_empty());
        let next = Job::after(Some(&first), at(Phase::Approval, 1060));
        assert_eq!(news(from_ref(&first), &[next]).len(), 1, "that is another one");
        assert_eq!(Job::after(Some(&first), at(Phase::Done, 1006)).phase, Phase::Done);
    }
    #[test]
    fn it_goes_on_without_a_word() {
        let asks = at(Phase::Approval, 1000);
        assert_eq!(asks.seen_at(Some(1001), 1100), Phase::Approval, "what it asks is written down as well");
        assert_eq!(asks.seen_at(Some(1050), 1100), Phase::Working);
        assert_eq!(asks.seen_at(None, 9000), Phase::Approval);
        let works = at(Phase::Working, 1000);
        assert_eq!(works.seen_at(Some(1200), 1300), Phase::Working);
        assert_eq!(works.seen_at(Some(1200), 1600), Phase::Idle, "stopped, and nobody has said so");
        assert_eq!(at(Phase::Done, 1000).seen_at(Some(1200), 9000), Phase::Done);
    }
    #[test]
    fn only_changes_are_news() {
        let (works, done) = (at(Phase::Working, 1000), at(Phase::Done, 1100));
        assert_eq!(news(from_ref(&works), from_ref(&done)).len(), 1);
        assert!(news(from_ref(&done), from_ref(&done)).is_empty());
        assert!(news(&[], from_ref(&done)).is_empty(), "it was over before anybody listened");
        assert_eq!(news(&[], &[at(Phase::Question, 1000)]).len(), 1);
        assert_eq!(news(&[done], &[at(Phase::Done, 1300)]).len(), 1, "one short answer after the other");
        assert!(news(&[at(Phase::Question, 900)], &[works]).is_empty());
    }
}
