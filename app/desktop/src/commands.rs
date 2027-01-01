//! What the window can ask for.

use std::sync::Arc;

use jiff::civil::Date;
use jiff::ToSpan;
use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
use pip_core::*;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::mac::ns;
use crate::mac::{self, Defaults};
use crate::pip::{break_after, idle_after, place, stand_up_after, with_pip};
use crate::prompts::{self, Notifications};
use crate::window;

type Answer<T> = std::result::Result<T, String>;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    today: Date,
    /// 0 is Monday.
    week_starts: i8,
    active: Option<Active>,
    last_category: Option<String>,
    /// In the user's order, with the removed ones that old entries still have.
    categories: Vec<Category>,
    sync: SyncStatus,
    /// Every day the figures of the chosen one need, oldest first.
    days: Vec<Day>,
    /// The two months before today, each day only up to the time it is now.
    by_now: Vec<Day>,
    blocks: Vec<Block>,
    can_undo: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Active {
    category: String,
    started_at: i64,
}

/// Everything the window shows around one day. Without a day, today.
#[tauri::command]
pub fn view(day: Option<Date>) -> Answer<View> {
    with_pip(|pip| Some(look(pip, day))).unwrap_or_else(|| Err("Pip is still starting".into()))
}

fn look(pip: &crate::pip::Pip, day: Option<Date>) -> Answer<View> {
    use objc2::DefinedClass;
    let (place, now) = (place(), now_ms());
    let today = place.today(now);
    let day = day.unwrap_or(today);
    let first = day.first_of_month().saturating_sub(12.months());
    let next = day.last_of_month().saturating_add(8.days());
    let tracker = pip.ivars().tracker.borrow();
    Ok(View {
        today,
        week_starts: place.week_starts.to_monday_zero_offset(),
        active: tracker.active().map(|e| Active { category: e.category.clone(), started_at: e.started_at }),
        last_category: tracker.last_category().map(|c| c.id.clone()),
        categories: tracker.all_categories().to_vec(),
        sync: pip.ivars().sync.status(),
        days: tracker.days(first, next, now).map_err(text)?,
        by_now: tracker.days_by_now(62, &place, now).map_err(text)?,
        blocks: tracker.blocks(day, now).map_err(text)?,
        can_undo: tracker.can_undo(),
    })
}

#[tauri::command]
pub fn start(category: &str) {
    with_pip(|pip| pip.start(category));
}

#[tauri::command]
pub fn stop() {
    with_pip(|pip| pip.stop());
}

/// Returns its id, or nothing when it would end before it starts.
#[tauri::command]
pub fn add_entry(day: Date, category: &str, start: u16, end: u16) -> Answer<Option<String>> {
    changing(|t| t.add_entry(day, category, start, end, &place(), now_ms()))
}

/// Returns false when the times are not possible.
#[tauri::command]
pub fn edit_entry(id: &str, edit: EntryEdit) -> Answer<bool> {
    changing(|t| t.edit_entry(id, &edit, now_ms()))
}

#[tauri::command]
pub fn delete_entry(id: &str) -> Answer<()> {
    changing(|t| t.delete_entry(id, now_ms()))
}

/// Returns the day of the entry it changed back.
#[tauri::command]
pub fn undo() -> Answer<Option<Date>> {
    changing(|t| t.undo(now_ms()))
}

/// Returns false when the name is empty, too long or in use.
#[tauri::command]
pub fn save_category(edit: CategoryEdit) -> Answer<bool> {
    changing(|t| t.save_category(edit, now_ms()))
}

#[tauri::command]
pub fn order_categories(ids: Vec<String>) -> Answer<()> {
    changing(|t| t.order_categories(&ids, now_ms()))
}

/// Returns false for the only one left.
#[tauri::command]
pub fn remove_category(id: &str) -> Answer<bool> {
    changing(|t| t.remove_category(id, now_ms()))
}

fn changing<T: Default>(change: impl FnOnce(&mut Tracker) -> Result<T>) -> Answer<T> {
    with_pip(|pip| Some(pip.change(change))).unwrap_or(Ok(T::default())).map_err(text)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    launch_at_login: bool,
    stand_up_after: i64,
    break_after: i64,
    idle_after: i64,
    notifications: Option<Notifications>,
    version: String,
}

/// Waits for macOS, which answers on another thread.
#[tauri::command(async)]
pub fn preferences(app: AppHandle) -> Preferences {
    Preferences {
        launch_at_login: mac::launches_at_login(),
        stand_up_after: stand_up_after(),
        break_after: break_after(),
        idle_after: idle_after(),
        notifications: prompts::allowed(),
        version: format!("{} {}", app.package_info().name, app.package_info().version),
    }
}

#[tauri::command]
pub fn set_launch_at_login(on: bool) -> Answer<()> {
    mac::launch_at_login(on)
}

#[tauri::command]
pub fn open_notification_settings(app: AppHandle) {
    mac::open_notification_settings(&app.config().identifier);
}

/// Light, dark, or without either the same as macOS. The glass follows it.
#[tauri::command]
pub fn set_appearance(app: AppHandle, dark: Option<bool>) {
    window::set_appearance(&app, dark);
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum After {
    StandUp,
    Break,
    Idle,
}

#[tauri::command]
pub fn set_after(what: After, seconds: i64) {
    let key = match what {
        After::StandUp => Defaults::STANDUP_INTERVAL,
        After::Break => Defaults::BREAK_AFTER,
        After::Idle => Defaults::IDLE_AFTER,
    };
    with_pip(|pip| pip.set_seconds(key, seconds));
}

/// Returns once everything is exchanged, or it failed.
#[tauri::command(async)]
pub fn sync_now(sync: State<Arc<BackgroundSync>>) {
    sync.sync_and_wait();
}

/// Connects with the code on the clipboard, so the token never enters the page.
#[tauri::command(async)]
pub fn connect(sync: State<Arc<BackgroundSync>>) -> Answer<()> {
    let copied = NSPasteboard::generalPasteboard().stringForType(unsafe { NSPasteboardTypeString });
    let config = copied.and_then(|code| SyncConfig::from_code(&code.to_string()));
    sync.connect(config.ok_or("There is no sync code on the clipboard")?).map_err(text)
}

#[tauri::command]
pub fn copy_code(sync: State<Arc<BackgroundSync>>) -> bool {
    let Some(config) = sync.config() else { return false };
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    // Asks clipboard managers not to keep the token.
    board.setString_forType(&ns(""), &ns("org.nspasteboard.ConcealedType"));
    board.setString_forType(&ns(&config.code()), unsafe { NSPasteboardTypeString })
}

#[tauri::command]
pub fn disconnect(sync: State<Arc<BackgroundSync>>) {
    sync.disconnect();
}

#[tauri::command]
pub fn drawn(app: AppHandle) {
    window::drawn(&app);
}

fn text(error: Error) -> String {
    error.to_string()
}
