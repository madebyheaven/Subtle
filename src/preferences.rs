use crate::{protocol::*, style::Style};
use std::{
    env, fs,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    process::Command,
    ptr::{null, null_mut},
    sync::OnceLock,
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::{Registry::*, Threading::*},
        UI::WindowsAndMessaging::*,
    },
};
#[path = "desktop/removal.rs"]
mod removal;
#[path = "desktop/scheduler.rs"]
mod scheduler;
#[path = "desktop/settings.rs"]
mod settings;

// Startup and removal always refer to the running tray executable.
// Obtain its path from the process behind the controller window.
static APP: OnceLock<PathBuf> = OnceLock::new();
fn app_exe() -> &'static Path {
    APP.get().unwrap()
}
unsafe fn owner_path(window: Win) -> Option<PathBuf> {
    let mut pid = 0;
    if window.is_null() || GetWindowThreadProcessId(window, &mut pid) == 0 {
        return None;
    }
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if handle.is_null() {
        return None;
    }
    let mut buffer = vec![0u16; 32768];
    let mut len = buffer.len() as u32;
    let ok = QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut len);
    CloseHandle(handle);
    if ok == 0 {
        return None;
    }
    let path = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..len as usize]));
    let expected = path.parent()?.join(SETTINGS);
    if expected.canonicalize().ok()? != env::current_exe().ok()?.canonicalize().ok()? {
        return None;
    }
    Some(path)
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn warn(s: &str) {
    MessageBoxW(NIL, wide(s).as_ptr(), w!("Subtle"), MB_ICONWARNING);
}
const RUN: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
fn startup_value() -> Vec<u16> {
    let mut v = vec![34];
    v.extend(app_exe().as_os_str().encode_wide());
    v.extend(wide("\" --tray"));
    v
}
unsafe fn legacy_startup() -> bool {
    let expected = startup_value();
    let mut actual = vec![0u16; expected.len()];
    let mut size = (actual.len() * 2) as u32;
    RegGetValueW(
        HKEY_CURRENT_USER,
        RUN,
        w!("Subtle"),
        RRF_RT_REG_SZ,
        null_mut(),
        actual.as_mut_ptr().cast(),
        &mut size,
    ) == 0
        && actual == expected
}

use scheduler::{set_startup, startup};

pub unsafe fn run() {
    let prev = FindWindowW(CLASS, null());
    let Some(path) = owner_path(prev) else {
        warn("Open Subtle.exe from this installation to access settings.");
        return;
    };
    if env::set_current_dir(path.parent().unwrap()).is_err() {
        warn("Cannot access Subtle's folder.");
        return;
    }
    APP.set(path).unwrap();
    let s = fs::read_to_string("Subtle.ini")
        .ok()
        .and_then(|t| Style::parse(&t))
        .unwrap_or_default();
    let mut enabled = scheduler::scheduled();
    if legacy_startup() && !enabled && MessageBoxW(NIL, w!("Switch your previous Run on startup entry to Windows Task Scheduler? Choose No to keep the old entry unchanged."), w!("Subtle startup"), MB_YESNO | MB_ICONQUESTION) == IDYES {
            set_startup(true);
            enabled = startup();
        }
    if let Err(e) = settings::show(prev, s, enabled || legacy_startup()) {
        warn(&format!("CPUI could not open settings. {e}"))
    }
}
