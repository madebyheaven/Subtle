// A single input-transparent surface follows the hovered shell button.
use super::*;
use windows::Win32::{
    Foundation::POINT as UiPoint,
    System::Com::*,
    UI::Accessibility::{CUIAutomation, IUIAutomation},
};

#[derive(Clone, Copy)]
struct Target {
    owner: Win,
    bounds: RECT,
    popup: bool,
    darken: bool,
}
thread_local! {
    static LAYER:Cell<Win>=const{Cell::new(NIL)};
    static CURRENT:Cell<Option<Target>>=const{Cell::new(None)};
    static LAST:Cell<Option<(i32,i32)>>=const{Cell::new(None)};
    static API:RefCell<Option<IUIAutomation>>=const{RefCell::new(None)};
    static COM:Cell<bool>=const{Cell::new(false)};
}
pub(super) unsafe fn reset() {
    LAST.set(None);
    if CURRENT.take().is_some() && !LAYER.get().is_null() {
        ShowWindow(LAYER.get(), SW_HIDE);
    }
}
pub(super) unsafe fn stop() {
    reset();
    let layer = LAYER.replace(NIL);
    if !layer.is_null() {
        DestroyWindow(layer);
    }
    API.take();
    if COM.replace(false) {
        CoUninitialize();
    }
}
unsafe fn accessible(p: POINT, bar: RECT) -> Option<RECT> {
    if !COM.get() {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return None;
        }
        COM.set(true);
        API.set(CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok());
    }
    let api = API.with_borrow(Clone::clone)?;
    let mut item = api.ElementFromPoint(UiPoint { x: p.x, y: p.y }).ok()?;
    for _ in 0..4 {
        let r = item.CurrentBoundingRectangle().ok()?;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let size = bar.bottom - bar.top;
        if w >= size / 3
            && w <= size * 6
            && h >= size / 2
            && h <= size + 4
            && w < bar.right - bar.left
        {
            return Some(RECT {
                left: r.left.max(bar.left),
                right: r.right.min(bar.right),
                top: r.top.max(bar.top),
                bottom: r.bottom.min(bar.bottom),
            });
        }
        if w >= bar.right - bar.left {
            break;
        }
        item = api.ControlViewWalker().ok()?.GetParentElement(&item).ok()?;
    }
    None
}
// Sample a corner inside the button once on entry, away from its glyph.
unsafe fn bright(r: RECT) -> bool {
    let dc = GetDC(NIL);
    if dc.is_null() {
        return false;
    }
    let inset = ((r.bottom - r.top) / 5).max(1);
    let color = GetPixel(dc, r.left + inset, r.top + inset);
    ReleaseDC(NIL, dc);
    color != u32::MAX
        && ((color & 255) * 3 + ((color >> 8) & 255) * 6 + ((color >> 16) & 255)) > 1950
}
unsafe fn target(p: POINT, s: Style) -> Option<Target> {
    let hit = WindowFromPoint(p);
    let owner = GetAncestor(hit, GA_ROOT);
    let mut name = [0u16; 64];
    let len = GetClassNameW(owner, name.as_mut_ptr(), 64).max(0) as usize;
    let class = |text: &str| name[..len].iter().copied().eq(text.encode_utf16());
    if s.task_hover > 0 && (class("Shell_TrayWnd") || class("Shell_SecondaryTrayWnd")) {
        let mut bar = zeroed();
        if GetWindowRect(owner, &mut bar) == 0 || bar.bottom - bar.top < 16 {
            return None;
        }
        let mut r = zeroed();
        let size = bar.bottom - bar.top;
        // Legacy taskbar controls already expose their own HWND bounds.
        let bounds = if hit != owner
            && GetWindowRect(hit, &mut r) != 0
            && r.right - r.left <= size * 2
            && r.bottom - r.top >= size / 2
        {
            r
        } else {
            accessible(p, bar)?
        };
        return Some(Target {
            owner,
            bounds,
            popup: false,
            darken: bright(bounds),
        });
    }
    if s.popup_hover == 0
        || (!s.has_tray()
            && !class("TopLevelWindowForOverflowXamlIsland")
            && !class("NotifyIconOverflowWindow"))
    {
        return None;
    }
    let (owner, bounds) = popup::hover_cell(p)?;
    Some(Target {
        owner,
        bounds,
        popup: true,
        darken: bright(bounds),
    })
}
pub(super) unsafe fn tick() {
    let mut p = zeroed();
    if GetCursorPos(&mut p) == 0 {
        reset();
        return;
    }
    let s = STYLE.get();
    let old = CURRENT.get();
    if old.is_some_and(|t| IsWindowVisible(t.owner) == 0) {
        reset();
        return;
    }
    if LAST.get() == Some((p.x, p.y)) {
        return;
    }
    let t = if let Some(t) = old.filter(|t| PtInRect(&t.bounds, p) != 0) {
        t
    } else {
        reset();
        LAST.set(Some((p.x, p.y)));
        let Some(t) = target(p, s) else {
            return;
        };
        t
    };
    let level = if t.popup { s.popup_hover } else { s.task_hover };
    if level == 0 {
        reset();
        return;
    }
    let mut r = t.bounds;
    let pad = ((r.bottom - r.top) / 14).max(1);
    InflateRect(&mut r, -pad, -pad);
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if !(4..=1024).contains(&w) || !(4..=320).contains(&h) {
        reset();
        return;
    }
    let mut layer = LAYER.get();
    if layer.is_null() {
        layer = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_TOPMOST,
            w!("Subtle.Surface"),
            null(),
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
        if layer.is_null() {
            return;
        }
        LAYER.set(layer);
    }
    let radius = (h.min(w) / 5).max(2);
    let darken = t.darken;
    let ok = popup::surface(layer, r.left, r.top, w, h, |pixels| {
        for y in 0..h {
            for x in 0..w {
                let dx = (radius - x.min(w - 1 - x)).max(0);
                let dy = (radius - y.min(h - 1 - y)).max(0);
                let d2 = (x + r.left - p.x).pow(2) + (y + r.top - p.y).pow(2);
                let intensity = 32 + 72 * h * h / (h * h + 6 * d2);
                let alpha = if dx * dx + dy * dy > radius * radius {
                    0
                } else {
                    level as u32 * intensity as u32 / 100
                };
                pixels[(y * w + x) as usize] = if darken {
                    alpha << 24
                } else {
                    alpha * 0x01010101
                };
            }
        }
    });
    if !ok {
        reset();
        return;
    }
    if CURRENT.get().is_none() {
        SetWindowPos(
            layer,
            HWND_TOPMOST,
            r.left,
            r.top,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER,
        );
    }
    CURRENT.set(Some(t));
    LAST.set(Some((p.x, p.y)));
}
