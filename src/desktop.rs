use super::Style;
use std::{
    cell::{Cell, RefCell},
    env, fs,
    mem::{size_of, zeroed},
    os::windows::ffi::OsStrExt,
    process::Command,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Registry::*},
        UI::{HiDpi::GetDpiForWindow, Shell::*, WindowsAndMessaging::*},
    },
};

type Win = HWND;
const NIL: Win = null_mut();
const CLASS: *const u16 = w!("Subtle.Control.1");
const OPEN: u32 = WM_APP + 1;
const ICON: u32 = WM_APP + 2;
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
const STYLE_DATA: usize = 0x53554235;
const QUIT: u32 = WM_APP + 3;
thread_local! {
 static STYLE:Cell<Style>=Cell::new(Style::default());
 static MAIN:Cell<Win>=const{Cell::new(NIL)};
 static UI:RefCell<Option<std::process::Child>>=const{RefCell::new(None)};
 static RESTART:Cell<u32>=const{Cell::new(0)};

}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn warn(s: &str) {
    MessageBoxW(NIL, wide(s).as_ptr(), w!("Subtle"), MB_ICONWARNING);
}
unsafe fn instance() -> HINSTANCE {
    GetModuleHandleW(null())
}
unsafe fn icon() -> HICON {
    LoadIconW(instance(), 1 as _)
}
unsafe fn notify(action: u32) -> bool {
    let mut n: NOTIFYICONDATAW = zeroed();
    n.cbSize = size_of::<NOTIFYICONDATAW>() as _;
    n.hWnd = MAIN.get();
    n.uID = 1;
    n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    n.hIcon = icon();
    n.uCallbackMessage = ICON;
    for (p, c) in n
        .szTip
        .iter_mut()
        .zip("Subtle • Taskbar settings".encode_utf16())
    {
        *p = c
    }
    Shell_NotifyIconW(action, &n) != 0
}
const RUN: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
fn startup_value() -> Vec<u16> {
    let mut v = vec![34];
    v.extend(env::current_exe().unwrap().as_os_str().encode_wide());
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
mod scheduler;
use scheduler::{set_startup, startup};

mod classic;
mod hover;
mod popup;
use popup::{layer_proc, layout};

// Ask Explorer to refresh its own text and status glyphs after the shell
// background changes. Never apply a color or alpha to Explorer's windows.
unsafe fn refresh_status() {
    let bar = FindWindowW(w!("Shell_TrayWnd"), null());
    if !bar.is_null() {
        RedrawWindow(bar, null(), NIL, RDW_INVALIDATE | RDW_ALLCHILDREN);
    }
}
const CONFIG: &str = "engine/settings.json";
unsafe fn apply(s: Style) {
    let prev = STYLE.get();
    if prev == s {
        return;
    }
    if prev.config() != s.config() {
        let ok = if classic::active() {
            classic::refresh(Some(s))
        } else {
            fs::write(CONFIG, s.config()).is_ok()
        };
        if !ok {
            classic::refresh(Some(prev));
            warn("Windows could not apply the taskbar style.");
            return;
        }
        SetTimer(MAIN.get(), 4, 650, None);
    }
    STYLE.set(s);
    hover::reset();
    popup::sync_watchdog();
    if fs::write("Subtle.ini", s.encode()).is_err() {
        warn("Could not save Subtle.ini. Extract the folder to a writable location.")
    }
    layout();
}
mod settings;
// Drop the entire CPUI event loop and all font/render caches when settings close.
unsafe fn settings_window() -> Win {
    let pid = UI.with_borrow_mut(|slot| {
        slot.as_mut().and_then(|c| {
            if matches!(c.try_wait(), Ok(None)) {
                Some(c.id())
            } else {
                None
            }
        })
    });
    let Some(pid) = pid else { return NIL };
    let mut win = NIL;
    loop {
        win = FindWindowExW(NIL, win, null(), w!("Subtle settings"));
        if win.is_null() {
            return NIL;
        }
        let mut owner = 0;
        GetWindowThreadProcessId(win, &mut owner);
        if owner == pid {
            return win;
        }
    }
}
unsafe fn open() {
    let win = settings_window();
    if !win.is_null() {
        if IsIconic(win) != 0 {
            ShowWindow(win, SW_RESTORE);
        }
        SetForegroundWindow(win);
        return;
    }
    if UI.with_borrow_mut(|slot| {
        slot.as_mut()
            .is_some_and(|c| matches!(c.try_wait(), Ok(None)))
    }) {
        return;
    }
    match Command::new(env::current_exe().unwrap())
        .arg("--settings")
        .spawn()
    {
        Ok(child) => UI.with(|slot| {
            slot.replace(Some(child));
        }),
        Err(_) => warn("Could not open Subtle settings."),
    }
}
unsafe extern "system" fn controller(h: Win, m: u32, a: usize, b: isize) -> isize {
    match m {
        OPEN => open(),
        WM_COPYDATA if b != 0 => {
            // Windows marshals both buffers for the duration of SendMessage.
            let data = &*(b as *const COPYDATASTRUCT);
            if data.dwData != STYLE_DATA
                || data.lpData.is_null()
                || !(1..=256).contains(&data.cbData)
            {
                return 0;
            }
            let bytes = std::slice::from_raw_parts(data.lpData.cast::<u8>(), data.cbData as usize);
            let Some(next) = std::str::from_utf8(bytes).ok().and_then(Style::parse) else {
                return 0;
            };
            apply(next);
            return (next == STYLE.get()) as isize;
        }
        ICON => match b as u32 {
            WM_LBUTTONUP => open(),
            WM_RBUTTONUP => {
                let mut p = zeroed();
                GetCursorPos(&mut p);
                let menu = CreatePopupMenu();
                AppendMenuW(menu, MF_STRING, 1, w!("Subtle settings"));
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                AppendMenuW(menu, MF_STRING, 2, w!("Exit Subtle"));
                SetForegroundWindow(h);
                let id = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_RIGHTBUTTON,
                    p.x,
                    p.y,
                    0,
                    h,
                    null(),
                );
                DestroyMenu(menu);
                PostMessageW(h, WM_NULL, 0, 0);
                if id == 1 {
                    open()
                } else if id == 2 {
                    PostMessageW(h, QUIT, 0, 0);
                }
            }
            _ => {}
        },
        WM_TIMER if a == 6 => popup::verify(),
        WM_TIMER if a == 5 => {
            if STYLE.get().has_tray() {
                popup::check_visibility();
            }
            hover::tick();
        }
        WM_TIMER if a == 4 => {
            KillTimer(h, 4);
            classic::refresh(Some(STYLE.get()));
            refresh_status();
        }
        WM_TIMER if a == 3 => {
            KillTimer(h, 3);
            popup::opening();
        }
        WM_TIMER if a == 2 => {
            if notify(NIM_ADD) || notify(NIM_MODIFY) {
                KillTimer(h, 2);
            }
        }
        WM_THEMECHANGED | WM_DISPLAYCHANGE | WM_DWMCOMPOSITIONCHANGED => {
            popup::invalidate();
            SetTimer(h, 4, 650, None);
            return DefWindowProcW(h, m, a, b);
        }
        WM_SETTINGCHANGE => {
            // Let Explorer finish applying its foreground before repainting.
            SetTimer(h, 4, 650, None);
            if STYLE.get().has_tray() {
                layout();
            }
            return DefWindowProcW(h, m, a, b);
        }
        WM_TIMER if a == 1 => {
            classic::refresh(Some(STYLE.get()));
            if STYLE.get().has_tray() {
                layout()
            }
        }
        WM_QUERYENDSESSION => return 1,
        WM_ENDSESSION if a != 0 => PostQuitMessage(0),
        QUIT | WM_CLOSE => PostQuitMessage(0),
        _ if m != 0 && m == RESTART.get() => {
            popup::watch();
            SetTimer(h, 2, 500, None);
            SetTimer(h, 4, 1800, None);
            layout();
        }
        _ => return DefWindowProcW(h, m, a, b),
    }
    0
}
unsafe fn helper_window() -> Win {
    FindWindowW(w!("TrayWindow"), w!("TranslucentTB"))
}
pub unsafe fn run() {
    let silent = env::args_os().any(|s| s == "--tray");
    let prev = FindWindowW(CLASS, null());
    if env::args_os().any(|v| v == "--settings") && !prev.is_null() {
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
        return;
    }
    if !prev.is_null() {
        if !silent {
            PostMessageW(prev, OPEN, 0, 0);
        }
        return;
    }
    // A logon trigger can fire before Explorer creates the taskbar.
    if silent {
        for _ in 0..120 {
            if !FindWindowW(w!("Shell_TrayWnd"), null()).is_null() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        if !FindWindowW(CLASS, null()).is_null() {
            return;
        }
    }
    if let Err(reason) = classic::init() {
        warn(reason);
        return;
    }
    if !helper_window().is_null() {
        warn("Exit the running copy of TranslucentTB before opening Subtle.");
        return;
    }
    let Ok(exe) = env::current_exe() else { return };
    if env::set_current_dir(exe.parent().unwrap()).is_err() {
        warn("Cannot access the Subtle folder.");
        return;
    }
    let s = fs::read_to_string("Subtle.ini")
        .ok()
        .and_then(|t| Style::parse(&t))
        .unwrap_or_default();
    STYLE.set(s);
    if !classic::active() && fs::write(CONFIG, s.config()).is_err() {
        warn("Extract the entire ZIP to a writable folder. Keep engine next to Subtle.exe.");
        return;
    }
    let mut wc: WNDCLASSW = zeroed();
    wc.hInstance = instance();
    wc.lpszClassName = CLASS;
    wc.lpfnWndProc = Some(controller);
    RegisterClassW(&wc);
    wc.lpszClassName = w!("Subtle.Surface");
    wc.lpfnWndProc = Some(layer_proc);
    RegisterClassW(&wc);
    RESTART.set(RegisterWindowMessageW(w!("TaskbarCreated")));
    let h = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        CLASS,
        w!("Subtle"),
        WS_POPUP,
        0,
        0,
        0,
        0,
        NIL,
        NIL,
        instance(),
        null(),
    );
    if h.is_null() {
        warn("Could not start Subtle.");
        return;
    }
    MAIN.set(h);
    let mut child = if classic::active() {
        if !classic::refresh(Some(s)) && !silent {
            warn("Windows could not apply the taskbar accent. Subtle will retry automatically. Hidden icon styling is still available.");
        }
        None
    } else {
        let Ok(child) = Command::new(exe.parent().unwrap().join("engine/TranslucentTB.exe"))
            .current_dir("engine")
            .spawn()
        else {
            warn("Could not launch engine/TranslucentTB.exe. Extract the complete ZIP.");
            return;
        };
        Some(child)
    };
    if !notify(NIM_ADD) {
        SetTimer(h, 2, 1000, None);
    }
    popup::watch();
    popup::sync_watchdog();
    SetTimer(h, 4, 1800, None);
    SetTimer(h, 1, 1000, None);
    if !silent {
        open()
    }
    layout();
    let mut msg: MSG = zeroed();
    while GetMessageW(&mut msg, NIL, 0, 0) > 0 {
        if msg.message == WM_TIMER
            && msg.hwnd == h
            && msg.wParam == 1
            && child
                .as_mut()
                .is_some_and(|c| matches!(c.try_wait(), Ok(Some(_))))
        {
            warn("The TranslucentTB helper closed. Check its Windows dependencies and close any other copy before starting Subtle again.");
            break;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    let win = settings_window();
    if !win.is_null() {
        PostMessageW(win, WM_CLOSE, 0, 0);
    }
    hover::stop();
    popup::stop();
    notify(NIM_DELETE);
    STYLE.set(Style::default());
    layout();
    let Some(mut child) = child else {
        classic::refresh(None);
        return;
    };
    for _ in 0..200 {
        if matches!(child.try_wait(), Ok(Some(_))) {
            break;
        }
        let window = helper_window();
        let mut pid = 0;
        if !window.is_null() {
            GetWindowThreadProcessId(window, &mut pid);
            if pid == child.id() {
                PostMessageW(window, WM_CLOSE, 0, 0);
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}
