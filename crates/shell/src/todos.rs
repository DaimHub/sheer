//! What is to be done: writing it down, putting it off, and speaking up when it is time.
use crate::acts::At;
use crate::app::{App, Tick};
use crate::state::*;
use crate::views::{todo as view, topic};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::i18n::{plural, tr};
use smooth_core::quickadd;
use smooth_core::store::{self, OwnEvent, Todo};
use std::time::Duration;
use windows::Win32::UI::WindowsAndMessaging::MB_ICONASTERISK;

/// How much longer than a notification the bar speaks of something that was asked for.
const LONGER: Duration = Duration::from_secs(10);

impl App {
    pub fn on_todo(&mut self, t: OnTodo, at: At) {
        match t {
            OnTodo::Show => {
                if self.panel() != Some(&What::Home) {
                    self.st.tab = Tab::Todo;
                    // Whoever looks at the list has seen what is late in it.
                    self.on_todo(OnTodo::Seen(None), at);
                }
                self.act(Act::Toggle(What::Home), at);
            }
            OnTodo::Add(text) => {
                let Some(t) = view::read(&self.st, &text) else { return };
                let (title, about) = (t.text.clone(), view::about(&self.st, &t));
                self.st.todos.push(t);
                self.todos_moved();
                self.close(true);
                self.say_to(&title, if about.is_empty() { tr("Added to the list") } else { &about }, To::Todo(None), Duration::ZERO);
            }
            OnTodo::Later(i, to) => self.with_todo(i, |t| t.put_off(to)),
            OnTodo::Seen(which) => {
                // None of this changes their order.
                for i in which.map_or_else(|| self.st.calling(), |i| vec![i]) {
                    self.with_todo(i, |t| {
                        if let Some(b) = &mut t.bell {
                            b.seen = true;
                        }
                    });
                }
            }
            OnTodo::Edit(i) => {
                let Some(text) = self.st.todos.get(i).map(|t| t.text.clone()) else { return };
                self.set_field(Some(Field::Todo));
                self.st.drafts.insert(Field::Todo, TextBox::new(&text));
                self.st.editing = Some(i);
                self.dirty |= topic::EDIT;
            }
            OnTodo::Every(i, unit) => {
                let now = self.st.now;
                self.with_todo(i, |t| t.repeat(unit, now));
            }
            OnTodo::Hourly(i) => {
                let now = self.st.now;
                self.with_todo(i, |t| t.hourly(now));
            }
            OnTodo::Plain(i) => self.with_todo(i, |t| t.bell = None),
        }
    }
    fn with_todo(&mut self, i: usize, f: impl FnOnce(&mut Todo)) {
        if let Some(t) = self.st.todos.get_mut(i) {
            f(t);
            self.todos_moved();
        }
    }
    /// Their times are different now, and so may be their order.
    fn todos_moved(&mut self) {
        let today = self.st.today();
        store::sort(&mut self.st.todos, today);
        self.todos_changed();
    }
    pub fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS | topic::AGENDA;
        self.stop_editing();
        // It was about one that may be done, or elsewhere in the list.
        self.told(|t| matches!(t.to, To::Todo(Some(_))));
    }
    /// What was to be changed stays as it was.
    pub fn stop_editing(&mut self) {
        if self.st.editing.take().is_some() {
            self.st.drafts.insert(Field::Todo, TextBox::default());
            self.dirty |= topic::EDIT;
        }
    }
    /// Enter in the field above the list, or in the one below the calendar.
    pub fn write_down(&mut self, f: Field) {
        let text = self.st.draft(f).to_string();
        if f == Field::Todo {
            let Some(new) = view::read(&self.st, &text) else { return };
            match self.st.editing.take().and_then(|i| self.st.todos.get_mut(i)) {
                Some(t) => {
                    t.text = new.text;
                    // A new time, or it keeps the one it has.
                    if new.bell.is_some() {
                        (t.day, t.bell, t.done) = (new.day, new.bell, false);
                    }
                }
                None => self.st.todos.push(new),
            }
            self.todos_moved();
        } else {
            // On another day's page a day has to be named only to mean a different one.
            let Some(e) = quickadd::parse(&text, self.st.now, self.st.day) else { return };
            self.st.own.push(OwnEvent { title: e.title, start: e.day.at(e.minutes.unwrap_or(0)), every: e.every });
            self.events_changed();
            self.written = Some(self.st.own.len() - 1);
        }
        self.st.drafts.insert(f, TextBox::default());
        self.dirty |= topic::EDIT;
    }

    /// Every minute: is it time for something? `was` is the last time it was asked.
    pub fn remind(&mut self, was: i64) {
        let now = self.st.now;
        if Date::of(was) != Date::of(now) {
            self.tidy();
        }
        // Not while somebody is changing one, it would take the text out of the field.
        if self.st.editing.is_none() {
            let mut moved = false;
            for t in &mut self.st.todos {
                moved |= t.catch_up(now);
            }
            if moved {
                self.todos_moved();
            }
        }
        // Somebody may have put the clock back.
        self.told = self.told.min(now);
        if self.quiet() {
            // It is said when that is over. Until then the bar shows it without a word.
            return;
        }
        let last = std::mem::replace(&mut self.told, now);
        let fresh: Vec<usize> = self.st.calling().into_iter().filter(|i| self.st.todos[*i].at().is_some_and(|at| at > last)).collect();
        let (title, body, one) = match fresh[..] {
            [] => return,
            [i] => (self.st.todos[i].text.clone(), view::about(&self.st, &self.st.todos[i]), Some(i)),
            _ => (plural(fresh.len() as u64, "reminder", "reminders"), fresh.iter().map(|i| self.st.todos[*i].text.as_str()).collect::<Vec<_>>().join(" · "), None),
        };
        unsafe {
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
        }
        self.say_to(&title, &body, To::Todo(one), LONGER);
    }
}
