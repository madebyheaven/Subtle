use windows_sys::{
    core::w,
    Win32::{Foundation::HWND, UI::WindowsAndMessaging::WM_APP},
};
pub const SETTINGS: &str = "engine/SubtleSettings.exe";
pub type Win = HWND;
pub const NIL: Win = std::ptr::null_mut();
pub const CLASS: *const u16 = w!("Subtle.Control.1");
pub const OPEN: u32 = WM_APP + 1;
pub const ICON: u32 = WM_APP + 2;
pub use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
pub const STYLE_DATA: usize = 0x53554235;
pub const QUIT: u32 = WM_APP + 3;
pub mod engine {
    use super::WM_APP;
    pub const STATUS: u32 = WM_APP + 5;
    pub const RETRY: u32 = WM_APP + 6;
    pub const TIMER: usize = 7;
    pub const WAITING: isize = 1;
    pub const OFFLINE: isize = 2;
    pub const BUSY: isize = 3;
    pub const MISSING: isize = 4;
    pub const TIMEOUT: isize = 5;
}
