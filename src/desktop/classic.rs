// Windows 10's Explorer uses the Win32 taskbar. The portable XAML helper
// cannot run here. Keep the accent local to taskbar windows in this session.
use super::*;
use windows_sys::{
    Wdk::System::SystemServices::RtlGetVersion,
    Win32::System::{LibraryLoader::GetProcAddress, SystemInformation::OSVERSIONINFOW},
};

#[repr(C)]
struct Accent {
    state: u32,
    flags: u32,
    abgr: u32,
    animation: u32,
}
#[repr(C)]
struct Attribute {
    id: u32,
    data: *mut Accent,
    length: usize,
}
type SetAttribute = unsafe extern "system" fn(Win, *mut Attribute) -> BOOL;
thread_local! {
 static SET: Cell<Option<SetAttribute>>=const{Cell::new(None)};
}
pub(super) unsafe fn init() -> Result<(), &'static str> {
    let mut version: OSVERSIONINFOW = zeroed();
    version.dwOSVersionInfoSize = size_of::<OSVERSIONINFOW>() as u32;
    if RtlGetVersion(&mut version) != 0
        || version.dwMajorVersion < 10
        || version.dwBuildNumber < 18362
    {
        return Err("Subtle requires Windows 10 version 1903 or newer, or Windows 11 (x64).");
    }
    if version.dwBuildNumber < 22000 {
        let proc = GetProcAddress(
            GetModuleHandleW(w!("user32.dll")),
            windows_sys::core::s!("SetWindowCompositionAttribute"),
        )
        .ok_or("Windows taskbar composition is unavailable.")?;
        SET.set(Some(std::mem::transmute::<
            unsafe extern "system" fn() -> isize,
            SetAttribute,
        >(proc)));
    }
    Ok(())
}
pub(super) fn active() -> bool {
    SET.get().is_some()
}
pub(super) unsafe fn refresh(style: Option<Style>) -> bool {
    let Some(set) = SET.get() else { return true };
    let mut success = true;
    for class in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
        let mut win = NIL;
        loop {
            win = FindWindowExW(NIL, win, class, null());
            if win.is_null() {
                break;
            }
            if let Some(s) = style {
                // WCA_ACCENT_POLICY, ACCENT_ENABLE_TRANSPARENTGRADIENT.
                let mut accent = Accent {
                    state: 2,
                    flags: 0,
                    abgr: s.classic_color(),
                    animation: 0,
                };
                let mut attr = Attribute {
                    id: 19,
                    data: &mut accent,
                    length: size_of::<Accent>(),
                };
                success &= set(win, &mut attr) != 0;
            } else {
                // Let Explorer reconstruct its own theme, including user transparency settings.
                PostMessageW(win, WM_DWMCOMPOSITIONCHANGED, 0, 0);
            }
        }
    }
    success
}
