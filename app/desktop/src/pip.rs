//! The menu bar item: what it shows, what a click does, and everything that
//! happens by itself (the clock, idle time, sleep, a crash).

use std::cell::{Cell, OnceCell, RefCell};
use std::ptr::NonNull;
use std::sync::Arc;

use block2::{DynBlock, RcBlock};
use jiff::civil::Weekday;
use jiff::tz::TimeZone;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_user_notifications::*;
use pip_core::*;
use tauri::{AppHandle, Emitter};

use crate::mac::{self, ns, Defaults};
use crate::{prompts, window};

pub const IDLE_AFTER_S: i64 = 300;
pub const BREAK_AFTER_S: i64 = 600;
pub const STAND_UP_AFTER_S: i64 = 1800;
/// A little more than the time between two polls.
const ACTIVE_WITHIN_S: i64 = 6;

pub struct State {
    pub app: AppHandle,
    pub item: Retained<NSStatusItem>,
    pub menu: Retained<NSMenu>,
    pub menu_is_open: Cell<bool>,
    pub tracker: RefCell<Tracker>,
    pub sync: Arc<BackgroundSync>,
    pub standup: Cell<Standup>,
    idle: RefCell<Idle>,
    untracked: RefCell<Untracked>,
    ticks: Cell<i64>,
    slept_at: Cell<Option<i64>>,
    prompt_on_screen: Cell<bool>,
    /// What the menu bar shows now. Drawing the same again every second costs more than all the rest.
    pub on_bar: RefCell<Option<Bar>>,
}

#[derive(PartialEq)]
pub struct Bar {
    standup: StandupColor,
    /// The colour of what is tracked.
    category: Option<String>,
    minutes: i64,
    hint: String,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = State]
    pub struct Pip;

    unsafe impl NSObjectProtocol for Pip {}

    unsafe impl NSMenuDelegate for Pip {
        #[unsafe(method(menuWillOpen:))]
        fn menu_will_open(&self, _menu: &NSMenu) {
            self.ivars().menu_is_open.set(true);
            self.build_menu();
            self.ivars().sync.sync_now();
            window::prepare(&self.ivars().app);
        }

        #[unsafe(method(menuDidClose:))]
        fn menu_did_close(&self, _menu: &NSMenu) {
            self.ivars().menu_is_open.set(false);
        }
    }

    unsafe impl UNUserNotificationCenterDelegate for Pip {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(&self, _center: &UNUserNotificationCenter, _n: &UNNotification, done: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>) {
            use UNNotificationPresentationOptions as Show;
            done.call((Show::Banner | Show::Sound | Show::List,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(&self, _center: &UNUserNotificationCenter, response: &UNNotificationResponse, done: &DynBlock<dyn Fn()>) {
            let reply = prompts::reply(&response.notification().request().identifier().to_string(), &response.actionIdentifier().to_string());
            let _ = self.ivars().app.run_on_main_thread(move || with_pip(|pip| pip.replied(reply)));
            done.call(());
        }
    }

    impl Pip {
        #[unsafe(method(click:))]
        fn click(&self, _sender: Option<&AnyObject>) {
            let state = self.ivars();
            state.item.setMenu(Some(&state.menu));
            if let Some(button) = state.item.button(self.mtm()) {
                unsafe { button.performClick(None) };
            }
            state.item.setMenu(None);
        }

        #[unsafe(method(track:))]
        fn track(&self, sender: &NSMenuItem) {
            let picked = self.ivars().tracker.borrow().categories().nth(sender.tag() as usize).map(|c| c.id.clone());
            if let Some(category) = picked {
                self.start(&category);
            }
        }

        #[unsafe(method(trackLast:))]
        fn track_last(&self, _sender: Option<&AnyObject>) {
            let last = self.ivars().tracker.borrow().last_category().map(|c| c.id.clone());
            if let Some(category) = last {
                self.start(&category);
            }
        }

        #[unsafe(method(stop:))]
        fn stop_clicked(&self, _sender: Option<&AnyObject>) {
            self.stop();
        }

        #[unsafe(method(resetStandup:))]
        fn reset_clicked(&self, _sender: Option<&AnyObject>) {
            self.reset_standup();
        }

        #[unsafe(method(openWindow:))]
        fn open_window(&self, _sender: Option<&AnyObject>) {
            window::open(&self.ivars().app);
        }

        #[unsafe(method(quit:))]
        fn quit(&self, _sender: Option<&AnyObject>) {
            NSApplication::sharedApplication(self.mtm()).terminate(None);
        }

        #[unsafe(method(willSleep:))]
        fn will_sleep(&self, _n: &NSNotification) {
            // Does not stop the timer, waking decides what happens with the time.
            self.ivars().slept_at.set(Some(now_ms()));
        }

        #[unsafe(method(didWake:))]
        fn did_wake(&self, _n: &NSNotification) {
            self.reset_standup();
            if let Some(slept_at) = self.ivars().slept_at.take() {
                if now_ms() - slept_at >= idle_after() * 1000 {
                    self.ask_after_sleep(slept_at);
                }
            }
            self.ivars().sync.sync_now();
        }
    }
);

impl Pip {
    fn new(app: AppHandle, tracker: Tracker, sync: Arc<BackgroundSync>, mtm: MainThreadMarker) -> Retained<Self> {
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        // A name of its own, or macOS can restore the item off screen.
        item.setAutosaveName(Some(&ns("PipStatusItem")));
        item.setVisible(true);
        let standup = Standup::restored(Defaults::moment(Defaults::STANDUP_START), stand_up_after(), break_after(), now_ms());
        let this = Self::alloc(mtm).set_ivars(State {
            app,
            item,
            menu: NSMenu::new(mtm),
            menu_is_open: Cell::new(false),
            tracker: RefCell::new(tracker),
            sync,
            standup: Cell::new(standup),
            idle: RefCell::default(),
            untracked: RefCell::default(),
            ticks: Cell::new(0),
            slept_at: Cell::new(None),
            prompt_on_screen: Cell::new(false),
            on_bar: RefCell::default(),
        });
        unsafe { msg_send![super(this), init] }
    }

    fn set_up(&self) {
        let state = self.ivars();
        state.menu.setDelegate(Some(ProtocolObject::from_ref(self)));
        if let Some(button) = state.item.button(self.mtm()) {
            unsafe {
                button.setTarget(Some(self));
                button.setAction(Some(sel!(click:)));
                // Fixed-width digits, or the menu bar shifts every minute.
                button.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(NSFont::systemFontSize(), NSFontWeightRegular)));
            }
            button.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);
            button.setImagePosition(NSCellImagePosition::ImageLeading);
            button.setImageHugsTitle(true);
            button.setAccessibilityLabel(Some(&ns("Pip")));
        }
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        unsafe {
            center.addObserver_selector_name_object(self, sel!(willSleep:), Some(NSWorkspaceWillSleepNotification), None);
            center.addObserver_selector_name_object(self, sel!(didWake:), Some(NSWorkspaceDidWakeNotification), None);
        }
        prompts::set_up(ProtocolObject::from_ref(self));
        prompts::remove_all();

        let tick = RcBlock::new(|_: NonNull<NSTimer>| with_pip(Pip::tick));
        unsafe {
            let timer = NSTimer::timerWithTimeInterval_repeats_block(1.0, true, &tick);
            // Common modes, or the time stands still while a menu is open.
            NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
        }
        self.draw();

        let crash = state.tracker.borrow().last_alive_before_crash();
        if let Some(last_alive) = crash {
            self.ask(prompts::Reason::Crash, last_alive);
        }
    }

    // MARK: Actions

    pub fn start(&self, category: &str) {
        self.show_error(self.change(|t| t.start(category, &place(), now_ms())));
    }

    pub fn stop(&self) {
        self.show_error(self.change(|t| t.stop(now_ms())));
    }

    /// Every change to entries and categories goes through here: it redraws, and syncs in the background.
    pub fn change<T>(&self, change: impl FnOnce(&mut Tracker) -> Result<T>) -> Result<T> {
        let result = change(&mut self.ivars().tracker.borrow_mut());
        self.changed();
        self.ivars().sync.sync_now();
        result
    }

    /// Picks up what another device changed.
    pub fn synced(&self) {
        let result = self.ivars().tracker.borrow_mut().refresh();
        self.show_error(result);
        self.changed();
    }

    fn changed(&self) {
        let state = self.ivars();
        if state.prompt_on_screen.get() && state.tracker.borrow().prompt().is_none() {
            self.close_prompt();
        }
        if state.tracker.borrow().active().is_some() {
            prompts::remove_untracked();
        }
        self.draw();
        if state.menu_is_open.get() {
            self.build_menu();
        }
        let _ = state.app.emit("changed", ());
    }

    fn reset_standup(&self) {
        let (standup, now) = (&self.ivars().standup, now_ms());
        standup.set(Standup { started_at: now, ..standup.get() });
        Defaults::set_moment(Defaults::STANDUP_START, Some(now));
        self.draw();
    }

    /// Changes how long the user can be away, or sit, before Pip does something.
    pub fn set_seconds(&self, key: &str, seconds: i64) {
        Defaults::set_seconds(key, seconds);
        let state = self.ivars();
        if key == Defaults::IDLE_AFTER {
            state.idle.replace(Idle::default());
        }
        state.standup.set(Standup { interval_s: stand_up_after(), ..state.standup.get() });
        self.draw();
    }

    pub fn stop_before_quit(&self) {
        let _ = self.ivars().tracker.borrow_mut().stop_before_quit(now_ms());
        prompts::remove_all();
    }

    // MARK: Clock

    fn tick(&self) {
        self.draw();
        let state = self.ivars();
        let ticks = state.ticks.get() + 1;
        state.ticks.set(ticks);
        if ticks % (HEARTBEAT_MS / 1000) == 0 {
            state.tracker.borrow_mut().heartbeat(now_ms());
        }
        if ticks % if idle_after() < 60 { 2 } else { 5 } == 0 {
            self.check_idle();
        }
    }

    fn check_idle(&self) {
        let Some(idle_s) = mac::idle_seconds() else { return };
        self.ivars().tracker.borrow_mut().polled(idle_s < ACTIVE_WITHIN_S);
        let events = self.ivars().idle.borrow_mut().update(idle_s, idle_after(), break_after());
        for event in events {
            match event {
                // The question stays when the user comes back. Moving the mouse to
                // answer it would otherwise make it disappear.
                IdleEvent::Away => self.ask(prompts::Reason::Idle, now_ms() - idle_s * 1000),
                IdleEvent::Break | IdleEvent::BackFromBreak => self.reset_standup(),
            }
        }
        let tracker = self.ivars().tracker.borrow();
        if self.ivars().untracked.borrow_mut().update(tracker.active().is_some(), idle_s, now_ms()) {
            prompts::show_untracked(&tracker.categories().cloned().collect::<Vec<_>>());
        }
    }

    fn draw(&self) {
        let state = self.ivars();
        let (standup, now) = (state.standup.get(), now_ms());
        let tracker = state.tracker.borrow();
        let active = tracker.active();
        let bar = Bar {
            standup: standup.color(now),
            category: active.map(|e| tracker.category_of(e).map_or(String::new(), |c| c.color.clone())),
            minutes: (now - active.map_or(standup.started_at, |e| e.started_at)).max(0) / 60_000,
            hint: active.map_or("Pip — open menu to track or reset".into(), |e| format!("Tracking {}", tracker.name_of(e))),
        };
        if state.on_bar.borrow().as_ref() == Some(&bar) {
            return;
        }
        let Some(button) = state.item.button(self.mtm()) else { return };
        button.setImage(Some(&mac::clappers(bar.standup, bar.category.as_deref())));
        button.setTitle(&ns(&format!(" {:02}:{:02}", bar.minutes / 60, bar.minutes % 60)));
        button.setToolTip(Some(&ns(&bar.hint)));
        state.on_bar.replace(Some(bar));
    }

    // MARK: Prompts

    fn ask(&self, reason: prompts::Reason, gap_start: i64) {
        if self.ivars().tracker.borrow_mut().ask(gap_start) {
            self.show_question(reason, gap_start);
        }
    }

    /// The Mac can sleep while a question is open. That is still one absence, so one question.
    fn ask_after_sleep(&self, slept_at: i64) {
        let since = self.ivars().tracker.borrow_mut().ask_after_sleep(slept_at);
        if let Some(since) = since {
            self.show_question(if since == slept_at { prompts::Reason::Sleep } else { prompts::Reason::Idle }, since);
        }
    }

    /// Takes the place of an earlier question on the screen.
    fn show_question(&self, reason: prompts::Reason, gap_start: i64) {
        let state = self.ivars();
        let tracker = state.tracker.borrow();
        let Some(active) = tracker.active() else { return };
        state.prompt_on_screen.set(true);
        let app = state.app.clone();
        prompts::show(reason, active, &tracker.name_of(active), gap_start, move || {
            // Nobody saw the question, so the next one must not wait for its answer.
            let _ = app.run_on_main_thread(|| with_pip(Pip::close_prompt));
        });
    }

    fn close_prompt(&self) {
        prompts::remove();
        self.ivars().prompt_on_screen.set(false);
        self.ivars().tracker.borrow_mut().dismiss_prompt();
    }

    pub fn replied(&self, reply: prompts::Reply) {
        match reply {
            prompts::Reply::Recover(answer) => self.answered(answer),
            prompts::Reply::Track(category) => self.start(&category),
            prompts::Reply::Open => window::open(&self.ivars().app),
        }
    }

    fn answered(&self, answer: Answer) {
        self.ivars().prompt_on_screen.set(false);
        self.show_error(self.change(|t| t.answer(answer, &place(), now_ms())));
        self.ivars().idle.borrow_mut().answered();
    }

    // MARK: Messages

    fn show_error(&self, result: Result<()>) {
        if let Err(error) = result {
            self.alert("Something went wrong", &error.to_string());
        }
    }

    fn alert(&self, title: &str, text: &str) {
        let alert = NSAlert::new(self.mtm());
        alert.setMessageText(&ns(title));
        alert.setInformativeText(&ns(text));
        #[allow(deprecated)]
        NSApplication::sharedApplication(self.mtm()).activateIgnoringOtherApps(true);
        alert.runModal();
    }
}

pub fn idle_after() -> i64 {
    Defaults::seconds(Defaults::IDLE_AFTER, IDLE_AFTER_S)
}

pub fn break_after() -> i64 {
    Defaults::seconds(Defaults::BREAK_AFTER, BREAK_AFTER_S)
}

pub fn stand_up_after() -> i64 {
    Defaults::seconds(Defaults::STANDUP_INTERVAL, STAND_UP_AFTER_S)
}

pub fn place() -> Place {
    let first = NSCalendar::currentCalendar().firstWeekday() as i8;
    Place { zone: TimeZone::system(), week_starts: Weekday::from_sunday_one_offset(first).unwrap_or(Weekday::Monday) }
}

thread_local!(static PIP: OnceCell<Retained<Pip>> = const { OnceCell::new() });

pub fn start(app: AppHandle, tracker: Tracker, sync: Arc<BackgroundSync>) {
    let mtm = MainThreadMarker::new().expect("Pip starts on the main thread");
    let pip = Pip::new(app, tracker, sync, mtm);
    PIP.with(|p| {
        let _ = p.set(pip.clone());
    });
    pip.set_up();
}

/// Only does something on the main thread, once Pip has started.
pub fn with_pip<T: Default>(body: impl FnOnce(&Pip) -> T) -> T {
    let pip = PIP.with(|p| p.get().cloned());
    pip.map(|p| body(&p)).unwrap_or_default()
}
