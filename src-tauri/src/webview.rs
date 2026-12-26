use tauri::{Url, WebviewWindow, WebviewWindowBuilder, webview::NewWindowResponse};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    ICoreWebView2_19,
};
use windows::core::Interface;

fn local_document(url: &Url, dev: bool) -> bool {
    let origin = if dev {
        ("localhost", 1420)
    } else {
        ("tauri.localhost", 80)
    };
    url.scheme() == "http"
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str() == Some(origin.0)
        && url.port_or_known_default() == Some(origin.1)
        && matches!(url.path(), "/" | "/index.html")
}

pub fn open(app: &tauri::AppHandle) -> tauri::Result<()> {
    let view = WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?
        .on_navigation(|url| local_document(url, tauri::is_dev()))
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_download(|_, _| false)
        .build()?;
    if let Ok(focused) = view.is_focused() {
        memory_target(&view, focused);
    }
    Ok(())
}

// A best-effort hint. Keep the recorder and UI subscriptions running on blur.
pub fn memory_target(view: &WebviewWindow, focused: bool) {
    let _ = view.with_webview(move |platform| {
        // SAFETY: Tauri runs this closure on the UI thread. COM objects stay in
        // this scope. Older runtimes without interface 19 keep their defaults.
        unsafe {
            if let Ok(core) = platform.controller().CoreWebView2()
                && let Ok(web) = core.cast::<ICoreWebView2_19>()
            {
                let _ = web.SetMemoryUsageTargetLevel(if focused {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                } else {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                });
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_is_scoped_to_the_current_build() {
        let allowed = |s: &str, dev| local_document(&Url::parse(s).unwrap(), dev);
        assert!(allowed("http://tauri.localhost/", false));
        assert!(allowed("http://tauri.localhost/index.html", false));
        assert!(allowed("http://localhost:1420/", true));
        assert!(!allowed("http://localhost:1420/", false));
        for url in [
            "https://example.org/",
            "http://tauri.localhost.example.org/",
            "http://tauri.localhost:1420/",
            "http://user@tauri.localhost/",
            "http://ipc.localhost/",
            "file:///C:/",
            "data:text/plain,test",
            "http://tauri.localhost/unexpected",
            "http://localhost:1421/",
        ] {
            assert!(!allowed(url, false) && !allowed(url, true));
        }
    }

    #[test]
    fn packaged_window_remains_local_and_keeps_runtime_protection() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let windows = config["app"]["windows"].as_array().unwrap();
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0]["create"], false);
        assert_eq!(windows[0]["incognito"], true);
        // None would select Wry's default flags, which disable SmartScreen.
        assert_eq!(windows[0]["additionalBrowserArgs"], "");
        let csp = config["app"]["security"]["csp"].as_str().unwrap();
        assert!(
            csp.split(';')
                .any(|d| d.trim() == "connect-src ipc: http://ipc.localhost")
        );
        assert!(!csp.contains("https:") && !csp.contains('*'));
    }
}
