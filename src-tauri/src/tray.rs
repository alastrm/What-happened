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

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    Ru,
}

impl Language {
    fn text(self, en: &'static str, ru: &'static str) -> &'static str {
        if self == Self::Ru { ru } else { en }
    }
}

fn preference(app: &AppHandle) -> tauri::Result<std::path::PathBuf> {
    Ok(app.path().app_local_data_dir()?.join("language"))
}

#[tauri::command]
pub fn get_language(app: AppHandle) -> Language {
    if app.state::<Controls>().ru.load(Ordering::Acquire) {
        Language::Ru
    } else {
        Language::En
    }
}

#[tauri::command]
pub fn set_language(app: AppHandle, language: Language) -> Result<(), &'static str> {
    let path = preference(&app).map_err(|_| "storage")?;
    std::fs::write(path, language.text("en", "ru")).map_err(|_| "storage")?;
    let c = app.state::<Controls>();
    c.ru.store(language == Language::Ru, Ordering::Release);
    let l = language;
    c.open
        .set_text(l.text("Open", "Открыть"))
        .map_err(|_| "tray")?;
    c.login
        .set_text(l.text("Start with Windows", "Запускать вместе с Windows"))
        .map_err(|_| "tray")?;
    c.quit
        .set_text(l.text("Quit", "Выйти"))
        .map_err(|_| "tray")?;
    let current = app.state::<Arc<Recorder>>().status.lock().unwrap().clone();
    status(&app, current.state == "paused", current.storage_error);
    Ok(())
}

struct Controls {
    open: MenuItem<tauri::Wry>,
    quit: MenuItem<tauri::Wry>,
    ru: AtomicBool,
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
            let _ = controls.message.set_text(get_language(app.clone()).text(
                "Could not open history. Choose Open to retry.",
                "Не удалось открыть журнал. Нажмите «Открыть» ещё раз.",
            ));
        }
    });
}

pub fn install(app: &AppHandle) -> tauri::Result<()> {
    let path = preference(app)?;
    let l = match std::fs::read_to_string(&path).as_deref() {
        Ok("ru") => Language::Ru,
        Ok("en") => Language::En,
        _ => {
            // SAFETY: no pointers or arguments. The low 10 bits are the primary LANGID.
            let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
            let detected = if id & 0x3ff == 0x19 {
                Language::Ru
            } else {
                Language::En
            };
            let _ = std::fs::write(path, detected.text("en", "ru"));
            detected
        }
    };
    let open = MenuItem::with_id(app, "open", l.text("Open", "Открыть"), true, None::<&str>)?;
    let capture = MenuItem::with_id(
        app,
        "capture",
        l.text("Pause recording", "Приостановить запись"),
        true,
        None::<&str>,
    )?;
    let enabled = app.autolaunch().is_enabled();
    let login = CheckMenuItem::with_id(
        app,
        "login",
        l.text("Start with Windows", "Запускать вместе с Windows"),
        enabled.is_ok(),
        matches!(enabled, Ok(true)),
        None::<&str>,
    )?;
    let message = MenuItem::with_id(
        app,
        "status",
        if enabled.is_ok() {
            l.text("Starting", "Запуск")
        } else {
            l.text(
                "Autostart status unavailable",
                "Статус автозапуска недоступен",
            )
        },
        false,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", l.text("Quit", "Выйти"), true, None::<&str>)?;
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
        open,
        quit,
        ru: AtomicBool::new(l == Language::Ru),
        capture,
        login,
        message,
        opening: AtomicBool::new(false),
    });
    Ok(())
}

fn toggle_login(app: &AppHandle) {
    let l = get_language(app.clone());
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
        let _ = controls.message.set_text(l.text(
            "Could not change Windows autostart",
            "Не удалось изменить автозапуск",
        ));
    }
}

pub fn status(app: &AppHandle, paused: bool, storage_error: bool) {
    if let Some(controls) = app.try_state::<Controls>() {
        let l = get_language(app.clone());
        let _ = controls.capture.set_text(if paused {
            l.text("Resume recording", "Продолжить запись")
        } else {
            l.text("Pause recording", "Приостановить запись")
        });
        let state = app.state::<Arc<Recorder>>();
        let current = state.status.lock().unwrap().state;
        let _ = controls.message.set_text(if storage_error {
            l.text("Storage unavailable", "Хранилище недоступно")
        } else {
            match current {
                "paused" => l.text("Recording paused", "Запись приостановлена"),
                "starting" => l.text("Starting", "Запуск"),
                "recording" => l.text("Recording", "Идёт запись"),
                "degraded" => l.text("Partial coverage", "Не все источники доступны"),
                _ => l.text("Recorder unavailable", "Запись недоступна"),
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
