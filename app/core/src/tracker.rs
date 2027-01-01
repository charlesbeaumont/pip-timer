use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use jiff::civil::{Date, Weekday};
use jiff::tz::TimeZone;
use jiff::ToSpan;
use serde::Serialize;

use crate::entry::{at_minute, minute_of_day, zoned};
use crate::{category, Category, CategoryEdit, Entry, EntryEdit, Result, Store};

pub const MINIMUM_SESSION_MS: i64 = 30_000;
pub const HEARTBEAT_MS: i64 = 10_000;

/// Longest two places' clocks can be apart, with room to spare.
const ZONES_APART_MS: i64 = 2 * 86_400_000;

/// What Pip remembers on this device outside the database.
pub trait Settings: Send {
    /// The id of the running timer, when this device started it.
    fn own_timer(&self) -> Option<String>;
    fn set_own_timer(&mut self, id: Option<&str>);
    fn last_alive_at(&self) -> Option<i64>;
    fn set_last_alive_at(&mut self, at: Option<i64>);
    fn last_category(&self) -> Option<String>;
    fn set_last_category(&mut self, id: &str);
}

/// Time per category id.
pub type Totals = BTreeMap<String, i64>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Day {
    pub date: Date,
    pub totals: Totals,
}

/// The part of an entry within one day. Minutes count from midnight.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Block {
    pub id: String,
    pub category: String,
    /// Where the whole entry starts and ends. No end while its timer runs.
    pub start: u16,
    pub end: Option<u16>,
    pub from: u16,
    pub to: u16,
    pub time: i64,
}

/// The clock and calendar this device is set to.
#[derive(Clone, Debug)]
pub struct Place {
    pub zone: TimeZone,
    pub week_starts: Weekday,
}

impl Place {
    pub fn today(&self, now: i64) -> Date {
        zoned(now, &self.zone).date()
    }
}

/// The question what to do with time the user was away. Always about one timer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prompt {
    pub entry_id: String,
    pub gap_start: i64,
    /// Polls in a row that found the user active since it was asked.
    active_polls: u32,
}

/// A minute of them. Less can be the Mac waking up by itself, or the click that answers.
const BACK_AT_WORK_POLLS: u32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    StopAtGap,
    /// Also when the user closes the prompt without choosing.
    Continue,
    StopAndResume,
}

/// The running timer and the rules around it.
pub struct Tracker {
    store: Arc<Store>,
    settings: Box<dyn Settings>,
    active: Option<Entry>,
    categories: Vec<Category>,
    /// Set when Pip died while its own timer ran, until the user says what to
    /// do with the time since. Ending the timer before that ends it here.
    last_alive_before_crash: Option<i64>,
    prompt: Option<Prompt>,
    /// How entries were before each change since launch. None when it was added.
    undo: Vec<(String, Option<Entry>)>,
}

impl Tracker {
    pub fn new(store: Arc<Store>, settings: Box<dyn Settings>) -> Result<Self> {
        let mut tracker = Tracker { store, settings, active: None, categories: Vec::new(), last_alive_before_crash: None, prompt: None, undo: Vec::new() };
        tracker.refresh()?;
        if tracker.started_here() {
            tracker.last_alive_before_crash = tracker.settings.last_alive_at().or(tracker.active.as_ref().map(|e| e.started_at));
        }
        Ok(tracker)
    }

    /// The running timer, wherever it was started.
    pub fn active(&self) -> Option<&Entry> {
        self.active.as_ref()
    }

    /// Only the device that started a timer asks about idle time, sleep and crashes.
    pub fn started_here(&self) -> bool {
        self.active.as_ref().is_some_and(|e| self.settings.own_timer().as_ref() == Some(&e.id))
    }

    pub fn last_alive_before_crash(&self) -> Option<i64> {
        self.last_alive_before_crash
    }

    /// The categories to choose from.
    pub fn categories(&self) -> impl Iterator<Item = &Category> {
        self.categories.iter().filter(|c| !c.removed)
    }

    /// With the removed ones, which old entries can still have.
    pub fn all_categories(&self) -> &[Category] {
        &self.categories
    }

    pub fn category_of(&self, entry: &Entry) -> Option<&Category> {
        self.categories.iter().find(|c| c.id == entry.category)
    }

    /// The category of an entry can be missing for a moment while devices sync.
    pub fn name_of(&self, entry: &Entry) -> String {
        self.category_of(entry).map_or(&entry.category, |c| &c.name).clone()
    }

    pub fn last_category(&self) -> Option<&Category> {
        let last = self.settings.last_category()?;
        self.categories().find(|c| c.id == last)
    }

    // MARK: Timer

    pub fn start(&mut self, category: &str, place: &Place, now: i64) -> Result<()> {
        let same = self.active.as_ref().is_some_and(|e| e.category == category);
        if same && self.last_alive_before_crash.is_none() {
            return Ok(());
        }
        self.edit(|t| {
            t.end_now(now)?;
            let entry = t.store.start(category, now, &place.zone, now)?;
            t.settings.set_own_timer(Some(&entry.id));
            t.settings.set_last_category(category);
            t.is_alive(now);
            Ok(())
        })
    }

    pub fn stop(&mut self, now: i64) -> Result<()> {
        self.edit(|t| t.end_now(now))
    }

    /// Call every `HEARTBEAT_MS`. Tells the next launch until when Pip surely ran.
    pub fn heartbeat(&mut self, now: i64) {
        if self.started_here() && self.last_alive_before_crash.is_none() {
            self.settings.set_last_alive_at(Some(now));
        }
    }

    /// A timer from another device keeps running, and an unanswered crash is asked about again.
    pub fn stop_before_quit(&mut self, now: i64) -> Result<()> {
        if self.started_here() && self.last_alive_before_crash.is_none() {
            self.stop(now)?;
        }
        Ok(())
    }

    fn end_now(&self, now: i64) -> Result<()> {
        match self.last_alive_before_crash {
            Some(crash) => self.end(crash, true, now),
            None => self.end(now, false, now),
        }
    }

    fn end(&self, at: i64, keep_short: bool, now: i64) -> Result<()> {
        let Some(active) = &self.active else { return Ok(()) };
        let duration = at - active.started_at;
        if duration <= 0 || (!keep_short && duration < MINIMUM_SESSION_MS) {
            self.store.delete(active, now)
        } else {
            self.store.stop(at, now)
        }
    }

    // MARK: Prompts

    pub fn prompt(&self) -> Option<&Prompt> {
        self.prompt.as_ref()
    }

    /// Returns false when there is nothing to ask: no timer of our own, or a question is still open.
    pub fn ask(&mut self, gap_start: i64) -> bool {
        if self.prompt.is_some() || !self.started_here() {
            return false;
        }
        self.prompt = self.active.as_ref().map(|e| Prompt { entry_id: e.id.clone(), gap_start, active_polls: 0 });
        self.prompt.is_some()
    }

    /// Returns since when the user was away, or None when there is nothing to ask.
    /// An open question keeps its moment, unless the user went back to work in between.
    pub fn ask_after_sleep(&mut self, slept_at: i64) -> Option<i64> {
        if self.prompt.as_ref().is_some_and(|p| p.active_polls >= BACK_AT_WORK_POLLS) {
            self.prompt = None;
        }
        self.ask(slept_at);
        self.prompt.as_ref().map(|p| p.gap_start)
    }

    /// Call on every idle poll.
    pub fn polled(&mut self, active: bool) {
        if let Some(prompt) = self.prompt.as_mut().filter(|p| p.active_polls < BACK_AT_WORK_POLLS) {
            prompt.active_polls = if active { prompt.active_polls + 1 } else { 0 };
        }
    }

    pub fn dismiss_prompt(&mut self) {
        self.prompt = None;
    }

    /// A prompt can outlive its timer (switched category, stopped, relaunched).
    /// Acting on it then would cut the wrong one, so that does nothing.
    pub fn answer(&mut self, answer: Answer, place: &Place, now: i64) -> Result<()> {
        let Some(prompt) = self.prompt.take() else { return Ok(()) };
        let Some(active) = self.active.clone().filter(|e| e.id == prompt.entry_id) else { return Ok(()) };
        match answer {
            Answer::Continue => {
                self.is_alive(now);
                Ok(())
            }
            // The user picked this moment, so the entry is kept however short.
            Answer::StopAtGap => self.edit(|t| t.end(prompt.gap_start, true, now)),
            Answer::StopAndResume => {
                self.edit(|t| t.end(prompt.gap_start, true, now))?;
                self.start(&active.category, place, now)
            }
        }
    }

    // MARK: Entries

    /// Returns its id, or None when it would end before it starts.
    pub fn add_entry(&mut self, day: Date, category: &str, start: u16, end: u16, place: &Place, now: i64) -> Result<Option<String>> {
        let Some(entry) = Entry::on(day, category, start, end, &place.zone) else { return Ok(None) };
        self.edit(|t| t.store.save(&entry, now))?;
        self.undo.push((entry.id.clone(), None));
        Ok(Some(entry.id))
    }

    /// Returns false when the times are not possible, or the entry is gone.
    pub fn edit_entry(&mut self, id: &str, edit: &EntryEdit, now: i64) -> Result<bool> {
        let Some(before) = self.store.entry(id)? else { return Ok(false) };
        let Some(entry) = before.edited(edit, now) else { return Ok(false) };
        if entry == before {
            return Ok(true);
        }
        self.edit(|t| t.store.save(&entry, now))?;
        if entry.ended_at.is_none() {
            self.settings.set_last_category(&entry.category);
        }
        self.undo.push((entry.id, Some(before)));
        Ok(true)
    }

    pub fn delete_entry(&mut self, id: &str, now: i64) -> Result<()> {
        let Some(entry) = self.store.entry(id)? else { return Ok(()) };
        self.edit(|t| t.store.delete(&entry, now))?;
        self.undo.push((entry.id.clone(), Some(entry)));
        Ok(())
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Takes back the last add, edit or delete, and returns the day it was on.
    pub fn undo(&mut self, now: i64) -> Result<Option<Date>> {
        while let Some((id, before)) = self.undo.pop() {
            let Some(current) = self.store.any_entry(&id)? else { continue };
            let entry = match before {
                None => Entry { deleted: true, ..current },
                // Its timer was stopped too soon to keep, there is nothing to go back to.
                Some(before) if before.ended_at.is_none() && current.deleted => continue,
                // Never starts a timer again that was stopped since.
                Some(before) => Entry { ended_at: before.ended_at.or(current.ended_at), ..before },
            };
            self.edit(|t| t.store.save(&entry, now))?;
            return Ok(Some(zoned(entry.started_at, &entry.zone()).date()));
        }
        Ok(None)
    }

    // MARK: Categories

    /// Returns false when the name is empty, too long or in use.
    pub fn save_category(&mut self, edit: CategoryEdit, now: i64) -> Result<bool> {
        let Some(list) = category::edited(self.store.categories()?, edit) else { return Ok(false) };
        self.edit(|t| t.store.save_categories(list, now))?;
        Ok(true)
    }

    pub fn order_categories(&mut self, ids: &[String], now: i64) -> Result<()> {
        let mut list = self.store.categories()?;
        list.sort_by_key(|c| ids.iter().position(|id| *id == c.id).unwrap_or(usize::MAX));
        self.edit(|t| t.store.save_categories(list, now))
    }

    /// Its entries stay as they are. Returns false for the only one left.
    pub fn remove_category(&mut self, id: &str, now: i64) -> Result<bool> {
        if self.categories().all(|c| c.id == id) {
            return Ok(false);
        }
        let mut list = self.store.categories()?;
        list.iter_mut().filter(|c| c.id == id).for_each(|c| c.removed = true);
        self.edit(|t| t.store.save_categories(list, now))?;
        Ok(true)
    }

    // MARK: Figures

    /// Time per category on every day from `first` up to `next`, including the
    /// running timer. Days follow the clock of the place an entry was recorded.
    pub fn days(&self, first: Date, next: Date, now: i64) -> Result<Vec<Day>> {
        self.add_up(first, next, now, |_, _| i64::MAX)
    }

    /// The days before today, each only up to the time it is now, to compare a
    /// day, week or month that is not over yet.
    pub fn days_by_now(&self, count: i32, place: &Place, now: i64) -> Result<Vec<Day>> {
        let (today, minute) = (place.today(now), minute_of_day(&zoned(now, &place.zone)));
        self.add_up(today.saturating_sub(count.days()), today, now, |date, zone| at_minute(date, minute, zone).unwrap_or(i64::MAX))
    }

    fn add_up(&self, first: Date, next: Date, now: i64, until: impl Fn(Date, &TimeZone) -> i64) -> Result<Vec<Day>> {
        let mut days: Vec<Day> = first.series(1.day()).take_while(|d| *d < next).map(|date| Day { date, totals: Totals::new() }).collect();
        self.each_part(first, next, now, |entry, date, part| {
            let Ok(since) = first.until(date) else { return };
            let time = part.end.min(until(date, &entry.zone())) - part.start;
            if let Some(day) = days.get_mut(since.get_days() as usize).filter(|_| time > 0) {
                *day.totals.entry(entry.category.clone()).or_default() += time;
            }
        })?;
        Ok(days)
    }

    /// What ran on one day, in order, for drawing and editing.
    pub fn blocks(&self, day: Date, now: i64) -> Result<Vec<Block>> {
        let mut blocks = Vec::new();
        self.each_part(day, day.saturating_add(1.day()), now, |entry, _, part| {
            let clock = |at: i64| minute_of_day(&zoned(at, &entry.zone()));
            blocks.push(Block {
                id: entry.id.clone(),
                category: entry.category.clone(),
                start: clock(entry.started_at),
                end: entry.ended_at.map(clock),
                from: clock(part.start),
                to: if zoned(part.end, &entry.zone()).date() == day { clock(part.end) } else { 24 * 60 },
                time: part.end - part.start,
            });
        })?;
        Ok(blocks)
    }

    /// Cuts entries at midnight and hands over every part from `first` up to `next`.
    fn each_part(&self, first: Date, next: Date, now: i64, mut use_part: impl FnMut(&Entry, Date, Range<i64>)) -> Result<()> {
        let from = start_of(first, &TimeZone::UTC) - ZONES_APART_MS;
        let to = start_of(next, &TimeZone::UTC) + ZONES_APART_MS;
        for entry in self.store.entries(from, to)? {
            let zone = entry.zone();
            let end = entry.ended_at.unwrap_or(now);
            let mut start = entry.started_at;
            let mut date = zoned(start, &zone).date();
            while start < end && date < next {
                let tomorrow = date.saturating_add(1.day());
                let midnight = start_of(tomorrow, &zone);
                if date >= first {
                    use_part(&entry, date, start..end.min(midnight));
                }
                (start, date) = (midnight, tomorrow);
            }
        }
        Ok(())
    }

    // MARK: State

    /// Reads the timer and categories again after a change here or on another device.
    pub fn refresh(&mut self) -> Result<()> {
        self.active = self.store.running()?;
        self.categories = self.store.categories()?.into_iter().map(category::in_scheme).collect();
        if !self.started_here() {
            self.last_alive_before_crash = None;
            self.settings.set_own_timer(None);
            self.settings.set_last_alive_at(None);
        }
        let active = self.active.as_ref().map(|e| &e.id);
        if self.prompt.as_ref().is_some_and(|p| Some(&p.entry_id) != active) {
            self.prompt = None;
        }
        Ok(())
    }

    fn is_alive(&mut self, now: i64) {
        self.last_alive_before_crash = None;
        self.settings.set_last_alive_at(Some(now));
    }

    fn edit(&mut self, change: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let changed = change(self);
        self.refresh()?;
        changed
    }
}

fn start_of(day: Date, zone: &TimeZone) -> i64 {
    day.at(0, 0, 0, 0).to_zoned_datetime(zone.clone()).map_or(i64::MAX, |z| z.timestamp().as_millisecond())
}
