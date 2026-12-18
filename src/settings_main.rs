#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(non_snake_case)]
#[cfg(windows)]
#[allow(dead_code)]
mod cache;
#[cfg(windows)]
mod cleanup;
#[cfg(windows)]
mod height;
#[cfg(windows)]
mod logon;
#[cfg(windows)]
#[allow(dead_code)]
mod protocol;
#[cfg(windows)]
#[allow(dead_code)]
mod style;
#[cfg(windows)]
use height::settings_height;
#[cfg(windows)]
mod preferences;
#[cfg(windows)]
fn main() {
    unsafe { preferences::run() }
}
#[cfg(not(windows))]
fn main() {}
