//! The timer, its prompts, totals and editing, against a throwaway database.

use std::sync::{Arc, Mutex};

use jiff::civil::{date, Date, Weekday};
use jiff::tz::TimeZone;
use pip_core::*;

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;

#[derive(Clone, Default)]
struct Memory(Arc<Mutex<Saved>>);

#[derive(Default)]
struct Saved {
    own_timer: Option<String>,
    last_alive_at: Option<i64>,
    last_category: Option<String>,
}

impl Settings for Memory {
    fn own_timer(&self) -> Option<String> { self.0.lock().unwrap().own_timer.clone() }
    fn set_own_timer(&mut self, id: Option<&str>) { self.0.lock().unwrap().own_timer = id.map(Into::into) }
    fn last_alive_at(&self) -> Option<i64> { self.0.lock().unwrap().last_alive_at }
    fn set_last_alive_at(&mut self, at: Option<i64>) { self.0.lock().unwrap().last_alive_at = at }
    fn last_category(&self) -> Option<String> { self.0.lock().unwrap().last_category.clone() }
    fn set_last_category(&mut self, category: &str) { self.0.lock().unwrap().last_category = Some(category.into()) }
}

struct App {
    store: Arc<Store>,
    settings: Memory,
    tracker: Tracker,
    place: Place,
    now: i64,
}

fn amsterdam() -> Place {
    Place { zone: TimeZone::get("Europe/Amsterdam").unwrap(), week_starts: Weekday::Monday }
}

fn at(day: Date, hour: i8, minute: i8, second: i8, zone: &str) -> i64 {
    day.at(hour, minute, second, 0).in_tz(zone).unwrap().timestamp().as_millisecond()
}

fn local(day: Date, hour: i8, minute: i8) -> i64 {
    at(day, hour, minute, 0, "Europe/Amsterdam")
}

const TODAY: Date = date(2026, 12, 28);

impl App {
    fn launch(store: Store, settings: Memory) -> App {
        let store = Arc::new(store);
        let tracker = Tracker::new(store.clone(), Box::new(settings.clone())).unwrap();
        App { store, settings, tracker, place: amsterdam(), now: local(TODAY, 12, 0) }
    }

    fn new() -> App {
        App::launch(Store::open(":memory:").unwrap(), Memory::default())
    }

    /// A timer this device started an hour ago. `crashed_at` leaves it as a killed Pip would.
    fn running(crashed_at: Option<i64>) -> App {
        let (store, settings) = (Store::open(":memory:").unwrap(), Memory::default());
        let now = local(TODAY, 12, 0);
        let entry = store.start("maker", now - HOUR, &amsterdam().zone, now - HOUR).unwrap();
        settings.0.lock().unwrap().own_timer = Some(entry.id);
        settings.0.lock().unwrap().last_alive_at = crashed_at;
        let mut app = App::launch(store, settings);
        if crashed_at.is_none() {
            app.tracker.ask(now);
            app.answer(Answer::Continue);
        }
        app
    }

    fn pick(&mut self, category: &str) { self.tracker.start(category, &self.place, self.now).unwrap() }
    fn answer(&mut self, answer: Answer) { self.tracker.answer(answer, &self.place, self.now).unwrap() }
    fn all(&self) -> Vec<Entry> { self.store.entries(i64::MIN, i64::MAX).unwrap() }
    fn active(&self) -> Option<&str> { self.tracker.active().map(|e| e.category.as_str()) }
    fn today(&self, category: &str) -> i64 {
        let day = self.place.today(self.now);
        self.tracker.days(day, day.tomorrow().unwrap(), self.now).unwrap()[0].totals.get(category).copied().unwrap_or(0)
    }
    fn categories(&self) -> Vec<&str> { self.tracker.categories().map(|c| c.name.as_str()).collect() }
    fn save_category(&mut self, id: Option<&str>, name: &str, well_spent: bool) -> bool {
        let edit = CategoryEdit { id: id.map(Into::into), name: name.into(), icon: "star.fill".into(), color: "#91A4C9".into(), well_spent };
        self.tracker.save_category(edit, self.now).unwrap()
    }
    fn add(&mut self, category: &str, from: i64, to: Option<i64>) {
        let entry = Entry::new(category, from, to, &self.place.zone);
        self.store.save(&entry, self.now).unwrap();
        self.tracker.refresh().unwrap();
    }
}

#[test]
fn a_switch_or_stop_within_30_seconds_leaves_no_entry() {
    let mut app = App::new();
    app.pick("maker");
    app.now += 29_000;
    app.pick("manager");
    assert_eq!(app.all().iter().map(|e| e.category.as_str()).collect::<Vec<_>>(), ["manager"]);
    app.now += 29_000;
    app.tracker.stop(app.now).unwrap();
    assert!(app.all().is_empty() && app.active().is_none());
}

#[test]
fn a_timer_of_30_seconds_is_kept() {
    let mut app = App::new();
    app.pick("maker");
    app.now += MINIMUM_SESSION_MS;
    app.tracker.stop(app.now).unwrap();
    assert_eq!(app.all().len(), 1);
}

#[test]
fn picking_the_running_category_changes_nothing() {
    let mut app = App::running(None);
    let before = app.all();
    app.pick("maker");
    assert_eq!(app.all(), before);
}

#[test]
fn a_switch_ends_one_and_starts_the_other() {
    let mut app = App::running(None);
    app.pick("reactive");
    let entries = app.all();
    assert_eq!((entries[0].ended_at, entries[1].ended_at), (Some(app.now), None));
    assert_eq!(app.active(), Some("reactive"));
    assert_eq!(app.tracker.last_category().map(|c| c.id.as_str()), Some("reactive"));
}

#[test]
fn idle_answers() {
    for answer in [Answer::StopAtGap, Answer::Continue, Answer::StopAndResume] {
        let mut app = App::running(None);
        let left = app.now - 20 * MINUTE;
        assert!(app.tracker.ask(left));
        app.answer(answer);
        let entries = app.all();
        match answer {
            Answer::StopAtGap => assert!(entries[0].ended_at == Some(left) && app.active().is_none()),
            Answer::Continue => assert!(entries.len() == 1 && app.active().is_some()),
            Answer::StopAndResume => {
                assert_eq!(entries[0].ended_at, Some(left));
                assert_eq!(app.tracker.active().unwrap().started_at, app.now);
            }
        }
    }
}

#[test]
fn an_old_prompt_cannot_end_a_new_timer() {
    let mut app = App::running(None);
    app.tracker.ask(app.now - 20 * MINUTE);
    app.pick("manager");
    assert_eq!(app.tracker.prompt(), None);
    app.answer(Answer::StopAtGap);
    assert!(app.active() == Some("manager") && app.all().len() == 2);
}

#[test]
fn only_one_prompt_at_a_time() {
    let mut app = App::running(None);
    assert!(app.tracker.ask(app.now - 20 * MINUTE));
    assert!(!app.tracker.ask(app.now - 5 * MINUTE));
    assert_eq!(app.tracker.prompt().unwrap().gap_start, app.now - 20 * MINUTE);
}

#[test]
fn one_absence_is_one_question() {
    let mut app = App::running(None);
    let left = app.now - 20 * MINUTE;
    assert!(app.tracker.ask(left));
    let poll = |app: &mut App, active: bool, times: u32| (0..times).for_each(|_| app.tracker.polled(active));

    assert_eq!(app.tracker.ask_after_sleep(app.now - 10 * MINUTE), Some(left), "asleep after being idle");
    poll(&mut app, true, 11);
    poll(&mut app, false, 1);
    poll(&mut app, true, 11);
    assert_eq!(app.tracker.ask_after_sleep(app.now - 5 * MINUTE), Some(left), "the Mac woke up for a moment");

    poll(&mut app, true, 12);
    poll(&mut app, false, 3);
    let later = app.now - MINUTE;
    assert_eq!(app.tracker.ask_after_sleep(later), Some(later), "went back to work without answering");

    app.tracker.stop(app.now).unwrap();
    assert_eq!(app.tracker.ask_after_sleep(app.now), None, "nothing is tracked");
}

#[test]
fn answers_after_a_crash() {
    for answer in [Answer::StopAtGap, Answer::Continue, Answer::StopAndResume] {
        let mut app = App::running(Some(local(TODAY, 11, 40)));
        let crash = app.tracker.last_alive_before_crash().unwrap();
        assert_eq!(crash, local(TODAY, 11, 40));
        app.tracker.ask(crash);
        app.answer(answer);
        assert_eq!(app.all()[0].ended_at, (answer != Answer::Continue).then_some(crash));
        assert_eq!(app.tracker.last_alive_before_crash(), None);
    }
}

#[test]
fn starting_without_answering_saves_the_time_up_to_the_crash() {
    for category in ["learning", "maker"] {
        let mut app = App::running(Some(local(TODAY, 11, 40)));
        app.pick(category);
        assert_eq!(app.all()[0].ended_at, Some(local(TODAY, 11, 40)));
        assert_eq!(app.active(), Some(category));
    }
}

#[test]
fn quitting_without_answering_keeps_the_question_for_next_time() {
    let mut app = App::running(Some(local(TODAY, 11, 40)));
    app.tracker.heartbeat(app.now);
    app.tracker.stop_before_quit(app.now).unwrap();
    assert!(app.active().is_some());
    assert_eq!(app.settings.last_alive_at(), Some(local(TODAY, 11, 40)), "the heartbeat waits for the answer");
}

#[test]
fn quitting_stops_our_own_timer() {
    let mut app = App::running(None);
    app.tracker.stop_before_quit(app.now).unwrap();
    assert_eq!(app.all()[0].ended_at, Some(app.now));
}

#[test]
fn a_timer_from_another_device() {
    let store = Store::open(":memory:").unwrap();
    let now = local(TODAY, 12, 0);
    store.start("maker", now - HOUR, &amsterdam().zone, now).unwrap();
    let mut app = App::launch(store, Memory::default());
    assert!(app.active().is_some() && !app.tracker.started_here());
    assert_eq!(app.tracker.last_alive_before_crash(), None, "is not taken for a crash");
    assert!(!app.tracker.ask(now), "is not asked about");
    app.tracker.stop_before_quit(now).unwrap();
    assert!(app.active().is_some(), "keeps running when Pip quits here");
    app.tracker.stop(now).unwrap();
    assert_eq!(app.all()[0].ended_at, Some(now), "can be stopped here");
}

#[test]
fn stopping_it_elsewhere_clears_it_and_its_prompt_here() {
    let mut app = App::running(None);
    app.tracker.ask(app.now - 20 * MINUTE);
    app.store.stop(app.now - 5 * MINUTE, app.now).unwrap();
    app.tracker.refresh().unwrap();
    assert!(app.active().is_none() && app.tracker.prompt().is_none());
    assert_eq!((app.settings.own_timer(), app.settings.last_alive_at()), (None, None));
}

#[test]
fn an_entry_across_midnight_counts_for_the_part_in_today() {
    let mut app = App::new();
    let yesterday = date(2026, 12, 27);
    app.add("maker", local(yesterday, 23, 0), Some(local(TODAY, 0, 30)));
    app.add("manager", app.now - HOUR, None);
    assert_eq!(app.today("maker"), 30 * MINUTE);
    assert_eq!(app.today("manager"), HOUR, "the running timer counts");
    let block = |day| app.tracker.blocks(day, app.now).unwrap().remove(0);
    let (before, after) = (block(yesterday), block(TODAY));
    assert_eq!((before.from, before.to, before.time), (23 * 60, 24 * 60, HOUR));
    assert_eq!((after.from, after.to, after.time), (0, 30, 30 * MINUTE));
    assert_eq!((after.start, after.end), (23 * 60, Some(30)), "the editor shows the whole entry");
}

#[test]
fn one_in_the_morning_abroad_stays_on_its_own_day() {
    for zone in ["Asia/Tokyo", "Pacific/Kiritimati", "Pacific/Pago_Pago"] {
        let mut app = App::new();
        let start = at(TODAY, 1, 0, 0, zone);
        app.now = start.max(local(TODAY, 1, 0)) + 2 * HOUR;
        app.now = app.now.min(local(TODAY, 23, 0));
        let mut entry = Entry::new("learning", start, Some(start + HOUR), &app.place.zone);
        entry.time_zone = zone.into();
        app.store.save(&entry, app.now).unwrap();
        assert_eq!(app.today("learning"), HOUR, "{zone}");
        let shown = app.tracker.blocks(TODAY, app.now).unwrap();
        assert_eq!(shown.iter().map(|e| &e.id).collect::<Vec<_>>(), [&entry.id], "{zone}");
    }
}

#[test]
fn the_day_the_clock_goes_back_has_25_hours() {
    let mut app = App::new();
    let day = date(2026, 10, 25);
    app.now = local(day, 23, 59);
    app.add("maker", local(day, 0, 0), Some(local(date(2026, 10, 26), 0, 0)));
    assert_eq!(app.today("maker"), 25 * HOUR);
}

fn evening(hours: i64) -> Entry {
    let start = at(TODAY, 22, 0, 40, "Europe/Amsterdam");
    Entry::new("maker", start, Some(start + hours * HOUR), &amsterdam().zone)
}

fn start(minute: u16) -> EntryEdit { EntryEdit { start: Some(minute), ..Default::default() } }
fn end(minute: u16) -> EntryEdit { EntryEdit { end: Some(minute), ..Default::default() } }
fn minutes(minutes: i64) -> EntryEdit { EntryEdit { minutes: Some(minutes), ..Default::default() } }
fn category(id: &str) -> EntryEdit { EntryEdit { category: Some(id.into()), ..Default::default() } }

#[test]
fn an_end_before_the_start_means_the_next_day_up_to_12_hours() {
    let entry = evening(1);
    assert_eq!(entry.edited(&end(60), 0).unwrap().ended_at, Some(local(date(2026, 12, 29), 1, 0)));
    assert_eq!(entry.edited(&end(21 * 60), 0), None);
}

#[test]
fn changing_the_category_keeps_the_exact_times() {
    let entry = evening(1);
    let edited = entry.edited(&category("learning"), 0).unwrap();
    assert_eq!((edited.started_at, edited.ended_at, edited.category.as_str()), (entry.started_at, entry.ended_at, "learning"));
}

#[test]
fn a_timer_forgotten_for_days_keeps_its_end_and_can_be_cut_back() {
    let entry = evening(40);
    assert_eq!(entry.edited(&end(14 * 60), 0).unwrap().ended_at, entry.ended_at);
    let cut = entry.edited(&end(23 * 60), 0).unwrap();
    assert!(cut.ended_at.unwrap() - cut.started_at < HOUR);
}

#[test]
fn an_end_the_night_after_the_clock_changed_is_not_shifted() {
    let zone = "Pacific/Auckland";
    let evening = at(date(2026, 9, 27), 22, 0, 0, zone);
    let entry = Entry::new("maker", evening, Some(evening + HOUR), &TimeZone::get(zone).unwrap());
    // 02:36 did not exist the night before.
    let edited = entry.edited(&end(2 * 60 + 36), 0).unwrap();
    assert_eq!(edited.ended_at, Some(at(date(2026, 9, 28), 2, 36, 0, zone)));
}

#[test]
fn a_length_moves_the_end_and_is_exact() {
    let entry = evening(1);
    let edited = entry.edited(&minutes(150), 0).unwrap();
    assert_eq!((edited.started_at, edited.ended_at), (entry.started_at, Some(entry.started_at + 150 * MINUTE)));
    assert_eq!(entry.edited(&minutes(60), 0).unwrap(), entry, "the same length changes nothing");
    assert_eq!(entry.edited(&minutes(0), 0), None);
}

#[test]
fn a_start_after_the_end_moves_the_whole_entry() {
    let entry = Entry::new("maker", local(TODAY, 9, 0), Some(local(TODAY, 10, 0)), &amsterdam().zone);
    let moved = entry.edited(&start(14 * 60), 0).unwrap();
    assert_eq!((moved.started_at, moved.ended_at), (local(TODAY, 14, 0), Some(local(TODAY, 15, 0))));
    let longer = entry.edited(&start(8 * 60), 0).unwrap();
    assert_eq!(longer.ended_at, entry.ended_at);
}

#[test]
fn a_running_timer_can_start_earlier_but_not_later_than_now() {
    let mut app = App::new();
    app.tracker.start("maker", &app.place, app.now).unwrap();
    let id = app.all()[0].id.clone();
    let now = app.now + 5 * MINUTE;
    assert!(app.tracker.edit_entry(&id, &minutes(45), now).unwrap());
    assert_eq!(app.tracker.active().unwrap().started_at, now - 45 * MINUTE);
    assert!(app.tracker.edit_entry(&id, &start(11 * 60), now).unwrap());
    assert!(!app.tracker.edit_entry(&id, &start(13 * 60), now).unwrap());
    assert!(app.tracker.edit_entry(&id, &category("learning"), now).unwrap());
    let active = app.tracker.active().unwrap();
    assert_eq!((active.started_at, active.category.as_str(), active.ended_at), (local(TODAY, 11, 0), "learning", None));
    assert!(app.tracker.started_here());
    assert_eq!(app.tracker.last_category().unwrap().id, "learning");
}

#[test]
fn undo_takes_back_adds_edits_and_deletes_in_turn() {
    let mut app = App::new();
    let id = app.tracker.add_entry(TODAY, "maker", 9 * 60, 10 * 60, &app.place, app.now).unwrap().unwrap();
    app.tracker.edit_entry(&id, &minutes(30), app.now).unwrap();
    app.tracker.edit_entry(&id, &minutes(30), app.now).unwrap();
    app.tracker.delete_entry(&id, app.now).unwrap();
    assert_eq!(app.tracker.undo(app.now).unwrap(), Some(TODAY));
    assert_eq!(app.today("maker"), 30 * MINUTE);
    app.tracker.undo(app.now).unwrap();
    assert_eq!(app.today("maker"), HOUR);
    app.tracker.undo(app.now).unwrap();
    assert!(app.all().is_empty() && !app.tracker.can_undo());
    assert_eq!(app.tracker.undo(app.now).unwrap(), None);
}

#[test]
fn undo_never_starts_a_stopped_timer_again() {
    let mut app = App::new();
    app.tracker.start("maker", &app.place, app.now).unwrap();
    let id = app.all()[0].id.clone();
    app.tracker.edit_entry(&id, &category("reactive"), app.now).unwrap();
    app.tracker.stop(app.now + HOUR).unwrap();
    app.tracker.undo(app.now + HOUR).unwrap();
    assert!(app.tracker.active().is_none());
    assert_eq!(app.all()[0].ended_at, Some(app.now + HOUR));
    assert_eq!(app.all()[0].category, "maker");

    app.tracker.start("maker", &app.place, app.now + HOUR).unwrap();
    let id = app.tracker.active().unwrap().id.clone();
    app.tracker.edit_entry(&id, &category("reactive"), app.now + HOUR).unwrap();
    app.tracker.stop(app.now + HOUR + 1000).unwrap();
    assert_eq!(app.tracker.undo(app.now + HOUR + 1000).unwrap(), None, "it was too short to keep");
    assert_eq!(app.all().len(), 1);
}

#[test]
fn earlier_days_can_be_compared_up_to_now() {
    let mut app = App::new();
    app.add("maker", local(date(2026, 12, 27), 11, 0), Some(local(date(2026, 12, 27), 15, 0)));
    app.add("manager", local(date(2026, 12, 27), 13, 0), Some(local(date(2026, 12, 27), 14, 0)));
    app.add("maker", local(date(2026, 12, 26), 8, 0), Some(local(date(2026, 12, 26), 9, 0)));
    app.add("maker", local(TODAY, 8, 0), Some(local(TODAY, 9, 0)));
    let days = app.tracker.days_by_now(2, &app.place, app.now).unwrap();
    assert_eq!(days.iter().map(|d| d.date).collect::<Vec<_>>(), [date(2026, 12, 26), date(2026, 12, 27)], "today is not one of them");
    assert!(days.iter().all(|d| d.totals == Totals::from([("maker".into(), HOUR)])), "{days:?}");
}

#[test]
fn a_colour_from_before_the_schemes_shows_as_its_new_one() {
    let mut app = App::new();
    let mut list = app.store.categories().unwrap();
    list[1].color = "#86a697".into();
    app.store.save_categories(list, app.now).unwrap();
    app.tracker.refresh().unwrap();
    assert_eq!(app.tracker.all_categories()[1].color, "#C3844B");
    assert_eq!(app.store.categories().unwrap()[1].color, "#86a697", "it is not saved");
}

#[test]
fn days_add_up_to_the_totals() {
    let mut app = App::new();
    app.add("maker", local(date(2026, 12, 26), 20, 0), Some(local(TODAY, 3, 0)));
    let days = app.tracker.days(date(2026, 12, 25), date(2026, 12, 30), app.now).unwrap();
    let maker: Vec<i64> = days.iter().map(|d| d.totals.get("maker").copied().unwrap_or(0) / HOUR).collect();
    assert_eq!(maker, [0, 4, 24, 3, 0]);
    assert_eq!(days[0].date, date(2026, 12, 25));
}

#[test]
fn entries_can_be_added_edited_and_deleted() {
    let mut app = App::new();
    assert!(app.tracker.add_entry(TODAY, "maker", 9 * 60, 10 * 60, &app.place, app.now).unwrap().is_some());
    assert!(app.tracker.add_entry(TODAY, "maker", 15 * 60, 9 * 60, &app.place, app.now).unwrap().is_none(), "an end long before the start is a typing mistake");
    let id = app.all()[0].id.clone();
    assert!(app.tracker.edit_entry(&id, &EntryEdit { minutes: Some(30), ..category("learning") }, app.now).unwrap());
    assert_eq!((app.all().len(), app.today("learning")), (1, 30 * MINUTE));
    app.tracker.delete_entry(&id, app.now).unwrap();
    assert!(app.all().is_empty());
    assert!(!app.tracker.edit_entry(&id, &minutes(30), app.now).unwrap(), "a deleted entry stays deleted");
}

#[test]
fn standup_colours_and_a_stale_start() {
    let standup = Standup { started_at: 0, interval_s: 1800 };
    assert_eq!([0, 1799, 1800, 3599, 3600].map(|s| standup.color(s * 1000)), [StandupColor::Green, StandupColor::Green, StandupColor::Amber, StandupColor::Amber, StandupColor::Red]);
    assert_eq!(Standup::restored(Some(0), 1800, 600, 601_000).started_at, 601_000);
    assert_eq!(Standup::restored(Some(0), 1800, 600, 600_000).started_at, 0);
}

#[test]
fn idle_and_break_are_each_reported_once() {
    let mut idle = Idle::default();
    let mut seen = |s: i64| idle.update(s, 300, 600);
    assert_eq!(seen(299), []);
    assert_eq!(seen(301), [IdleEvent::Away]);
    assert_eq!(seen(400), []);
    assert_eq!(seen(600), [IdleEvent::Break]);
    assert_eq!(seen(900), []);
    assert_eq!(seen(2), [IdleEvent::BackFromBreak]);
    assert_eq!(seen(301), [IdleEvent::Away]);
}

#[test]
fn working_without_a_timer_is_noticed_once() {
    let start = 1_000 * MINUTE;
    // Polls every 5 seconds, and gives the seconds after which Pip spoke up.
    let told = |untracked: &mut Untracked, from: i64, seconds: i64, tracking: bool, idle: &dyn Fn(i64) -> i64| -> Vec<i64> {
        (0..=seconds).step_by(5).filter(|s| untracked.update(tracking, idle(*s), start + (from + s) * 1000)).collect()
    };
    let busy = |_: i64| 1;

    let mut untracked = Untracked::default();
    assert_eq!(told(&mut untracked, 0, 3600, false, &busy), [305], "once, not every five minutes");
    assert_eq!(told(&mut untracked, 3605, 200, false, &|s| s), [0i64; 0], "a pause");
    assert_eq!(told(&mut untracked, 3810, 900, false, &busy), [0i64; 0], "a pause is not being away");
    assert_eq!(told(&mut untracked, 4715, 300, false, &|s| s), [0i64; 0]);
    assert_eq!(told(&mut untracked, 5020, 900, false, &busy), [300], "again after being away");
    assert_eq!(told(&mut untracked, 5925, 900, true, &busy), [0i64; 0], "not while tracking");
    assert_eq!(told(&mut untracked, 6830, 900, false, &busy), [300], "and again after stopping");
    assert_eq!(told(&mut untracked, 20_000, 900, false, &busy), [305], "sleep counts as being away");

    let mut untracked = Untracked::default();
    assert_eq!(told(&mut untracked, 0, 100, false, &|s| s), [0i64; 0]);
    assert_eq!(told(&mut untracked, 105, 295, false, &|s| s % 100), [200], "reading in between still counts");
    let mut untracked = Untracked::default();
    assert_eq!(told(&mut untracked, 0, 3600, false, &|s| s), [0i64; 0], "nobody is there");
}

#[test]
fn starts_with_four_categories_the_well_spent_ones_first() {
    let app = App::new();
    let list: Vec<_> = app.tracker.categories().map(|c| (c.name.as_str(), c.well_spent)).collect();
    assert_eq!(list, [("Maker", true), ("Learning", true), ("Manager", false), ("Reactive", false)]);
}

#[test]
fn a_new_category_goes_below_its_own_kind_and_can_be_tracked() {
    let mut app = App::new();
    assert!(app.save_category(None, "Deep work", true) && app.save_category(None, " Émail & chat ", false));
    assert_eq!(app.categories(), ["Maker", "Learning", "Deep work", "Manager", "Reactive", "Émail & chat"]);
    app.pick("émail-chat");
    assert_eq!(app.tracker.name_of(app.tracker.active().unwrap()), "Émail & chat");
    assert_eq!(app.tracker.last_category().unwrap().name, "Émail & chat");
}

#[test]
fn names_are_unique_and_not_empty() {
    let mut app = App::new();
    assert!(!app.save_category(None, "  ", true) && !app.save_category(None, "maker", true) && !app.save_category(Some("manager"), "Maker", true));
    assert!(!app.save_category(None, &"x".repeat(41), true));
    assert!(app.save_category(Some("maker"), "MAKER", true), "its own name in another case");
}

#[test]
fn a_rename_keeps_place_and_entries() {
    let mut app = App::new();
    app.add("learning", app.now - HOUR, Some(app.now));
    assert!(app.save_category(Some("learning"), "Study", false));
    assert_eq!(app.categories(), ["Maker", "Study", "Manager", "Reactive"]);
    assert_eq!(app.today("learning"), HOUR);
    assert!(app.save_category(None, "Learning", true));
    assert_eq!(app.tracker.categories().find(|c| c.name == "Learning").unwrap().id, "learning-2", "a new one must not get the old entries");
}

#[test]
fn a_removed_category_keeps_its_time_and_can_come_back() {
    let mut app = App::new();
    app.pick("maker");
    app.now += HOUR;
    assert!(app.tracker.remove_category("maker", app.now).unwrap());
    assert_eq!(app.categories(), ["Learning", "Manager", "Reactive"]);
    assert!(app.tracker.last_category().is_none() && app.active() == Some("maker"));
    assert_eq!((app.today("maker"), app.tracker.name_of(app.tracker.active().unwrap()).as_str()), (HOUR, "Maker"));
    assert!(app.save_category(None, "maker", true));
    assert_eq!(app.tracker.last_category().unwrap().id, "maker");
}

#[test]
fn the_last_category_stays() {
    let mut app = App::new();
    for id in ["maker", "manager", "reactive"] {
        assert!(app.tracker.remove_category(id, app.now).unwrap());
    }
    assert!(!app.tracker.remove_category("learning", app.now).unwrap());
    assert_eq!(app.categories(), ["Learning"]);
}

#[test]
fn an_order_is_kept_and_only_touches_what_moved() {
    let mut app = App::new();
    app.tracker.order_categories(&["maker", "learning", "reactive", "manager"].map(String::from), app.now).unwrap();
    assert_eq!(app.categories(), ["Maker", "Learning", "Reactive", "Manager"]);
    let edited: Vec<_> = app.tracker.categories().filter(|c| c.updated_at > 0).map(|c| c.id.as_str()).collect();
    assert_eq!(edited, ["reactive", "manager"]);
}
