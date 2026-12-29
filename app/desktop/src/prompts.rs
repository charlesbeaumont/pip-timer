//! The one question Pip asks: what to do with time the user was away.

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{Bool, ProtocolObject};
use objc2_foundation::*;
use objc2_user_notifications::*;
use pip_core::{now_ms, Answer, Entry};

use crate::mac::ns;
use crate::pip::place;

const REQUEST: &str = "PIP_RECOVERY";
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
    let action = |id: &str, title: &str| UNNotificationAction::actionWithIdentifier_title_options(&ns(id), &ns(title), UNNotificationActionOptions::empty());
    let categories = [Reason::Idle, Reason::Sleep, Reason::Crash].map(|reason| {
        let actions = [action(STOP_AT_GAP, reason.stop_title()), action(CONTINUE, "Continue tracking"), action(STOP_AND_RESUME, "Stop and resume now")];
        UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
            &ns(reason.id()),
            &NSArray::from_retained_slice(&actions),
            &NSArray::new(),
            UNNotificationCategoryOptions::CustomDismissAction,
        )
    });
    center.setNotificationCategories(&NSSet::from_retained_slice(&categories));
    ask_permission(|_| {});
}

pub fn show(reason: Reason, entry: &Entry, name: &str, gap_start: i64, not_shown: impl Fn() + Clone + 'static) {
    let (title, body) = reason.text(entry, name, gap_start);
    let content = UNMutableNotificationContent::new();
    content.setTitle(&ns(&title));
    content.setBody(&ns(&body));
    content.setCategoryIdentifier(&ns(reason.id()));
    content.setInterruptionLevel(UNNotificationInterruptionLevel::TimeSensitive);
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&ns(REQUEST), &content, None);
    ask_permission(move |granted| {
        if !granted {
            return not_shown();
        }
        let not_shown = not_shown.clone();
        let added = RcBlock::new(move |error: *mut NSError| {
            if let Some(error) = unsafe { error.as_ref() } {
                eprintln!("[Pip] could not ask: {}", error.localizedDescription());
                not_shown();
            }
        });
        UNUserNotificationCenter::currentNotificationCenter().addNotificationRequest_withCompletionHandler(&request, Some(&added));
    });
}

pub fn remove() {
    let center = UNUserNotificationCenter::currentNotificationCenter();
    let ids: Retained<NSArray<NSString>> = NSArray::from_retained_slice(&[ns(REQUEST)]);
    center.removeDeliveredNotificationsWithIdentifiers(&ids);
    center.removePendingNotificationRequestsWithIdentifiers(&ids);
}

pub fn answer(action: &str) -> Answer {
    match action {
        STOP_AT_GAP => Answer::StopAtGap,
        STOP_AND_RESUME => Answer::StopAndResume,
        _ => Answer::Continue,
    }
}

/// macOS only shows its question the first time, after that this returns the user's choice.
fn ask_permission(then: impl Fn(bool) + 'static) {
    let answered = RcBlock::new(move |granted: Bool, _: *mut NSError| {
        if !granted.as_bool() {
            eprintln!("[Pip] notifications are off, so Pip cannot ask about time away");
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
