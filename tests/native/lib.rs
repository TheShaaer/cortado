// Test the production modules without requiring Tauri, GTK, or WebView2.
#![allow(dead_code)]

#[path = "../../src-tauri/src/config.rs"]
mod config;
#[cfg(windows)]
#[path = "../../src-tauri/src/platform/mod.rs"]
mod platform;

#[cfg(test)]
mod schedule;

#[cfg(all(test, windows))]
mod windows_checks;

#[path = "../../src-tauri/src/state.rs"]
mod state;
#[path = "../../src-tauri/src/stats.rs"]
mod stats;

#[cfg(test)]
mod snapshots;
