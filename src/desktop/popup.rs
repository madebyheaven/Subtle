//! Decorations for Explorer's hidden-icons flyout only.
use super::*;
use crate::mask::Run;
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
    xaml: bool,
}
thread_local! {
 static MASK:RefCell<Vec<Run>>=const{RefCell::new(Vec::new())};
 static FALLBACK:Cell<bool>=const{Cell::new(false)};
 static PROBE:Cell<Option<(Win,u32)>>=const{Cell::new(None)};
 static VISIBLE:Cell<bool>=const{Cell::new(false)};
 static LAST:Cell<Win>=const{Cell::new(NIL)};
 static RETRIES:Cell<u8>=const{Cell::new(0)};
 static ACTIVE:Cell<Option<(Win,Flyout)>>=const{Cell::new(None)};
 static HOOK:Cell<HWINEVENTHOOK>=const{Cell::new(NIL)};
 static SAVED:Cell<Option<(Win,u32,HRGN)>>=const{Cell::new(None)};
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
    dismiss();
    FALLBACK.set(false);
    LAST.set(NIL);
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
        EVENT_OBJECT_REORDER,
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
    if ACTIVE.get().is_some_and(|(_, g)| g.window == h) {
        match kind {
            EVENT_OBJECT_DESTROY => {
                dismiss();
                return;
            }
            EVENT_OBJECT_HIDE => {
                park();
                return;
            }
            EVENT_OBJECT_REORDER => {
                if IsWindowVisible(h) == 0 {
                    dismiss();
                }
                return;
            }
            _ => {}
        }
    }
    if kind == EVENT_OBJECT_SHOW && CLASSES.iter().any(|&class| FindWindowW(class, null()) == h) {
        RETRIES.set(15);
        opening();
    }
}
// A layered child is hidden and shown by Explorer with its parent. A separate
// surface (Clear with border, or fallback) must be explicitly hidden.
unsafe fn park() {
    if let Some((layer, g)) = ACTIVE.get() {
        if !layer.is_null() && GetParent(layer) != g.window {
            // Park the host with only native glyphs visible. This keeps
            // Explorer's stock gray fill out of the first composition.
            if g.style.popup_fill() && IsWindowVisible(g.window) == 0 && SAVED.get().is_none() {
                let runs = MASK.with_borrow(Clone::clone);
                g.panel().clip_popup(g, &runs);
            }
            ShowWindow(layer, SW_HIDE);
        }
    }
}
pub(super) unsafe fn invalidate() {
    dismiss();
    RETRIES.set(15);
    opening();
}
// Explorer may reuse a hidden host without firing a new accessibility event.
// Only check its cached visibility bit while a popup style is enabled.
pub(super) unsafe fn sync_watchdog() {
    let s = STYLE.get();
    if s.has_tray() || s.task_hover > 0 || s.popup_hover > 0 {
        SetTimer(MAIN.get(), 5, 16, None);
    } else {
        KillTimer(MAIN.get(), 5);
    }
}
pub(super) unsafe fn check_visibility() {
    let mut h = LAST.get();
    if h.is_null() || IsWindow(h) == 0 {
        h = CLASSES
            .iter()
            .map(|&c| FindWindowW(c, null()))
            .find(|w| !w.is_null())
            .unwrap_or(NIL);
        LAST.set(h);
        VISIBLE.set(false);
    }
    let visible = !h.is_null() && IsWindowVisible(h) != 0;
    if VISIBLE.replace(visible) != visible {
        if visible {
            RETRIES.set(15);
            opening();
        } else {
            park();
        }
    }
}
pub(super) unsafe fn opening() {
    layout();
    if ACTIVE.get().is_none() && RETRIES.get() > 0 {
        RETRIES.set(RETRIES.get() - 1);
        SetTimer(MAIN.get(), 3, 16, None);
    }
}
unsafe fn dismiss() {
    PROBE.set(None);
    KillTimer(MAIN.get(), 6);
    if let Some((layer, _)) = ACTIVE.take() {
        if !layer.is_null() {
            DestroyWindow(layer);
        }
    }
    MASK.set(Vec::new());
    restore(1);
}
unsafe fn restore(redraw: i32) {
    if let Some((window, owner, original)) = SAVED.take() {
        if (pid(window) != owner || SetWindowRgn(window, original, redraw) == 0)
            && !original.is_null()
        {
            DeleteObject(original);
        }
    }
}
unsafe fn visible_popup() -> Option<Flyout> {
    if !STYLE.get().has_tray() {
        return None;
    }
    locate()
}
unsafe fn locate() -> Option<Flyout> {
    let mut style = STYLE.get();
    style.hover_rgb = [0; 2];
    style.task_hover = 0;
    style.popup_hover = 0;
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
            let shadow = if class == CLASSES[0] {
                crate::panel_inset(
                    r.right - r.left,
                    r.bottom - r.top,
                    GetDpiForWindow(h) as i32,
                    true,
                    None,
                )
            } else {
                0
            };
            let mut panel = r;
            InflateRect(&mut panel, -shadow, -shadow);
            if IntersectRect(&mut overlap, &panel, &b) != 0 {
                continue;
            }
            let w = r.right - r.left;
            let height = r.bottom - r.top;
            if w < 24 || height < 24 {
                continue;
            }
            LAST.set(h);
            return Some(Flyout {
                window: h,
                xaml: class == CLASSES[0],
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
    fn panel(mut self) -> Self {
        let pad = crate::panel_inset(self.w, self.h, self.dpi, self.xaml, None);
        self.x += pad;
        self.y += pad;
        self.w -= 2 * pad;
        self.h -= 2 * pad;
        self
    }
    unsafe fn grid(self) -> Option<crate::mask::Grid> {
        let mut toolbar = None;
        if !self.xaml {
            let child = FindWindowExW(self.window, NIL, w!("ToolbarWindow32"), null());
            let mut r = zeroed();
            if !child.is_null() && GetWindowRect(child, &mut r) != 0 {
                // TB_GETBUTTONSIZE returns two packed integers. No remote pointers.
                let mut size = 0usize;
                SendMessageTimeoutW(child, WM_USER + 58, 0, 0, SMTO_ABORTIFHUNG, 40, &mut size);
                toolbar = Some((
                    r.left - self.x,
                    r.top - self.y,
                    r.right - r.left,
                    r.bottom - r.top,
                    (size & 65535) as i32,
                    ((size >> 16) & 65535) as i32,
                ));
            }
        }
        crate::mask::Grid::new(self.w, self.h, self.dpi, !self.xaml, toolbar)
    }
    // Read one frame of the visible popup only. Never store screenshots.
    unsafe fn glyphs(self) -> Option<Vec<Run>> {
        if !(1..=2048).contains(&self.w) || !(1..=2048).contains(&self.h) {
            return None;
        }
        let grid = self.grid()?;
        let src = GetDC(NIL);
        if src.is_null() {
            return None;
        }
        let dc = CreateCompatibleDC(src);
        if dc.is_null() {
            ReleaseDC(NIL, src);
            return None;
        }
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = self.w;
        info.bmiHeader.biHeight = -self.h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, NIL, 0);
        let mut runs = None;
        if !bitmap.is_null() {
            let old = SelectObject(dc, bitmap);
            if !old.is_null()
                && BitBlt(dc, 0, 0, self.w, self.h, src, self.x, self.y, SRCCOPY) != 0
                && GdiFlush() != 0
            {
                let pixels =
                    std::slice::from_raw_parts(bits.cast::<u32>(), (self.w * self.h) as usize);
                runs = crate::mask::foreground(pixels, self.w, self.dpi, grid);
            }
            SelectObject(dc, old);
            DeleteObject(bitmap);
        }
        DeleteDC(dc);
        ReleaseDC(NIL, src);
        runs
    }
    // Keep the native app buttons. Only remove the panel between them.
    unsafe fn clip_popup(self, host: Self, runs: &[Run]) -> bool {
        if runs.is_empty() {
            return false;
        }
        let Some(mask) = self.icon_region(runs, self.x - host.x, self.y - host.y) else {
            return false;
        };
        let original = CreateRectRgn(0, 0, 0, 0);
        if original.is_null() {
            DeleteObject(mask);
            return false;
        }
        let saved = if GetWindowRgn(host.window, original) == 0 {
            DeleteObject(original);
            NIL
        } else {
            original
        };
        let owner = pid(host.window);
        if owner != 0 && owner == PID.get() && install(host.window, mask) {
            SAVED.set(Some((host.window, owner, saved)));
            true
        } else {
            if owner == 0 || owner != PID.get() {
                DeleteObject(mask);
            }
            if !saved.is_null() {
                DeleteObject(saved);
            }
            false
        }
    }
    unsafe fn icon_region(self, runs: &[Run], dx: i32, dy: i32) -> Option<HRGN> {
        // RGNDATA is a header followed by ordered, non-overlapping rectangles.
        let bytes = size_of::<RGNDATAHEADER>() + runs.len() * size_of::<RECT>();
        let mut buffer = vec![0u32; bytes / 4];
        let header = buffer.as_mut_ptr().cast::<RGNDATAHEADER>();
        header.write(RGNDATAHEADER {
            dwSize: size_of::<RGNDATAHEADER>() as u32,
            iType: RDH_RECTANGLES,
            nCount: runs.len() as u32,
            nRgnSize: (runs.len() * size_of::<RECT>()) as u32,
            rcBound: RECT {
                left: dx,
                top: dy,
                right: dx + self.w,
                bottom: dy + self.h,
            },
        });
        let rects = header.add(1).cast::<RECT>();
        for (i, &(y, left, right)) in runs.iter().enumerate() {
            rects.add(i).write(RECT {
                left: left + dx,
                top: y + dy,
                right: right + dx,
                bottom: y + dy + 1,
            });
        }
        let region = ExtCreateRegion(null(), bytes as u32, header.cast());
        (!region.is_null()).then_some(region)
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
    if m == WM_NCHITTEST {
        HTTRANSPARENT as _
    } else {
        DefWindowProcW(h, m, a, b)
    }
}

// Draw the whole stroke into one premultiplied bitmap before showing it.
// Partial WM_PAINT clips on thin rings can leave the vertical edges unpainted.
unsafe fn draw(layer: Win, g: Flyout, runs: &[Run]) -> bool {
    surface(layer, g.x, g.y, g.w, g.h, |pixels, _| {
        let s = g.style;
        let fill = if runs.is_empty() { 0 } else { s.popup_pixel() };
        let line = i32::from(s.border_px);
        let radius = if g.xaml { g.px(8) } else { 0 };
        for y in 0..g.h {
            for x in 0..g.w {
                let edge_x = x.min(g.w - 1 - x);
                let edge_y = y.min(g.h - 1 - y);
                let dx = (radius - edge_x).max(0);
                let dy = (radius - edge_y).max(0);
                let stroke = s.on[1]
                    && (edge_x.min(edge_y) < line || dx * dx + dy * dy > (radius - line).pow(2));
                pixels[(y * g.w + x) as usize] = if dx * dx + dy * dy > radius * radius {
                    0
                } else if stroke {
                    0xff000000 | s.rgb[1]
                } else {
                    fill
                };
            }
        }
        if fill != 0 {
            for &(y, left, right) in runs {
                pixels[(y * g.w + left) as usize..(y * g.w + right) as usize].fill(0);
            }
        }
    })
}
pub(super) unsafe fn surface(
    layer: Win,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    paint: impl FnOnce(&mut [u32], HDC),
) -> bool {
    if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) {
        return false;
    }
    let dc = CreateCompatibleDC(NIL);
    if dc.is_null() {
        return false;
    }
    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut bits = null_mut();
    let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, NIL, 0);
    if bitmap.is_null() {
        DeleteDC(dc);
        return false;
    }
    let prev = SelectObject(dc, bitmap);
    let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), (w * h) as usize);
    paint(pixels, dc);
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    let ok = UpdateLayeredWindow(
        layer,
        NIL,
        &POINT { x, y },
        &SIZE { cx: w, cy: h },
        dc,
        &POINT { x: 0, y: 0 },
        0,
        &blend,
        ULW_ALPHA,
    ) != 0;
    SelectObject(dc, prev);
    DeleteObject(bitmap);
    DeleteDC(dc);
    ok
}
unsafe fn position(layer: Win, host: Flyout) -> bool {
    let panel = host.panel();
    let mut point = POINT {
        x: panel.x,
        y: panel.y,
    };
    let child = GetParent(layer) == host.window;
    if child && ScreenToClient(host.window, &mut point) == 0 {
        return false;
    }
    SetWindowPos(
        layer,
        if child { HWND_TOP } else { HWND_TOPMOST },
        point.x,
        point.y,
        panel.w,
        panel.h,
        SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER,
    ) != 0
}
// Some compositors accept a layered child but never composite it.
// Compare a point on the stroke or in the icon-free panel gutter.
unsafe fn sample(g: Flyout) -> u32 {
    let dc = GetDC(NIL);
    if dc.is_null() {
        return u32::MAX;
    }
    let y = if g.style.on[1] { 1 } else { g.px(5) };
    let value = GetPixel(dc, g.x + g.w / 2, g.y + y);
    ReleaseDC(NIL, dc);
    value
}
pub(super) unsafe fn verify() {
    KillTimer(MAIN.get(), 6);
    let Some((candidate, before)) = PROBE.take() else {
        return;
    };
    let Some((layer, host)) = ACTIVE.get() else {
        return;
    };
    if candidate != layer || visible_popup() != Some(host) {
        return;
    }
    if before == u32::MAX || sample(host.panel()) == before {
        FALLBACK.set(true);
        invalidate();
    }
}
pub(super) unsafe fn layout() {
    let Some(g) = visible_popup() else {
        if let Some((_, old)) = ACTIVE.get() {
            if old.style
                == (Style {
                    hover_rgb: [0; 2],
                    task_hover: 0,
                    popup_hover: 0,
                    ..STYLE.get()
                })
                && pid(old.window) == PID.get()
                && PID.get() != 0
                && IsWindowVisible(old.window) == 0
            {
                park();
                return;
            }
        }
        dismiss();
        return;
    };
    if let Some((layer, old)) = ACTIVE.get() {
        // A moved host still has the same local icon coordinates.
        if (Flyout {
            x: g.x,
            y: g.y,
            ..old
        }) == g
            && (layer.is_null()
                || (IsWindow(layer) != 0
                    && ((old == g && IsWindowVisible(layer) != 0) || position(layer, g))))
        {
            ACTIVE.set(Some((layer, g)));
            if !g.style.clip_background() && SAVED.get().is_some() {
                restore(0);
            }
            return;
        }
    }
    let cached = if ACTIVE.get().is_some_and(|(_, old)| {
        (Flyout {
            style: g.style,
            ..old
        }) == g
    }) {
        MASK.take()
    } else {
        Vec::new()
    };
    let restoring = SAVED.get().is_some() && cached.is_empty();
    dismiss();
    if restoring && (g.style.popup_clear || g.style.popup_fill()) {
        // Sample after Explorer repaints the region uncovered by Clear.
        RETRIES.set(12);
        SetTimer(MAIN.get(), 3, 16, None);
        return;
    }
    let host = g;
    let g = host.panel();
    let runs = if !cached.is_empty() {
        cached
    } else if g.style.popup_fill() || g.style.popup_clear {
        let Some(mask) = g.glyphs() else {
            return;
        };
        mask
    } else {
        Vec::new()
    };
    if visible_popup() != Some(host) {
        return;
    }
    if g.style.clip_background() {
        if g.clip_popup(host, &runs) {
            MASK.set(runs.clone());
            ACTIVE.set(Some((NIL, host)));
        }
        if !g.style.on[1] && g.style.popup_pixel() == 0 {
            return;
        }
    }
    // Layered child windows follow the native popup through hide/show and
    // movement. A clipped Clear host would also clip its border, so keep
    // that stroke independent. Fall back if the shell refuses a child.
    for child in [true, false] {
        if child && (FALLBACK.get() || g.style.clip_background() || !host.xaml) {
            continue;
        }
        let layer = CreateWindowExW(
            WS_EX_LAYERED
                | WS_EX_NOACTIVATE
                | WS_EX_TRANSPARENT
                | WS_EX_NOPARENTNOTIFY
                | if child {
                    0
                } else {
                    WS_EX_TOOLWINDOW | WS_EX_TOPMOST
                },
            w!("Subtle.Surface"),
            null(),
            if child { WS_CHILD } else { WS_POPUP },
            0,
            0,
            g.w,
            g.h,
            if child { host.window } else { NIL },
            NIL,
            instance(),
            null(),
        );
        if layer.is_null() {
            continue;
        }
        let before = child.then(|| sample(g));
        if draw(layer, g, &runs) && visible_popup() == Some(host) && position(layer, host) {
            if g.style.popup_fill() {
                MASK.set(runs);
            }
            ACTIVE.set(Some((layer, host)));
            if let Some(color) = before {
                PROBE.set(Some((layer, color)));
                SetTimer(MAIN.get(), 6, 16, None);
            }
            return;
        }
        DestroyWindow(layer);
    }
}

pub(super) unsafe fn hover_cell(p: POINT) -> Option<(Win, RECT)> {
    let g = if let Some((_, host)) = ACTIVE.get() {
        if IsWindowVisible(host.window) == 0 {
            return None;
        }
        host
    } else {
        if STYLE.get().has_tray() {
            return None;
        }
        locate()?
    }
    .panel();
    let grid = g.grid()?;
    let (left, top) = grid.cell(p.x - g.x, p.y - g.y)?;
    let occupied = |runs: &[Run]| {
        runs.iter().any(|&(line, l, _)| {
            (top..top + grid.dy).contains(&line) && (left..left + grid.dx).contains(&l)
        })
    };
    let found = MASK.with_borrow(|m| (!m.is_empty()).then(|| occupied(m)));
    if !found.unwrap_or_else(|| g.glyphs().is_some_and(|m| occupied(&m))) {
        return None;
    }
    let left = g.x + left;
    let top = g.y + top;
    Some((
        g.window,
        RECT {
            left,
            top,
            right: left + grid.dx,
            bottom: top + grid.dy,
        },
    ))
}

pub(super) fn preserve_icons(r: RECT, pixels: &mut [u32]) {
    let Some((_, host)) = ACTIVE.get() else {
        return;
    };
    let g = host.panel();
    let w = r.right - r.left;
    MASK.with_borrow(|runs| {
        for &(line, l, end) in runs {
            let y = line + g.y - r.top;
            if !(0..r.bottom - r.top).contains(&y) {
                continue;
            }
            let start = (l + g.x - r.left).clamp(0, w);
            let stop = (end + g.x - r.left).clamp(0, w);
            pixels[(y * w + start) as usize..(y * w + stop) as usize].fill(0);
        }
    });
}
