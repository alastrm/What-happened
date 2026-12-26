fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        tauri_build::build();
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") && cfg!(windows) {
            single_manifest();
        }
    }
}

// Some native MinGW GCC drivers inject a second PE manifest at the end of a link.
// Keep Tauri's Common Controls v6 manifest. Preserve every other driver endfile.
fn single_manifest() {
    let driver = std::env::var_os("RUSTC_LINKER").unwrap_or_else(|| "gcc".into());
    let Ok(output) = std::process::Command::new(driver)
        .arg("-dumpspecs")
        .output()
    else {
        return;
    };
    let specs = String::from_utf8_lossy(&output.stdout);
    let mut lines = specs.lines();
    if !lines.any(|l| l == "*endfile:") {
        return;
    }
    let Some(end) = lines.next() else {
        return;
    };
    let extra = "%{!shared:%:if-exists(default-manifest.o%s)}";
    if !end.contains(extra) {
        return;
    }
    let path = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("tauri.specs");
    std::fs::write(&path, format!("*endfile:\n{}\n\n", end.replace(extra, ""))).unwrap();
    println!("cargo:rustc-link-arg=-specs={}", path.display());
}
