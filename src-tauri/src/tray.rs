use super::{Recorder, webview};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tauri::{
    AppHandle, Manager,
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::ManagerExt;

struct Controls {
    capture: MenuItem<tauri::Wry>,
    login: CheckMenuItem<tauri::Wry>,
    message: MenuItem<tauri::Wry>,
    opening: AtomicBool,
}

pub fn show(app: &AppHandle) {
    let Some(controls) = app.try_state::<Controls>() else {
        return;
    };
    if controls.opening.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    // Creating a WebView synchronously inside a Windows menu or IPC callback
    // can deadlock. Tauri dispatches platform work from this blocking task.
    tauri::async_runtime::spawn_blocking(move || {
        let result = if let Some(window) = app.get_webview_window("main") {
            window
                .unminimize()
                .and_then(|()| window.show())
                .and_then(|()| window.set_focus())
        } else {
            webview::open(&app)
        };
        let controls = app.state::<Controls>();
        controls.opening.store(false, Ordering::Release);
        if result.is_err() {
            let _ = controls
                .message
                .set_text("Could not open history. Choose Open to retry.");
        }
    });
}

pub fn install(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open", true, None::<&str>)?;
    let capture = MenuItem::with_id(app, "capture", "Pause recording", true, None::<&str>)?;
    let enabled = app.autolaunch().is_enabled();
    let login = CheckMenuItem::with_id(
        app,
        "login",
        "Start with Windows",
        enabled.is_ok(),
        matches!(enabled, Ok(true)),
        None::<&str>,
    )?;
    let message = MenuItem::with_id(
        app,
        "status",
        if enabled.is_ok() {
            "Starting"
        } else {
            "Autostart status unavailable"
        },
        false,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &capture, &login, &message, &quit])?;
    let mut tray = TrayIconBuilder::with_id("recorder")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("What Happened?")
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                show(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show(app),
            "capture" => app.state::<Arc<Recorder>>().toggle(),
            "login" => toggle_login(app),
            "quit" => app.exit(0),
            _ => (),
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    app.manage(Controls {
        capture,
        login,
        message,
        opening: AtomicBool::new(false),
    });
    Ok(())
}

fn toggle_login(app: &AppHandle) {
    let controls = app.state::<Controls>();
    let manager = app.autolaunch();
    let result = manager.is_enabled().and_then(|enabled| {
        if enabled {
            manager.disable()
        } else {
            manager.enable()
        }
    });
    if let Ok(actual) = manager.is_enabled() {
        let _ = controls.login.set_checked(actual);
    }
    if result.is_err() {
        let _ = controls
            .message
            .set_text("Could not change Windows autostart");
    }
}

pub fn status(app: &AppHandle, paused: bool, storage_error: bool) {
    if let Some(controls) = app.try_state::<Controls>() {
        let _ = controls.capture.set_text(if paused {
            "Resume recording"
        } else {
            "Pause recording"
        });
        let state = app.state::<Arc<Recorder>>();
        let current = state.status.lock().unwrap().state;
        let _ = controls.message.set_text(if storage_error {
            "Storage unavailable"
        } else {
            match current {
                "paused" => "Recording paused",
                "starting" => "Starting",
                "recording" => "Recording",
                "degraded" => "Partial coverage",
                _ => "Recorder unavailable",
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "round trips a temporary HKCU startup entry"]
    fn windows_autostart_roundtrip() {
        let key = format!("What Happened validation {}", std::process::id());
        let app = tauri::Builder::default()
            .any_thread()
            .plugin(
                tauri_plugin_autostart::Builder::new()
                    .app_name(key)
                    .args(["--background"])
                    .build(),
            )
            .build(tauri::generate_context!())
            .unwrap();
        let manager = app.autolaunch();
        assert!(!manager.is_enabled().unwrap());
        manager.enable().unwrap();
        let enabled = manager.is_enabled();
        manager.disable().unwrap();
        assert!(enabled.unwrap());
        assert!(!manager.is_enabled().unwrap());
    }
}
