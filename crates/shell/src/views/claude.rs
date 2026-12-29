//! What Claude wants: a light on its island, and in the panel above it a line for each thing, which leads there.
use super::bar::doing;
use super::home::since;
use crate::state::*;
use crate::ui::*;
use smooth_core::agents::Phase;
use smooth_core::claude::Job;
use smooth_core::color::{hue, ink};
use smooth_core::config::Agents;
use smooth_core::i18n::{plural, tr};
use smooth_core::{rect, Rect};
use smooth_platform::notify::Note;

const ROW: f32 = 60.0;
const MOST: usize = 6;

/// What the island says when there is something to click on, and whether it waits for an answer.
pub fn light(st: &State) -> Option<(String, bool)> {
    match st.claude_wants() {
        (0, 0) => None,
        (0, n) => Some((plural(n as u64, "thing to look at", "things to look at"), false)),
        (1, _) => Some((tr("Waiting for you").into(), true)),
        (n, _) => Some((plural(n as u64, "session waits for you", "sessions wait for you"), true)),
    }
}

enum Line<'a> {
    Job(&'a Job),
    Said(&'a Note),
}
/// What waits comes first, then what there is to look at, and at the end where it is at work.
fn lines(st: &State) -> Vec<Line<'_>> {
    if st.cfg.ai.tell == Agents::Off {
        return vec![];
    }
    let of = |is: fn(Phase) -> bool| st.claude.jobs.iter().flatten().filter(move |t| is(t.phase)).map(Line::Job);
    let over = st.claude_calls().into_iter().filter(|t| !t.phase.waits()).map(Line::Job);
    of(Phase::waits).chain(st.claude.said.iter().map(Line::Said)).chain(over).chain(of(|p| p == Phase::Working)).take(MOST).collect()
}
pub fn height(st: &State) -> f32 {
    lines(st).len() as f32 * ROW
}
pub fn draw(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let new = st.claude_calls();
    for l in lines(st) {
        let r = a.cut_top(ROW);
        let r = rect(r.x, r.y, r.w, ROW - 8.0);
        // What waits for an answer is as bright as it gets, and what is only to be looked at has a tint.
        let (soft, calm) = ((c.accent.alpha(0.16), c.text, c.dim), (c.card, c.text, c.dim));
        let (title, says, at, act, (plate, text, dim)) = match l {
            Line::Job(t) => {
                let look = match (new.iter().any(|n| n.id == t.id), t.phase.waits()) {
                    (true, true) => (hue::AMBER, ink(hue::AMBER), ink(hue::AMBER).alpha(0.74)),
                    (true, false) => soft,
                    _ => calm,
                };
                (t.name(), doing(t.phase), t.since, OnClaude::Go(t.id.clone()), look)
            }
            Line::Said(n) => (n.title.as_str(), n.body.as_str(), n.at, OnClaude::App, soft),
        };
        ui.plate(r, CORNER, plate);
        ui.spot(r, &format!("{title}: {says}"), CORNER, Act::Claude(act));
        let mut q = r.inset(13.0, 0.0);
        let icon = q.cut_left(28.0).center(28.0, 28.0);
        match l {
            Line::Said(n) => ui.sender(n, icon),
            Line::Job(_) => {
                (ui.c.track, ui.c.dim) = if plate == c.card { (c.track, c.dim) } else { (text.alpha(0.13), dim) };
                super::widgets::maker(ui, "Claude", icon);
                ui.c = c;
            }
        }
        q.cut_left(11.0);
        let (when, w) = since(ui, at);
        ui.right(&when, q.cut_right(w), 12.0, 400, if plate == c.card { c.faint } else { dim });
        q.cut_right(8.0);
        ui.text(title, rect(q.x, r.y + 8.0, q.w, 19.0), 14.0, 600, text);
        ui.text(&says.replace('\n', " · "), rect(q.x, r.y + 27.0, q.w, 17.0), 12.0, 400, dim);
    }
}
