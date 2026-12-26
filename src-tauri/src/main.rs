#![cfg_attr(all(not(test), not(debug_assertions)), windows_subsystem = "windows")]
pub mod db;
#[cfg(windows)]
mod desktop;
pub mod domain;
#[cfg(windows)]
mod event_log;
#[cfg(windows)]
mod native;
pub mod normalize;
#[cfg(test)]
mod performance;
#[cfg(test)]
mod tests;
#[cfg(windows)]
mod wait;
#[cfg(windows)]
fn main() {
    desktop::run()
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Windows required. Use npm run fixture for synthetic preview.");
}
