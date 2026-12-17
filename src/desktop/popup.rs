//! Decorations for Explorer's hidden-icons flyout only.
use super::*;
use windows::Win32::{
    Foundation::HWND as AutomationWindow,
    System::Com::*,
    UI::Accessibility::{
        CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_ButtonControlTypeId,
        UIA_ImageControlTypeId, UIA_ListItemControlTypeId, UIA_MenuItemControlTypeId,
    },
};
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};

const CLASSES: [*const u16; 2] = [
    w!("TopLevelWindowForOverflowXamlIsland"),
    w!("NotifyIconOverflowWindow"),
];
#[derive(Copy, Clone, PartialEq)]
struct Flyout {
    window: Win,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    dpi: i32,
    style: Style,
}
thread_local! {
 static ACTIVE:Cell<Option<(Win,Flyout)>>=const{Cell::new(None)};
 static HOOK:Cell<HWINEVENTHOOK>=const{Cell::new(NIL)};
 static PID:Cell<u32>=const{Cell::new(0)};
}

unsafe fn pid(h: Win) -> u32 {
    let mut id = 0;
    if !h.is_null() {
        GetWindowThreadProcessId(h, &mut id);
    }
    id
}
pub(super) unsafe fn stop() {
    let hook = HOOK.replace(NIL);
    if !hook.is_null() {
        UnhookWinEvent(hook);
    }
    PID.set(0);
}
pub(super) unsafe fn watch() {
    stop();
    let id = pid(FindWindowW(w!("Shell_TrayWnd"), null()));
    if id == 0 {
        return;
    }
    PID.set(id);
    HOOK.set(SetWinEventHook(
        EVENT_OBJECT_DESTROY,
        EVENT_OBJECT_HIDE,
        NIL,
        Some(event),
        id,
        0,
        WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
    ));
}
unsafe extern "system" fn event(
    _: HWINEVENTHOOK,
    kind: u32,
    h: Win,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if object != 0 || child != 0 || !STYLE.get().has_tray() {
        return;
    }
    if kind == EVENT_OBJECT_SHOW {
        if CLASSES.iter().any(|&class| FindWindowW(class, null()) == h) {
            // Allow the flyout to finish animating before locating its icons.
            SetTimer(MAIN.get(), 3, 155, None);
        }
    } else if ACTIVE.get().is_some_and(|(_, g)| g.window == h) {
        dismiss();
    }
}
unsafe fn dismiss() {
    if let Some((layer, _)) = ACTIVE.take() {
        DestroyWindow(layer);
    }
}
unsafe fn visible_popup() -> Option<Flyout> {
    let style = STYLE.get();
    if !style.has_tray() {
        return None;
    }
    let bar = FindWindowW(w!("Shell_TrayWnd"), null());
    let shell = pid(bar);
    if shell == 0 {
        return None;
    }
    if shell != PID.get() {
        watch();
    }
    for class in CLASSES {
        let mut h = NIL;
        loop {
            h = FindWindowExW(NIL, h, class, null());
            if h.is_null() {
                break;
            }
            if pid(h) != shell || IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
                continue;
            }
            let mut r: RECT = zeroed();
            let mut b: RECT = zeroed();
            if GetWindowRect(h, &mut r) == 0 || GetWindowRect(bar, &mut b) == 0 {
                continue;
            }
            // Never let a transitioning shell popup cover the clock or status strip.
            let mut overlap: RECT = zeroed();
            if IntersectRect(&mut overlap, &r, &b) != 0 {
                continue;
            }
            let w = r.right - r.left;
            let height = r.bottom - r.top;
            if w < 24 || height < 24 {
                continue;
            }
            return Some(Flyout {
                window: h,
                x: r.left,
                y: r.top,
                w,
                h: height,
                dpi: GetDpiForWindow(h).max(96) as i32,
                style,
            });
        }
    }
    None
}
impl Flyout {
    fn px(self, n: i32) -> i32 {
        (n * self.dpi + 48) / 96
    }
    unsafe fn rounded(self, inset: i32) -> HRGN {
        let d = (self.px(16) - 2 * inset).max(2);
        CreateRoundRectRgn(inset, inset, self.w - inset + 1, self.h - inset + 1, d, d)
    }
    // UI Automation supplies the centers, including for nonstandard spacing and RTL layouts.
    unsafe fn icons(self) -> windows::core::Result<Vec<(i32, i32)>> {
        let api: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let popup = api.ElementFromHandle(AutomationWindow(self.window))?;
        let items = popup.FindAll(TreeScope_Descendants, &api.CreateTrueCondition()?)?;
        let mut centers = Vec::new();
        for i in 0..items.Length()?.min(256) {
            let element = items.GetElement(i)?;
            let ty = element.CurrentControlType()?;
            if ![
                UIA_ButtonControlTypeId,
                UIA_ListItemControlTypeId,
                UIA_ImageControlTypeId,
                UIA_MenuItemControlTypeId,
            ]
            .contains(&ty)
            {
                continue;
            }
            let r = element.CurrentBoundingRectangle()?;
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            if w < self.px(12) || h < self.px(12) || w > self.px(64) || h > self.px(64) {
                continue;
            }
            let x = r.left - self.x + w / 2;
            let y = r.top - self.y + h / 2;
            if (0..self.w).contains(&x) && (0..self.h).contains(&y) {
                centers.push((x, y));
            }
        }
        Ok(centers)
    }
    unsafe fn shape(self, layer: Win) -> bool {
        let outer = self.rounded(0);
        if outer.is_null() {
            return false;
        }
        if self.style.on[2] {
            let mut centers = Vec::new();
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() {
                centers = self.icons().unwrap_or_default();
                CoUninitialize();
            }
            if centers.is_empty() {
                // Standard Windows 11 flyouts use 40 DIP tiles with padded edges.
                // Decline to paint a fill if the shell exposes neither bounds nor a known grid.
                let cell = self.px(40);
                let cols = self.w / cell;
                let rows = self.h / cell;
                if cols > 0
                    && rows > 0
                    && self.w % cell <= self.px(18)
                    && self.h % cell <= self.px(18)
                {
                    for row in 0..rows {
                        for col in 0..cols {
                            centers.push((
                                (self.w - cols * cell + cell) / 2 + col * cell,
                                (self.h - rows * cell + cell) / 2 + row * cell,
                            ));
                        }
                    }
                }
            }
            if !centers.is_empty() {
                let radius = self.px(13);
                for (x, y) in centers {
                    let cut = CreateRoundRectRgn(
                        x - radius,
                        y - radius,
                        x + radius + 1,
                        y + radius + 1,
                        radius,
                        radius,
                    );
                    CombineRgn(outer, outer, cut, RGN_DIFF);
                    DeleteObject(cut);
                }
                return install(layer, outer);
            }
        }
        if !self.style.on[1] {
            DeleteObject(outer);
            return false;
        }
        let inner = self.rounded(self.px(2));
        CombineRgn(outer, outer, inner, RGN_DIFF);
        DeleteObject(inner);
        install(layer, outer)
    }
}
unsafe fn install(layer: Win, region: HRGN) -> bool {
    if SetWindowRgn(layer, region, 1) != 0 {
        return true;
    }
    DeleteObject(region);
    false
}
pub(super) unsafe extern "system" fn layer_proc(h: Win, m: u32, a: usize, b: isize) -> isize {
    match m {
        WM_NCHITTEST => HTTRANSPARENT as _,
        WM_PAINT => {
            let mut ps = zeroed();
            let dc = BeginPaint(h, &mut ps);
            if let Some((_, g)) = ACTIVE.get() {
                let s = g.style;
                let bg = if s.on[1] { s.rgb[1] } else { s.rgb[2] };
                fill(
                    dc,
                    RECT {
                        left: 0,
                        top: 0,
                        right: g.w,
                        bottom: g.h,
                    },
                    bg,
                );
                if s.on[1] && s.on[2] {
                    let reg = g.rounded(g.px(2));
                    let brush = CreateSolidBrush(bgr(s.rgb[2]));
                    FillRgn(dc, reg, brush);
                    DeleteObject(brush);
                    DeleteObject(reg);
                }
            }
            EndPaint(h, &ps);
            0
        }
        _ => DefWindowProcW(h, m, a, b),
    }
}
pub(super) unsafe fn layout() {
    let Some(g) = visible_popup() else {
        dismiss();
        return;
    };
    if ACTIVE.get().is_some_and(|(_, old)| g == old) {
        return;
    }
    dismiss();
    let layer = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_TOPMOST,
        w!("Subtle.Surface"),
        null(),
        WS_POPUP,
        g.x,
        g.y,
        g.w,
        g.h,
        NIL,
        NIL,
        instance(),
        null(),
    );
    if layer.is_null() {
        return;
    }
    SetLayeredWindowAttributes(layer, 0, if g.style.on[2] { 206 } else { 255 }, LWA_ALPHA);
    if !g.shape(layer) || visible_popup() != Some(g) {
        DestroyWindow(layer);
        return;
    }
    ACTIVE.set(Some((layer, g)));
    SetWindowPos(
        layer,
        HWND_TOPMOST,
        g.x,
        g.y,
        g.w,
        g.h,
        SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER,
    );
    InvalidateRect(layer, null(), 0);
}
