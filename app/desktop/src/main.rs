#[cfg(feature = "check")]
mod check;
mod commands;
mod mac;
mod menu;
mod pip;
mod prompts;
mod window;

use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

use pip_core::{BackgroundSync, Store, Tracker};
use tauri::{ActivationPolicy, App, Manager, RunEvent, WindowEvent};

fn main() {
    if mac::already_running() {
        return;
    }
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::view,
            commands::start,
            commands::stop,
            commands::add_entry,
            commands::edit_entry,
            commands::delete_entry,
            commands::undo,
            commands::save_category,
            commands::order_categories,
            commands::remove_category,
            commands::preferences,
            commands::set_launch_at_login,
            commands::set_after,
            commands::open_notification_settings,
            commands::set_appearance,
            commands::sync_now,
            commands::connect,
            commands::copy_code,
            commands::disconnect,
            commands::drawn,
        ])
        .setup(set_up)
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("Pip could not start")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                pip::with_pip(|pip| pip.stop_before_quit());
                app.state::<Arc<BackgroundSync>>().finish(Duration::from_secs(2));
            }
        });
}

fn set_up(app: &mut App) -> Result<(), Box<dyn Error>> {
    app.set_activation_policy(ActivationPolicy::Accessory);
    let name = app.package_info().name.clone();
    let folder = app.path().data_dir()?.join(name);
    std::fs::create_dir_all(&folder)?;
    let store = Arc::new(Store::open(folder.join("pip.sqlite"))?);
    let tracker = Tracker::new(store.clone(), Box::new(mac::Defaults))?;

    let vault = mac::Keychain { service: format!("{}.sync", app.config().identifier) };
    let handle = app.handle().clone();
    let sync = Arc::new(BackgroundSync::start(store, Box::new(vault), move || {
        let _ = handle.run_on_main_thread(|| pip::with_pip(|pip| pip.synced()));
    }));
    app.manage(window::Opening::default());
    app.manage(sync.clone());
    pip::start(app.handle().clone(), tracker, sync);
    #[cfg(feature = "check")]
    check::start();
    Ok(())
}
