// SPDX-License-Identifier: Apache-2.0
//! Shared app state and the actions that change it.

use crate::{files, options::Options};
use birdiebeat_core::{
    achievements::Def,
    import, sample,
    store::{State, Store},
    Analysis, LengthUnit, Library, RoundScore, Shot, Theme,
};
use birdiebeat_sync::{Progress, Session};
use chrono::{Datelike, Local, NaiveDate};
use dioxus::prelude::*;
use std::{path::PathBuf, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Today,
    Clubs,
    Rounds,
    Awards,
    Coach,
    Settings,
    Sync,
}

impl Screen {
    pub const TABS: [Screen; 5] = [Screen::Today, Screen::Clubs, Screen::Rounds, Screen::Awards, Screen::Coach];

    pub fn name(self) -> &'static str {
        match self {
            Screen::Today => "Today",
            Screen::Clubs => "Clubs",
            Screen::Rounds => "Rounds",
            Screen::Awards => "Awards",
            Screen::Coach => "Coach",
            Screen::Settings => "Settings",
            Screen::Sync => "Portal sync",
        }
    }

    pub fn from_name(name: &str) -> Option<Screen> {
        [Screen::Settings, Screen::Sync].into_iter().chain(Screen::TABS).find(|s| {
            s.name().split(' ').next().is_some_and(|n| n.eq_ignore_ascii_case(name))
                || (*s == Screen::Sync && name == "sync")
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub good: bool,
    pub title: String,
    pub text: String,
}

#[derive(Clone, PartialEq)]
pub enum Work {
    Idle,
    SigningIn,
    Fetching(Progress),
}

/// Where a detail view opens from, so it can grow out of the row that was pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Origin {
    pub top: f64,
    pub height: f64,
}

#[derive(Clone, Copy)]
pub struct App {
    pub library: Signal<Arc<Library>>,
    pub state: Signal<State>,
    pub analysis: Memo<Arc<Analysis>>,
    pub screen: Signal<Screen>,
    pub day: Signal<Option<NaiveDate>>,
    pub club: Signal<Option<String>>,
    pub round: Signal<Option<String>>,
    pub award: Signal<Option<&'static str>>,
    pub origin: Signal<Option<Origin>>,
    pub sample: Signal<bool>,
    pub importing: Signal<bool>,
    pub notice: Signal<Option<Notice>>,
    pub unlocks: Signal<Vec<&'static Def>>,
    /// How many awards the last import earned.
    pub fresh_awards: Signal<usize>,
    pub theme: Signal<Option<Theme>>,
    pub reduced_motion: Signal<bool>,
    pub tour: Signal<bool>,
    /// The sync outlives its screen, so what it is doing is kept here.
    pub work: Signal<Work>,
    pub session: Signal<Option<Session>>,
    store: CopyValue<Store>,
    data_dir: CopyValue<PathBuf>,
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

impl App {
    pub fn create(options: &Options) -> App {
        let dir = options.data_dir.clone().unwrap_or_else(files::data_dir);
        let store = if options.sample { Store::memory() } else { Store::at(&dir) };
        let mut state = if options.sample { State::default() } else { store.load_state() };
        let library = match (options.sample, options.scores) {
            (true, true) => sample::library_with_scores(today()),
            (true, false) => sample::library(today()),
            _ => store.load_library(),
        };
        state.refresh(&library, today());
        for award in state.awards.values_mut() {
            award.seen = true;
        }
        let library = Signal::new(Arc::new(library));
        let screen = options.screen.unwrap_or(Screen::Today);
        let open = options.open.clone();
        let app = App {
            library,
            state: Signal::new(state),
            analysis: Memo::new(move || Arc::new(Analysis::shared(library()))),
            screen: Signal::new(screen),
            day: Signal::new(None),
            club: Signal::new(open.clone().filter(|_| screen == Screen::Clubs)),
            round: Signal::new(None),
            award: Signal::new(None),
            origin: Signal::new(None),
            sample: Signal::new(options.sample),
            importing: Signal::new(false),
            notice: Signal::new(None),
            unlocks: Signal::new(Vec::new()),
            fresh_awards: Signal::new(0),
            theme: Signal::new(options.theme),
            reduced_motion: Signal::new(false),
            tour: Signal::new(options.tour),
            work: Signal::new(Work::Idle),
            session: Signal::new(None),
            store: CopyValue::new(store),
            data_dir: CopyValue::new(dir),
        };
        if let (Screen::Rounds, Some(name)) = (screen, open) {
            let id = app.analysis.peek().sessions.iter().rev().find(|s| s.title() == name).map(|s| s.id.clone());
            let mut round = app.round;
            round.set(id);
        }
        app
    }

    pub fn unit(&self) -> LengthUnit {
        self.state.read().settings.unit
    }

    pub fn data_dir(&self) -> PathBuf {
        self.data_dir.read().clone()
    }

    /// The day on show: the chosen one, else today, else the last day with swings.
    pub fn shown_day(&self) -> NaiveDate {
        let analysis = self.analysis.read();
        self.day.read().unwrap_or_else(|| {
            let now = today();
            if analysis.day(now).swings > 0 {
                now
            } else {
                analysis.latest_day().unwrap_or(now)
            }
        })
    }

    pub fn go(&mut self, screen: Screen) {
        self.club.set(None);
        self.round.set(None);
        self.award.set(None);
        self.origin.set(None);
        self.screen.set(screen);
        crate::ui::scroll_to_top();
    }

    pub fn open_club(&mut self, name: &str, origin: Option<Origin>) {
        self.screen.set(Screen::Clubs);
        self.origin.set(origin);
        self.club.set(Some(name.to_string()));
        crate::ui::scroll_to_top();
    }

    pub fn open_round(&mut self, id: &str, origin: Option<Origin>) {
        self.screen.set(Screen::Rounds);
        self.origin.set(origin);
        self.round.set(Some(id.to_string()));
        crate::ui::scroll_to_top();
    }

    /// Leaves a detail view. Returns false when there is none.
    pub fn back(&mut self) -> bool {
        if self.award.peek().is_some() {
            self.award.set(None);
        } else if self.club.peek().is_some() {
            self.club.set(None);
        } else if self.round.peek().is_some() {
            self.round.set(None);
        } else if *self.screen.peek() == Screen::Sync {
            self.screen.set(Screen::Settings);
        } else {
            return false;
        }
        true
    }

    pub fn edit(&mut self, change: impl FnOnce(&mut State)) {
        change(&mut self.state.write());
        self.settle(false);
        self.save_state();
    }

    /// Re-runs the rules after a change and queues the unlock scene for new awards.
    fn settle(&mut self, celebrate: bool) {
        let library = self.library.peek().clone();
        let fresh = self.state.write().refresh(&library, today());
        if celebrate && !fresh.is_empty() {
            let mut fresh = fresh;
            fresh.sort_by_key(|d| std::cmp::Reverse(d.tier));
            self.fresh_awards.set(fresh.len());
            fresh.truncate(crate::screens::unlock::SCENES);
            self.unlocks.set(fresh);
        }
        for award in self.state.write().awards.values_mut() {
            award.seen = true;
        }
    }

    fn save_state(&mut self) {
        let saved = self.store.peek().save_state(&self.state.peek());
        if let Err(e) = saved {
            self.tell(false, "Not saved", &e.to_string());
        }
    }

    pub fn tell(&mut self, good: bool, title: &str, text: &str) {
        self.notice.set(Some(Notice { good, title: title.into(), text: text.into() }));
    }

    pub async fn import_file(self) {
        let Some(bytes) = files::pick_csv().await else { return };
        self.import_bytes(bytes).await;
    }

    pub async fn import_bytes(mut self, bytes: Vec<u8>) {
        self.importing.set(true);
        self.notice.set(None);
        let parsed = tokio::task::spawn_blocking(move || import::parse_csv(&bytes)).await;
        match parsed {
            Ok(Ok(parsed)) => {
                self.leave_sample();
                let report = self.add(parsed.shots, Vec::new());
                let mut text = match (report.added, report.already_had) {
                    (0, n) => format!("All {} shots were already here.", count(n)),
                    (n, 0) => format!("{} shots added.", count(n)),
                    (n, m) => format!("{} shots added. {} were already here.", count(n), count(m)),
                };
                if parsed.skipped > 0 {
                    text += &format!(" {} rows had no readable date and were left out.", count(parsed.skipped));
                }
                self.tell(true, if report.added > 0 { "Import finished" } else { "Nothing new" }, &text);
                self.day.set(None);
                if report.added > 0 {
                    self.go(Screen::Today);
                }
            }
            Ok(Err(e)) => self.tell(false, "That file could not be imported", &e.to_string()),
            Err(_) => self.tell(
                false,
                "That file could not be imported",
                "Reading it stopped part-way. Your saved data is unchanged.",
            ),
        }
        self.importing.set(false);
    }

    pub fn add(&mut self, shots: Vec<Shot>, scores: Vec<RoundScore>) -> birdiebeat_core::MergeReport {
        let mut library = (**self.library.peek()).clone();
        let report = library.merge(shots);
        library.merge_scores(scores);
        let saved = self.store.peek().save_library(&library);
        if let Err(e) = saved {
            self.tell(false, "Not saved", &e.to_string());
        }
        self.library.set(Arc::new(library));
        self.settle(true);
        self.save_state();
        report
    }

    pub fn start_sample(&mut self) {
        let library = sample::library(today());
        let mut state = State::default();
        state.settings.theme = self.state.peek().settings.theme;
        state.settings.unit = self.state.peek().settings.unit;
        self.store.set(Store::memory());
        self.library.set(Arc::new(library));
        self.state.set(state);
        self.sample.set(true);
        self.day.set(None);
        self.settle(false);
        self.go(Screen::Today);
    }

    /// Drops the made-up rounds and returns to the saved data.
    pub fn leave_sample(&mut self) {
        if !*self.sample.peek() {
            return;
        }
        let store = Store::at(self.data_dir());
        self.library.set(Arc::new(store.load_library()));
        self.state.set(store.load_state());
        self.store.set(store);
        self.sample.set(false);
        self.day.set(None);
        self.go(Screen::Today);
    }

    pub fn erase(&mut self) {
        let erased = self.store.peek().erase();
        if let Err(e) = erased {
            self.tell(false, "Not everything was deleted", &e.to_string());
            return;
        }
        birdiebeat_sync::forget_session(&self.data_dir());
        self.session.set(None);
        self.library.set(Arc::new(Library::default()));
        self.state.set(State::default());
        self.day.set(None);
        self.go(Screen::Today);
    }
}

pub fn count(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn percent(rate: f64) -> String {
    format!("{:.0}%", rate * 100.0)
}

/// "18 Jun", with the year when it is not this one.
pub fn short_date(day: NaiveDate) -> String {
    if day.year() == today().year() {
        day.format("%-d %b").to_string()
    } else {
        day.format("%-d %b %Y").to_string()
    }
}

/// "Today", "Yesterday", a weekday within the last week, or a date.
pub fn friendly_day(day: NaiveDate) -> String {
    match (today() - day).num_days() {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=6 => day.format("%A").to_string(),
        _ => short_date(day),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_get_separators() {
        for (n, text) in [(0, "0"), (999, "999"), (1000, "1,000"), (1234567, "1,234,567")] {
            assert_eq!(count(n), text);
        }
    }

    #[test]
    fn screens_are_found_by_name() {
        for screen in Screen::TABS {
            assert_eq!(Screen::from_name(&screen.name().to_lowercase()), Some(screen));
        }
        assert_eq!(Screen::from_name("sync"), Some(Screen::Sync));
        assert_eq!(Screen::from_name("nowhere"), None);
    }
}
