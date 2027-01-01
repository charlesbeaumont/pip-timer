//! What Pip says by itself: a question about time the user was away while
//! tracking, and a reminder that nothing is tracked.

use std::ptr::NonNull;
use std::sync::mpsc::channel;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{Bool, ProtocolObject};
use objc2_foundation::*;
use objc2_user_notifications::*;
use pip_core::{now_ms, Answer, Category, Entry};
use serde::Serialize;

use crate::mac::ns;
use crate::pip::place;

const REQUEST: &str = "PIP_RECOVERY";
const UNTRACKED: &str = "PIP_UNTRACKED";
const TRACK: &str = "TRACK:";
const STOP_AT_GAP: &str = "STOP_AT_GAP";
const CONTINUE: &str = "CONTINUE";
const STOP_AND_RESUME: &str = "STOP_AND_RESUME";

#[derive(Clone, Copy)]
pub enum Reason {
    Idle,
    Sleep,
    Crash,
}

impl Reason {
    fn id(self) -> &'static str {
        match self {
            Reason::Idle => "PIP_IDLE",
            Reason::Sleep => "PIP_SLEEP",
            Reason::Crash => "PIP_CRASH",
        }
    }

    fn stop_title(self) -> &'static str {
        match self {
            Reason::Idle => "Stop at inactivity time",
            Reason::Sleep => "Stop at sleep time",
            Reason::Crash => "Stop at last activity",
        }
    }

    fn text(self, entry: &Entry, name: &str, gap_start: i64) -> (String, String) {
        let away = length(now_ms() - gap_start);
        let since = clock(gap_start);
        match self {
            Reason::Idle => (format!("Inactive for {away}"), format!("Tracking {name} — inactive since {since}. What would you like to do?")),
            Reason::Sleep => (format!("Asleep for {away}"), format!("Tracking {name} — closed lid at {since}. What would you like to do?")),
            Reason::Crash => (
                "Pip didn't quit cleanly".into(),
                format!("Tracking {name} from {} — last seen at {since} ({away} ago). What should I do with the time?", clock(entry.started_at)),
            ),
        }
    }
}

pub fn set_up(delegate: &ProtocolObject<dyn UNUserNotificationCenterDelegate>) {
    let center = UNUserNotificationCenter::currentNotificationCenter();
    center.setDelegate(Some(delegate));
    offer(&[]);
    ask_permission(|_| {});
}

fn action(id: &str, title: &str) -> Retained<UNNotificationAction> {
    UNNotificationAction::actionWithIdentifier_title_options(&ns(id), &ns(title), UNNotificationActionOptions::empty())
}

/// macOS wants the buttons of every kind of notification at once.
fn offer(tracks: &[Category]) {
    let mut kinds = [Reason::Idle, Reason::Sleep, Reason::Crash].map(|reason| {
        let actions = [action(STOP_AT_GAP, reason.stop_title()), action(CONTINUE, "Continue tracking"), action(STOP_AND_RESUME, "Stop and resume now")];
        UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
            &ns(reason.id()),
            &NSArray::from_retained_slice(&actions),
            &NSArray::new(),
            UNNotificationCategoryOptions::CustomDismissAction,
        )
    })
    .to_vec();
    let tracks: Vec<_> = tracks.iter().map(|c| action(&format!("{TRACK}{}", c.id), &c.name)).collect();
    kinds.push(UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
        &ns(UNTRACKED),
        &NSArray::from_retained_slice(&tracks),
        &NSArray::new(),
        UNNotificationCategoryOptions::empty(),
    ));
    UNUserNotificationCenter::currentNotificationCenter().setNotificationCategories(&NSSet::from_retained_slice(&kinds));
}

/// Says that nothing is tracked, with a button for each category.
pub fn show_untracked(categories: &[Category]) {
    offer(categories);
    let content = UNMutableNotificationContent::new();
    content.setTitle(&ns("Nothing is being tracked"));
    content.setBody(&ns("You have been active for 5 minutes. What are you working on?"));
    content.setCategoryIdentifier(&ns(UNTRACKED));
    send(UNTRACKED, content, || {});
}

pub fn show(reason: Reason, entry: &Entry, name: &str, gap_start: i64, not_shown: impl Fn() + Clone + 'static) {
    let (title, body) = reason.text(entry, name, gap_start);
    let content = UNMutableNotificationContent::new();
    content.setTitle(&ns(&title));
    content.setBody(&ns(&body));
    content.setCategoryIdentifier(&ns(reason.id()));
    content.setInterruptionLevel(UNNotificationInterruptionLevel::TimeSensitive);
    send(REQUEST, content, not_shown);
}

fn send(id: &str, content: Retained<UNMutableNotificationContent>, not_shown: impl Fn() + Clone + 'static) {
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&ns(id), &content, None);
    ask_permission(move |granted| {
        if !granted {
            return not_shown();
        }
        let not_shown = not_shown.clone();
        let added = RcBlock::new(move |error: *mut NSError| {
            if let Some(error) = unsafe { error.as_ref() } {
                eprintln!("[Pip] could not notify: {}", error.localizedDescription());
                not_shown();
            }
        });
        UNUserNotificationCenter::currentNotificationCenter().addNotificationRequest_withCompletionHandler(&request, Some(&added));
    });
}

pub fn remove() {
    withdraw(REQUEST);
}

pub fn remove_untracked() {
    withdraw(UNTRACKED);
}

/// Nothing on the screen can outlive the Pip that can act on it.
pub fn remove_all() {
    remove();
    remove_untracked();
}

fn withdraw(id: &str) {
    let center = UNUserNotificationCenter::currentNotificationCenter();
    let ids: Retained<NSArray<NSString>> = NSArray::from_retained_slice(&[ns(id)]);
    center.removeDeliveredNotificationsWithIdentifiers(&ids);
    center.removePendingNotificationRequestsWithIdentifiers(&ids);
}

/// What macOS does with them, which only the user can change.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Notifications {
    Stay,
    Disappear,
    Off,
}

/// Waits for macOS, so never on the main thread. None when it does not answer.
pub fn allowed() -> Option<Notifications> {
    let (tell, answer) = channel();
    let read = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
        let settings = unsafe { settings.as_ref() };
        // The style is there even when the user does not allow them.
        let is_allowed = settings.authorizationStatus() == UNAuthorizationStatus::Authorized;
        let _ = tell.send(match settings.alertStyle() {
            UNAlertStyle::Alert if is_allowed => Notifications::Stay,
            UNAlertStyle::Banner if is_allowed => Notifications::Disappear,
            _ => Notifications::Off,
        });
    });
    UNUserNotificationCenter::currentNotificationCenter().getNotificationSettingsWithCompletionHandler(&read);
    answer.recv_timeout(Duration::from_secs(2)).ok()
}

pub enum Reply {
    Recover(Answer),
    Track(String),
    Open,
}

pub fn reply(request: &str, action: &str) -> Reply {
    if request == UNTRACKED {
        return action.strip_prefix(TRACK).map_or(Reply::Open, |id| Reply::Track(id.into()));
    }
    Reply::Recover(match action {
        STOP_AT_GAP => Answer::StopAtGap,
        STOP_AND_RESUME => Answer::StopAndResume,
        _ => Answer::Continue,
    })
}

/// macOS only shows its question the first time, after that this returns the user's choice.
fn ask_permission(then: impl Fn(bool) + 'static) {
    let answered = RcBlock::new(move |granted: Bool, _: *mut NSError| {
        if !granted.as_bool() {
            eprintln!("[Pip] notifications are off, so Pip cannot ask or remind");
        }
        then(granted.as_bool());
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound, &answered);
}

fn clock(at: i64) -> String {
    let at = jiff::Timestamp::from_millisecond(at).unwrap_or_default().to_zoned_datetime(place().zone);
    format!("{:02}:{:02}", at.hour(), at.minute())
}

fn length(ms: i64) -> String {
    match ms / 1000 {
        s if s < 60 => format!("{s} sec"),
        s if s < 3600 => format!("{} min", s / 60),
        s if s < 86_400 => format!("{:.1} h", s as f64 / 3600.0),
        s => format!("{:.1} d", s as f64 / 86_400.0),
    }
}
