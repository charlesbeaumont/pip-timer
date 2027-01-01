//! The one window. It is made hidden when the menu opens and never destroyed,
//! so it is there the moment the user asks for it.

use std::sync::Mutex;

use objc2_app_kit::{NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSWindow};
use tauri::utils::config::WindowEffectsConfig;
use tauri::window::{Effect, EffectState};
use tauri::{AppHandle, LogicalPosition, Manager, TitleBarStyle, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

#[derive(Default)]
pub struct Opening(Mutex<Progress>);

#[derive(Default)]
struct Progress {
    drawn: bool,
    wanted: bool,
}

pub fn prepare(app: &AppHandle) {
    if app.get_webview_window("main").is_some() {
        return;
    }
    let app = app.clone();
    // After the menu is on screen, making a window takes a moment.
    let later = app.clone();
    let _ = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(60));
        let _ = app.run_on_main_thread(move || {
            window(&later);
        });
    });
}

pub fn open(app: &AppHandle) {
    let state = app.state::<Opening>();
    let mut progress = state.0.lock().unwrap();
    progress.wanted = !progress.drawn;
    let drawn = progress.drawn;
    drop(progress);
    if drawn {
        show(app);
    } else {
        window(app);
    }
}

/// The page is drawn, so it can be shown to a user who is waiting for it.
pub fn drawn(app: &AppHandle) {
    let state = app.state::<Opening>();
    let wanted = {
        let mut progress = state.0.lock().unwrap();
        progress.drawn = true;
        std::mem::take(&mut progress.wanted)
    };
    if wanted {
        show(app);
    }
}

/// Only this window: the menu and the menu bar item keep following macOS.
pub fn set_appearance(app: &AppHandle, dark: Option<bool>) {
    let Some(window) = app.get_webview_window("main").and_then(|w| w.ns_window().ok()) else { return };
    let window: &NSWindow = unsafe { &*window.cast() };
    let name = dark.map(|dark| unsafe { if dark { NSAppearanceNameDarkAqua } else { NSAppearanceNameAqua } });
    window.setAppearance(name.and_then(NSAppearance::appearanceNamed).as_deref());
}

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main").or_else(|| {
        WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
            .title("Pip")
            .inner_size(920.0, 776.0)
            .min_inner_size(420.0, 480.0)
            .title_bar_style(TitleBarStyle::Overlay)
            .hidden_title(true)
            .traffic_light_position(LogicalPosition::new(18.0, 22.0))
            // macOS blurs what is behind the window, or draws it solid with Reduce transparency.
            .transparent(true)
            .effects(WindowEffectsConfig { effects: vec![Effect::UnderWindowBackground], state: Some(EffectState::Active), ..Default::default() })
            .visible(false)
            .center()
            .build()
            .inspect_err(|e| eprintln!("[Pip] could not make the window: {e}"))
            .ok()
    })
}
