//! Diagnostic control for tools/measure_idle.py. No application IPC or recorder.
#[cfg(windows)]
fn main() {
    use tauri::{WebviewUrl, WebviewWindowBuilder, webview::NewWindowResponse};
    tauri::Builder::default()
        .setup(|app| {
            let mut config = app.config().app.windows[0].clone();
            config.title = "M1 WebView2 control (blank)".into();
            config.url = WebviewUrl::External("about:blank".parse()?);
            let view = WebviewWindowBuilder::from_config(app, &config)?
                .on_navigation(|url| url.as_str() == "about:blank")
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .on_download(|_, _| false)
                .build()?;
            assert_eq!(view.url()?.as_str(), "about:blank");
            println!("Blank control ready, PID {}", std::process::id());
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(75));
                handle.exit(0);
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("blank control failed");
}

#[cfg(not(windows))]
fn main() {
    eprintln!("The WebView2 control requires Windows");
}
