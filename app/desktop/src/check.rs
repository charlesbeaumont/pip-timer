//! Drives the real menu, window, clock and prompts, and prints what works.
//! Only in builds with the `check` feature, which have their own name and data.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::{AnyThread, DefinedClass, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_user_notifications::*;
use objc2_web_kit::WKWebView;
use pip_core::*;
use tauri::{Listener, Manager, WebviewWindow};

use crate::mac::{Defaults, Keychain};
use crate::pip::{place, with_pip, Pip};
use crate::{prompts, window};

static FAILED: AtomicBool = AtomicBool::new(false);

fn check(what: &str, ok: bool) {
    println!("  {}  {what}", if ok { "ok  " } else { "FAIL" });
    FAILED.fetch_or(!ok, Ordering::Relaxed);
}

fn skip(what: &str, why: &str) {
    println!("  skip  {what}: {why}");
}

const NOT_ALLOWED: &str = "allow notifications for Pip Check in System Settings";

fn notifications_allowed() -> bool {
    let (tell, status) = channel();
    let block = RcBlock::new(move |settings: std::ptr::NonNull<UNNotificationSettings>| {
        let _ = tell.send(unsafe { settings.as_ref() }.authorizationStatus());
    });
    UNUserNotificationCenter::currentNotificationCenter().getNotificationSettingsWithCompletionHandler(&block);
    wait(status) == UNAuthorizationStatus::Authorized
}

pub fn start() {
    let mode = std::env::args().nth(1);
    std::thread::spawn(move || {
        pause(500);
        match mode.as_deref() {
            Some("crash") => {
                let can_ask = notifications_allowed();
                on_main(move |pip| after_crash(pip, can_ask));
            }
            _ => everything(),
        }
        let failed = FAILED.load(Ordering::Relaxed);
        if failed || mode.is_none() {
            println!("{}", if failed { "FAILED" } else { "leaving a timer running, as if Pip crashed" });
            std::process::exit(failed.into());
        }
        on_main(|pip| NSApplication::sharedApplication(pip.mtm()).terminate(None));
    });
}

fn everything() {
    on_main(menu_and_timer);
    on_main(click_the_menu_bar);
    pause(1500);
    on_main(|pip| {
        check("the clock ticks while the menu is open", pip.ivars().menu_is_open.get() && title(pip) == " 01:00");
        pip.ivars().menu.cancelTracking();
        check("opening the menu prepares the window, hidden", main_window(pip).is_some_and(|w| !w.is_visible().unwrap()));
    });
    pause(1000);
    opening_the_window();
    entries_in_the_window();
    let can_ask = notifications_allowed();
    on_main(move |pip| sleep_and_prompts(pip, can_ask));
    keychain();
    on_main(leave_running);
}

fn menu_and_timer(pip: &Pip) {
    println!("Menu and timer");
    let state = pip.ivars();
    pip.build_menu();
    let titles: Vec<String> = (0..state.menu.numberOfItems()).filter_map(|i| state.menu.itemAtIndex(i)).map(|i| i.title().to_string()).collect();
    check("holds only what is needed", titles == ["Start Tracker", "Reset Timer", "Open Pip…", "", "Maker", "Learning", "Manager", "Reactive", "", "Quit"]);
    check("nothing to start before the first category", !item(pip, "Start Tracker").unwrap().isEnabled() || item(pip, "Start Tracker").unwrap().action().is_none());
    click(pip, "Maker");
    check("a category starts its timer", active(pip).as_deref() == Some("maker") && state.tracker.borrow().started_here());
    pip.build_menu();
    check("and gets a checkmark", item(pip, "Maker").unwrap().state() == NSControlStateValueOn && item(pip, "Stop Tracker").is_some());
    let symbols = (0..state.menu.numberOfItems()).filter_map(|i| state.menu.itemAtIndex(i)).filter(|i| !i.isSeparatorItem());
    check("every item has its symbol", symbols.into_iter().all(|i| i.image().is_some()));
    click(pip, "Stop Tracker");
    check("a stop within 30 seconds leaves nothing", active(pip).is_none() && blocks(pip).is_empty());
    pip.build_menu();
    check("offers the last category", item(pip, "Start Tracker (Maker)").is_some());

    click(pip, "Maker");
    move_start(pip, 60);
    let button = state.item.button(pip.mtm()).unwrap();
    let width = |text: &str| {
        button.setTitle(&NSString::from_str(text));
        button.fittingSize().width
    };
    let widths = [" 11:11", " 00:00", " 48:48"].map(width);
    // The clock has to put the right time back.
    state.on_bar.take();
    check("the time in the menu bar always has the same width", widths.iter().all(|w| *w == widths[0]));
    check("the item is on screen", button.window().is_some_and(|w| w.frame().origin.x >= 0.0));
}

fn click_the_menu_bar(pip: &Pip) {
    // Opens a menu, which only returns once it closes.
    let button = pip.ivars().item.button(pip.mtm()).unwrap();
    unsafe { button.performSelector_withObject_afterDelay(objc2::sel!(performClick:), None, 0.0) };
}

fn opening_the_window() {
    println!("Window");
    let (tell, shown) = channel();
    let began = Instant::now();
    on_main(move |pip| {
        pip.ivars().app.once("check-shown", move |_| tell.send(()).unwrap());
        window::open(&pip.ivars().app);
        let _ = main_window(pip).unwrap().eval("requestAnimationFrame(() => requestAnimationFrame(() => window.__TAURI_INTERNALS__.invoke('plugin:event|emit', { event: 'check-shown', payload: null })))");
    });
    let drawn = shown.recv_timeout(Duration::from_secs(2)).is_ok();
    let took = began.elapsed().as_millis();
    if ask("document.visibilityState") == "hidden" {
        skip("opens within 300 ms", "macOS draws nothing while the screen is locked");
    } else {
        check(&format!("opens and draws in {took} ms"), drawn && took < 300);
    }
    on_main(|pip| check("is in front", main_window(pip).unwrap().is_visible().unwrap()));
    check("shows the running timer", ask("document.querySelector('.timer').innerText").contains("Maker") && ask("document.querySelector('.timer').innerText").contains("1h 00m"));
    check("shows the day on a line", ask("String(document.querySelectorAll('.day-line .block').length)") == "1");
    on_main(|pip| {
        let window = ns_window(pip);
        check("is see-through, with macOS blurring what is behind it", !window.isOpaque() && has_glass(&window.contentView().unwrap()));
    });
}

fn entries_in_the_window() {
    println!("Entries");
    on_main(|pip| pip.stop());
    on_main(|pip| {
        let add = |t: &mut Tracker| t.add_entry(place().today(now_ms()), "maker", 0, 1, &place(), now_ms());
        check("a first entry for the row to edit", pip.change(add).unwrap().is_some());
    });
    pause(300);
    type_in("Duration", "1:30");
    on_main(|pip| check("typing a duration moves the end", first(pip) == ("maker".into(), 0, Some(90))));
    type_in("Start", "0:15");
    on_main(|pip| check("typing a start keeps the end", first(pip) == ("maker".into(), 15, Some(90))));
    type_in("End", "2");
    on_main(|pip| check("typing an end keeps the start", first(pip) == ("maker".into(), 15, Some(120))));
    check("and shows at once", ask("document.querySelector('.entry [aria-label=Duration]').value") == "1h 45m");
    ask("document.querySelector('.entry .category-field').click()");
    pause(200);
    snapshot("entry");
    ask("document.querySelectorAll('.menu button')[3].click()");
    pause(300);
    on_main(|pip| check("a category is two clicks", first(pip).0 == "reactive"));
    type_in("Duration", "0");
    check("an impossible time is refused", ask("document.querySelector('main').innerText").contains("not possible") && ask("document.querySelector('.entry [aria-label=Duration]').value") == "1h 45m");
    ask("window.dispatchEvent(new KeyboardEvent('keydown', { key: 'z', metaKey: true, bubbles: true, cancelable: true }))");
    pause(300);
    on_main(|pip| check("⌘Z takes back the last change", first(pip).0 == "maker"));
    press("c");
    pause(400);
    check("c adds an entry, ready to type in", ask("document.activeElement.ariaLabel ?? ''") == "Start" && ask("String(document.querySelectorAll('.entry').length)") == "3");
    ask("document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))");
    pause(400);
    check("Esc takes it away again", ask("String(document.querySelectorAll('.entry').length)") == "2");
    on_main(|pip| {
        let add = |t: &mut Tracker| t.add_entry(place().today(now_ms()), "maker", 150, 180, &place(), now_ms());
        check("an entry half an hour later", pip.change(add).unwrap().is_some());
    });
    pause(300);
    snapshot("track");
    ask("document.querySelector('.hole').click()");
    pause(200);
    ask("document.querySelectorAll('.menu button')[2].click()");
    pause(300);
    on_main(|pip| check("a hole is filled with two clicks", blocks(pip).iter().any(|b| (b.category.as_str(), b.start, b.end) == ("manager", 120, Some(150)))));
    let mut heights = Vec::new();
    for (number, name, chart) in [("1", "day", ".bars"), ("2", "week", ".bars"), ("3", "month", ".month")] {
        press(number);
        pause(200);
        check(&format!("{number} shows the {name}"), ask("document.querySelector('.figures').innerText").contains('%') && ask(&format!("String(!!document.querySelector('.chart {chart}'))")) == "true");
        heights.push(ask("JSON.stringify([...document.querySelectorAll('.chart, .trend')].map((c) => { const { y, height } = c.getBoundingClientRect(); return [y, height] }))"));
        snapshot(name);
    }
    check("with the charts in the same place", heights.iter().all(|h| *h == heights[0]));
    ask("document.querySelector('.category-row').click()");
    pause(100);
    check("a click on a category shows only its hours", ask("document.querySelector('main').innerText").contains("Maker only"));
    press("h");
    pause(100);
    check("h shows how well time was spent", ask("document.querySelector('main').innerText").contains("Well spent per day"));
    press("h");
    press("e");
    pause(200);
    ask("document.querySelector('.entry .remove').click()");
    pause(300);
    on_main(|pip| check("a click deletes an entry", blocks(pip).iter().all(|b| b.start != 15)));

    categories_in_the_window();
    settings_in_the_window();
    on_main(|pip| {
        let window = main_window(pip).unwrap();
        let _ = window.close();
    });
    pause(200);
    on_main(|pip| check("closing hides it and keeps Pip running", main_window(pip).is_some_and(|w| !w.is_visible().unwrap())));
}

fn categories_in_the_window() {
    println!("Categories");
    press("m");
    pause(200);
    ask("document.querySelector('.category').click()");
    pause(200);
    check("a click on a category in the settings opens it for editing", ask("document.querySelector('.popover')?.ariaLabel ?? ''") == "Edit Maker");
    snapshot("popover");
    fill_name("Making");
    ask("document.querySelector('.popover [role=switch]').click()");
    save();
    on_main(|pip| {
        pip.build_menu();
        let maker = pip.ivars().tracker.borrow().categories().next().cloned().unwrap();
        check("a new name reaches the menu and keeps its entries", item(pip, "Making").is_some() && maker.id == "maker" && !maker.well_spent);
    });

    ask("document.querySelector('.add').click()");
    pause(200);
    fill_name("Admin");
    ask("document.querySelector('[aria-label=Coffee]').click()");
    save();
    on_main(|pip| {
        click(pip, "Admin");
        check("a new one can be tracked", active(pip).as_deref() == Some("admin"));
        check("and has its symbol in the menu", item(pip, "Admin").unwrap().image().is_some());
        pip.stop();
    });
    snapshot("categories");
    ask("[...document.querySelectorAll('.category')].find((c) => c.innerText.includes('Admin')).click()");
    pause(200);
    ask("document.querySelector('.popover .first').click()");
    pause(100);
    ask("document.querySelector('.popover .danger').click()");
    pause(300);
    on_main(|pip| {
        pip.build_menu();
        check("a removed one leaves the menu", item(pip, "Admin").is_none() && item(pip, "Making").is_some());
    });
}

fn settings_in_the_window() {
    println!("Settings");
    ask("document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }))");
    pause(200);
    let colour = || ask("getComputedStyle(document.documentElement).getPropertyValue('--bg').trim()");
    let look = |theme: &str, mode: &str| {
        ask(&format!("for (const t of ['{theme}', '{mode}']) [...document.querySelectorAll('.themes button, .modes button')].find((b) => b.innerText.trim() === t).click()"));
        pause(300);
        colour()
    };
    check("→ opens the themes, which change the window", look("Matcha", "Light") == "#f5f6ee" && look("Nami", "Dark") == "#11141a");
    check("and are remembered", ask("localStorage.getItem('pip:look')") == r#"{"family":"Nami","mode":"dark"}"#);
    on_main(|pip| check("the glass turns dark with it", ns_window(pip).effectiveAppearance().name().to_string().contains("Dark")));
    snapshot("nami");
    look("Washi", "System");
    ask("document.querySelectorAll('dialog .segments button')[2].click()");
    pause(200);
    check("General shows what is set", ask("[...document.querySelectorAll('select')].map((s) => s.value).join()") == "1800,600,300");
    ask("{ const s = document.querySelectorAll('select')[2]; Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(s, '180'); s.dispatchEvent(new Event('change', { bubbles: true })) }");
    pause(200);
    check("remembers a change", Defaults::seconds(Defaults::IDLE_AFTER, 0) == 180);
    Defaults::set_seconds(Defaults::IDLE_AFTER, 300);
    snapshot("general");
    ask("document.querySelectorAll('dialog .segments button')[3].click()");
    pause(200);
    check("offers to connect sync", ask("document.querySelector('dialog').innerText").contains("Paste code"));
    snapshot("sync");
    ask("document.querySelector('dialog').close()");
    pause(200);
    press("?");
    pause(200);
    check("? lists the shortcuts", ask("document.querySelector('dialog')?.innerText ?? ''").contains("Start / stop"));
    snapshot("shortcuts");
    ask("document.querySelector('dialog').close()");
    pause(100);
    press("s");
    pause(200);
    on_main(|pip| {
        check("s starts the timer", active(pip).is_some());
        pip.stop();
    });
}

fn press(key: &str) {
    ask(&format!("window.dispatchEvent(new KeyboardEvent('keydown', {{ key: '{key}', bubbles: true, cancelable: true }}))"));
}

fn save() {
    ask("document.querySelector('.popover [type=submit]').click()");
    pause(300);
}

fn sleep_and_prompts(pip: &Pip, can_ask: bool) {
    println!("Sleep");
    pip.start("manager");
    let post = |name: &NSNotificationName| unsafe { NSWorkspace::sharedWorkspace().notificationCenter().postNotificationName_object(name, None) };
    let (sleep, wake) = unsafe { (NSWorkspaceWillSleepNotification, NSWorkspaceDidWakeNotification) };
    post(sleep);
    post(wake);
    check("a short sleep asks nothing", pip.ivars().tracker.borrow().prompt().is_none() && active(pip).is_some());
    Defaults::set_seconds(Defaults::IDLE_AFTER, 1);
    post(sleep);
    std::thread::sleep(Duration::from_millis(1100));
    post(wake);
    check("a long one asks what to do with the time", pip.ivars().tracker.borrow().prompt().is_some());
    let since = || pip.ivars().tracker.borrow().prompt().map(|p| p.gap_start);
    let first = since();
    post(sleep);
    std::thread::sleep(Duration::from_millis(1100));
    post(wake);
    check("sleeping again keeps that one question", first.is_some() && since() == first);
    if !can_ask {
        skip("the question reaches the screen", NOT_ALLOWED);
    }
    Defaults::set_seconds(Defaults::IDLE_AFTER, 300);
    pip.stop();
    check("stopping withdraws the question", pip.ivars().tracker.borrow().prompt().is_none());
    pip.replied(prompts::reply("PIP_UNTRACKED", "TRACK:learning"));
    check("a button in the reminder starts its category", active(pip).as_deref() == Some("learning"));
    pip.stop();
}

fn keychain() {
    println!("Keychain");
    let vault = Keychain { service: "com.charlesbeaumont.PipCheck.sync".into() };
    let codes = ["https://a.example#one", "https://b.example#two"].map(|c| SyncConfig::from_code(c).unwrap());
    vault.remove();
    let saved = codes.iter().all(|c| vault.save(c).is_ok() && vault.load().as_ref() == Some(c));
    check("keeps and replaces the sync code", saved);
    vault.remove();
    check("and forgets it", vault.load().is_none());
}

fn leave_running(pip: &Pip) {
    pip.start("learning");
    move_start(pip, 45);
    Defaults::set_moment("lastAliveAt", Some(now_ms() - 20 * 60_000));
}

fn after_crash(pip: &Pip, can_ask: bool) {
    println!("Launch after a crash");
    let state = pip.ivars();
    check("the timer still runs", active(pip).as_deref() == Some("learning"));
    let gap = state.tracker.borrow().prompt().map(|p| now_ms() - p.gap_start);
    if can_ask {
        check("asks about the time since Pip was last alive", gap.is_some_and(|g| (1200..1230).contains(&(g / 1000))));
    } else {
        skip("asks about the time since Pip was last alive", NOT_ALLOWED);
    }
    pip.start("maker");
    let ended = blocks(pip).into_iter().find(|b| b.category == "learning");
    check("starting something else keeps the time up to the crash", ended.is_some_and(|b| (24 * 60_000..26 * 60_000).contains(&b.time)));
    move_start(pip, 10);
}

// MARK: Helpers

fn pause(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

fn on_main<T: Send + Default + 'static>(body: impl FnOnce(&Pip) -> T + Send + 'static) -> T {
    let (done, result) = channel();
    let block = RcBlock::new({
        let body = Cell::new(Some(body));
        move || {
            let _ = done.send(with_pip(body.take().unwrap()));
        }
    });
    // Common modes, so it also runs while a menu is open.
    unsafe {
        let main = NSRunLoop::mainRunLoop();
        main.performInModes_block(&NSArray::from_slice(&[NSRunLoopCommonModes]), &block);
        main.getCFRunLoop().wake_up();
    }
    wait(result)
}

fn wait<T>(result: Receiver<T>) -> T {
    result.recv_timeout(Duration::from_secs(10)).expect("Pip did not answer")
}

fn main_window(pip: &Pip) -> Option<WebviewWindow> {
    pip.ivars().app.get_webview_window("main")
}

fn ns_window(pip: &Pip) -> Retained<NSWindow> {
    unsafe { Retained::retain(main_window(pip).unwrap().ns_window().unwrap().cast()) }.unwrap()
}

fn has_glass(view: &NSView) -> bool {
    view.downcast_ref::<NSVisualEffectView>().is_some() || view.subviews().iter().any(|v| has_glass(&v))
}

/// Runs something in the page and returns what it gives as text.
fn ask(script: &str) -> String {
    let (tell, answer) = channel();
    let script = script.to_string();
    on_main(move |pip| {
        let _ = main_window(pip).unwrap().eval_with_callback(script, move |json| {
            let _ = tell.send(serde_json::from_str::<String>(&json).unwrap_or(json));
        });
    });
    wait(answer)
}

/// In the first entry, and saves it by leaving the field.
fn type_in(label: &str, text: &str) {
    let field = format!("document.querySelector('.entry [aria-label={label}]')");
    ask(&format!("{field}.focus()"));
    fill_field(&field, text);
    ask(&format!("{field}.dispatchEvent(new KeyboardEvent('keydown', {{ key: 'Enter', bubbles: true }}))"));
    pause(300);
}

fn fill_name(name: &str) {
    fill_field("document.querySelector('.popover .bare')", name);
}

fn fill_field(field: &str, text: &str) {
    pause(100);
    ask(&format!(
        "{{ const i = {field};
           Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, '{text}');
           i.dispatchEvent(new Event('input', {{ bubbles: true }})) }}"
    ));
}

fn snapshot(name: &str) {
    let Ok(folder) = std::env::var("PIP_SNAPSHOTS") else { return };
    let path = format!("{folder}/{name}.png");
    let (done, saved) = channel();
    on_main(move |pip| {
        let _ = main_window(pip).unwrap().with_webview(move |webview| {
            let view: &WKWebView = unsafe { &*webview.inner().cast() };
            let save = RcBlock::new(move |image: *mut NSImage, _: *mut NSError| {
                if let Some(data) = unsafe { image.as_ref() }.and_then(|i| i.TIFFRepresentation()) {
                    let rep = NSBitmapImageRep::initWithData(NSBitmapImageRep::alloc(), &data).unwrap();
                    let png = unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) };
                    let _ = std::fs::write(&path, png.unwrap().to_vec());
                }
                let _ = done.send(());
            });
            unsafe { view.takeSnapshotWithConfiguration_completionHandler(None, &save) };
        });
    });
    wait(saved);
}

fn item(pip: &Pip, title: &str) -> Option<Retained<NSMenuItem>> {
    pip.ivars().menu.itemWithTitle(&NSString::from_str(title))
}

fn click(pip: &Pip, title: &str) {
    pip.build_menu();
    let menu = &pip.ivars().menu;
    menu.performActionForItemAtIndex(menu.indexOfItemWithTitle(&NSString::from_str(title)));
}

fn title(pip: &Pip) -> String {
    pip.ivars().item.button(pip.mtm()).unwrap().title().to_string()
}

fn first(pip: &Pip) -> (String, u16, Option<u16>) {
    let block = pip.ivars().tracker.borrow().blocks(place().today(now_ms()), now_ms()).unwrap().remove(0);
    (block.category, block.start, block.end)
}

fn active(pip: &Pip) -> Option<String> {
    pip.ivars().tracker.borrow().active().map(|e| e.category.clone())
}

fn blocks(pip: &Pip) -> Vec<Block> {
    let now = now_ms();
    let (today, tracker) = (place().today(now), pip.ivars().tracker.borrow());
    [today.yesterday().unwrap(), today].into_iter().flat_map(|d| tracker.blocks(d, now).unwrap()).collect()
}

/// Behind Pip's back, as a sync would.
fn move_start(pip: &Pip, minutes: i64) {
    let app = &pip.ivars().app;
    let path = app.path().data_dir().unwrap().join(&app.package_info().name).join("pip.sqlite");
    let store = Store::open(path).unwrap();
    let active = store.running().unwrap().unwrap();
    let now = now_ms();
    store.save(&Entry { started_at: now - minutes * 60_000, ..active }, now).unwrap();
    pip.synced();
}
