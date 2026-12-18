use super::*;
use crate::readiness::Gate;
use std::time::Instant;

pub(super) const STATUS: u32 = WM_APP + 5;
pub(super) const RETRY: u32 = WM_APP + 6;
pub(super) const TIMER: usize = 7;
pub(super) const WAITING: isize = 1;
pub(super) const OFFLINE: isize = 2;
pub(super) const BUSY: isize = 3;
pub(super) const MISSING: isize = 4;
pub(super) const TIMEOUT: isize = 5;
thread_local! {
    static STATE:Cell<isize>=const{Cell::new(OFFLINE)};
    static PROCESS:RefCell<Option<std::process::Child>>=const{RefCell::new(None)};
    static PENDING:RefCell<Option<(Instant,Gate,bool)>>=const{RefCell::new(None)};
}
pub(super) fn status() -> isize {
    STATE.get()
}
pub(super) unsafe fn start(logon: bool) {
    if matches!(status(), 0 | WAITING) {
        return;
    }
    PENDING.replace(Some((Instant::now(), Gate::default(), logon)));
    STATE.set(WAITING);
    SetTimer(MAIN.get(), TIMER, 250, None);
}
unsafe fn responsive_host() -> Option<(usize, u32)> {
    let bar = FindWindowW(w!("Shell_TrayWnd"), null());
    let mut pid = 0;
    let mut rect = zeroed();
    if bar.is_null()
        || GetWindowThreadProcessId(bar, &mut pid) == 0
        || GetWindowRect(bar, &mut rect) == 0
        || rect.right <= rect.left
        || rect.bottom <= rect.top
        || SendMessageTimeoutW(
            bar,
            WM_NULL,
            0,
            0,
            SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT,
            100,
            null_mut(),
        ) == 0
    {
        return None;
    }
    Some((bar as usize, pid))
}
pub(super) unsafe fn poll() {
    let Some((start, mut gate, logon)) = PENDING.take() else {
        return;
    };
    let ms = start.elapsed().as_millis() as u64;
    if ms < 60000 && !gate.ready(responsive_host(), ms, logon) {
        PENDING.replace(Some((start, gate, logon)));
        return;
    }
    KillTimer(MAIN.get(), TIMER);
    if ms >= 60000 {
        STATE.set(TIMEOUT);
        return;
    }
    if !helper_window().is_null() {
        STATE.set(BUSY);
        return;
    }
    STATE.set(MISSING);
    let Ok(exe) = env::current_exe() else { return };
    let root = exe.parent().unwrap();
    let Ok(temp) = crate::cleanup::prepare_cache(root) else {
        return;
    };
    if let Ok(child) = Command::new(root.join("engine/TranslucentTB.exe"))
        .current_dir(root.join("engine"))
        .env("TMP", &temp)
        .env("TEMP", &temp)
        .spawn()
    {
        PROCESS.replace(Some(child));
        STATE.set(0);
        SetTimer(MAIN.get(), 4, 1800, None);
    }
}
pub(super) fn monitor() {
    PROCESS.with_borrow_mut(|slot| {
        if slot
            .as_mut()
            .is_some_and(|child| matches!(child.try_wait(), Ok(Some(_))))
        {
            // A failure may be persistent. Never relaunch in a crash loop.
            *slot = None;
            STATE.set(OFFLINE);
        }
    });
}
pub(super) unsafe fn stop() {
    KillTimer(MAIN.get(), TIMER);
    let Some(mut child) = PROCESS.take() else {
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
