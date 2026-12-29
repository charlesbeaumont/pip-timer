//! The one window. It is made hidden when the menu opens and never destroyed,
//! so it is there the moment the user asks for it.

use std::sync::Mutex;

use tauri::{AppHandle, Manager, TitleBarStyle, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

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
            .visible(false)
            .center()
            .build()
            .inspect_err(|e| eprintln!("[Pip] could not make the window: {e}"))
            .ok()
    })
}
