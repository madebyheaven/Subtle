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
        let size = (bar.bottom - bar.top).min(bar.right - bar.left);
        if w >= size / 3
            && w <= size * 6
            && h >= size / 2
            && h <= size + 4
            && (w < bar.right - bar.left || h < bar.bottom - bar.top)
        {
            return Some(RECT {
                left: r.left.max(bar.left),
                right: r.right.min(bar.right),
                top: r.top.max(bar.top),
                bottom: r.bottom.min(bar.bottom),
            });
        }
        if w >= bar.right - bar.left && h >= bar.bottom - bar.top {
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
        let size = (bar.bottom - bar.top).min(bar.right - bar.left);
        // Legacy taskbar controls already expose their own HWND bounds.
        let bounds = if hit != owner
            && GetWindowRect(hit, &mut r) != 0
            && r.right - r.left <= size * 2
            && r.bottom - r.top >= size / 2
            && r.bottom - r.top <= size + 4
        {
            r
        } else {
            accessible(p, bar)?
        };
        return Some(Target {
            owner,
            bounds,
            popup: false,
        });
    }
    if (s.popup_hover == 0 && !s.popup_clear && !s.popup_fill())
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
    })
}
pub(super) unsafe fn tick() {
    let s = STYLE.get();
    if s.task_hover == 0 && s.popup_hover == 0 && !s.popup_fill() && !s.popup_clear {
        return;
    }
    let mut p = zeroed();
    if GetCursorPos(&mut p) == 0 {
        reset();
        return;
    }

    let old = CURRENT.get();
    if old.is_some_and(|t| IsWindowVisible(t.owner) == 0) {
        reset();
        return;
    }
    if LAST.get() == Some((p.x, p.y)) {
        return;
    }
    if old.is_some_and(|t| PtInRect(&t.bounds, p) != 0) {
        return;
    }
    reset();
    LAST.set(Some((p.x, p.y)));
    let Some(t) = target(p, s) else {
        return;
    };
    let level = if t.popup { s.popup_hover } else { s.task_hover };
    let mut r = t.bounds;
    // Explorer's popup tile nearly fills its 40 DIP grid cell.
    let pad = if t.popup {
        1
    } else {
        ((r.bottom - r.top) / 14).max(1)
    };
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
    let radius = if classic::active() {
        0
    } else {
        (h.min(w) / 9).max(2)
    };
    let pixel = if level == 0 {
        // Clear and Fill hide Explorer's own button background.
        if bright(r) {
            Style::pixel(0, 5)
        } else {
            Style::pixel(0xffffff, 6)
        }
    } else {
        Style::pixel(s.hover_rgb[t.popup as usize], level)
    };
    let ok = popup::surface(layer, r.left, r.top, w, h, |pixels, dc| {
        // Sample just this button on entry so even opaque tints can
        // leave contrasting icons, badges and text visible.
        let screen = GetDC(NIL);
        let sampled = !screen.is_null()
            && BitBlt(dc, 0, 0, w, h, screen, r.left, r.top, SRCCOPY) != 0
            && GdiFlush() != 0;
        if !screen.is_null() {
            ReleaseDC(NIL, screen);
        }
        let bg = sampled.then(|| crate::mask::button_background(pixels, w, h));
        for y in 0..h {
            for x in 0..w {
                let dx = (radius - x.min(w - 1 - x)).max(0);
                let dy = (radius - y.min(h - 1 - y)).max(0);
                let dst = &mut pixels[(y * w + x) as usize];
                let ink = if let Some(bg) = bg {
                    crate::mask::distance(*dst, bg) > 28
                } else {
                    x >= w / 6 && x < w - w / 6 && y >= h / 6 && y < h - h / 6
                };
                *dst = if ink || dx * dx + dy * dy > radius * radius {
                    0
                } else {
                    pixel
                };
            }
        }
        if t.popup {
            popup::preserve_icons(r, pixels);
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
