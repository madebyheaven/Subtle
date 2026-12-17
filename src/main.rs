#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod desktop;
#[cfg(any(windows, test))]
mod logon;
#[cfg(any(windows, test))]
mod mask;
#[cfg(windows)]
fn main() {
    unsafe { desktop::run() }
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Subtle requires Windows 11.")
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Style {
    on: [bool; 3], // taskbar, outline, fill
    rgb: [u32; 3],
    popup_clear: bool,
    task_opacity: u8,
    fill_opacity: u8,
    border_px: u8,
    task_hover: u8,
    popup_hover: u8,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            on: [false; 3],
            popup_clear: false,
            task_opacity: 100,
            fill_opacity: 81,
            border_px: 2,
            task_hover: 40,
            popup_hover: 55,
            rgb: [0x20232d, 0x9adccd, 0x344451],
        }
    }
}
impl Style {
    // Keep the old custom-background bit so existing settings migrate unchanged.
    fn clear(self) -> bool {
        !self.on[0]
    }
    fn set_clear(&mut self, clear: bool) {
        self.on[0] = !clear
    }
    // Two native x64 message fields. Never pass pointers between processes.
    fn pack(self) -> (usize, isize) {
        let flags = self.on[0] as usize | (self.on[1] as usize) << 1 | (self.on[2] as usize) << 2;
        (
            self.rgb[0] as usize | (self.rgb[1] as usize) << 24 | flags << 48,
            self.rgb[2] as isize
                | (self.popup_clear as isize) << 24
                | (self.task_opacity as isize) << 25
                | (self.fill_opacity as isize) << 32
                | (self.border_px as isize) << 39
                | (self.task_hover as isize) << 43
                | (self.popup_hover as isize) << 50,
        )
    }
    fn unpack(a: usize, b: isize) -> Self {
        Self {
            on: [a & (1 << 48) != 0, a & (1 << 49) != 0, a & (1 << 50) != 0],
            task_opacity: (((b >> 25) & 127) as u8).min(100),
            fill_opacity: (((b >> 32) & 127) as u8).min(100),
            border_px: (((b >> 39) & 15) as u8).clamp(1, 8),
            task_hover: (((b >> 43) & 127) as u8).min(100),
            popup_hover: (((b >> 50) & 127) as u8).min(100),
            popup_clear: b & (1 << 24) != 0,
            rgb: [
                a as u32 & 0xffffff,
                (a >> 24) as u32 & 0xffffff,
                b as u32 & 0xffffff,
            ],
        }
    }
    fn encode(self) -> String {
        let mut s = format!("popup-v4 {}\n", self.popup_clear as u8);
        for i in 0..3 {
            s += &format!("{} {:06X}\n", self.on[i] as u8, self.rgb[i]);
        }
        s += &format!(
            "{} {} {}\n",
            self.task_opacity, self.fill_opacity, self.border_px
        );
        s += &format!("{} {}\n", self.task_hover, self.popup_hover);
        s
    }
    fn parse(s: &str) -> Option<Self> {
        let mut it = s.split_whitespace();
        // Versions 0.1 and 0.2 stored the obsolete strip width first.
        let header = it.next()?;
        let popup_clear = match header {
            "popup-v2" | "popup-v3" | "popup-v4" => match it.next()? {
                "0" => false,
                "1" => true,
                _ => return None,
            },
            "popup-v1" => false,
            _ if header.parse::<u32>().ok()? <= 4096 => false,
            _ => return None,
        };
        let mut v = Self {
            popup_clear,
            ..Self::default()
        };
        for i in 0..3 {
            v.on[i] = match it.next()? {
                "1" => true,
                "0" => false,
                _ => return None,
            };
            let hex = it.next()?;
            if hex.len() != 6 {
                return None;
            }
            v.rgb[i] = u32::from_str_radix(hex, 16).ok()?;
        }
        if matches!(header, "popup-v3" | "popup-v4") {
            v.task_opacity = it.next()?.parse().ok()?;
            v.fill_opacity = it.next()?.parse().ok()?;
            v.border_px = it.next()?.parse().ok()?;
            if v.task_opacity > 100 || v.fill_opacity > 100 || !(1..=8).contains(&v.border_px) {
                return None;
            }
        }
        if header == "popup-v4" {
            v.task_hover = it.next()?.parse().ok()?;
            v.popup_hover = it.next()?.parse().ok()?;
            if v.task_hover > 100 || v.popup_hover > 100 {
                return None;
            }
        }
        it.next().is_none().then_some(v)
    }
    fn has_tray(self) -> bool {
        self.on[1] || self.on[2] || self.popup_clear
    }
    fn popup_fill(self) -> bool {
        self.on[2] && !self.popup_clear
    }
    fn alpha(percent: u8) -> u32 {
        (percent as u32 * 255 + 50) / 100
    }
    #[cfg(any(windows, test))]
    fn popup_pixel(self) -> u32 {
        if !self.popup_fill() {
            return 0;
        }
        let a = Self::alpha(self.fill_opacity);
        let rgb = self.rgb[2];
        let channel = |v: u32| ((v & 255) * a + 127) / 255;
        a << 24 | channel(rgb >> 16) << 16 | channel(rgb >> 8) << 8 | channel(rgb)
    }
    #[cfg(windows)]
    fn clip_background(self) -> bool {
        self.popup_clear || (self.popup_fill() && self.fill_opacity < 100)
    }
    // Only the taskbar controls may change the helper configuration.
    fn config(self) -> String {
        let color = if !self.clear() && self.task_opacity > 0 {
            self.rgb[0] << 8 | Self::alpha(self.task_opacity)
        } else {
            0
        };
        format!(
            r##"{{
 "desktop_appearance": {{"accent":"clear","color":"#{color:08X}","show_line":false,"show_peek":true}},
 "task_view_opened_appearance": {{"enabled":false}},
 "hide_tray":true, "disable_saving":true, "use_xaml_context_menu":false
}}"##
        )
    }
}

// The XAML host includes the shadow. The visible panel is typically inset
// by 12 DIPs. Prefer measured symmetric edges when UI Automation supplies them.
fn panel_inset(w: i32, h: i32, dpi: i32, xaml: bool, measured: Option<i32>) -> i32 {
    if !xaml {
        return 0;
    }
    let px = |v| (v * dpi + 48) / 96;
    if let Some(n) = measured.filter(|&n| n >= 0 && n <= px(22) && h.min(w) - 2 * n >= px(32)) {
        return n;
    }
    let step = px(40);
    let residual = (h - px(8)).rem_euclid(step);
    if h.min(w) < px(60) || residual <= px(5) || residual >= step - px(5) {
        return 0;
    }
    px(12).min((w.min(h) - px(32)).max(0) / 2)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hover_settings_are_independent() {
        let old = Style::parse("popup-v3 0 1 123456 1 9ADCCD 1 344451 65 32 4").unwrap();
        assert_eq!((old.task_hover, old.popup_hover), (40, 55));
        for n in 0..=100 {
            let s = Style {
                task_hover: n,
                popup_hover: 100 - n,
                ..old
            };
            assert_eq!(Style::parse(&s.encode()), Some(s));
            let (a, b) = s.pack();
            assert_eq!(Style::unpack(a, b), s);
            assert_eq!(old.config(), s.config());
            assert_eq!(old.popup_pixel(), s.popup_pixel());
        }
        assert!(Style::parse(&old.encode().replace("40 55", "101 55")).is_none());
    }
    #[test]
    fn slider_values_round_trip() {
        for n in 0..=100 {
            let s = Style {
                task_opacity: n,
                fill_opacity: 100 - n,
                border_px: 1 + n % 8,
                on: [true; 3],
                ..Style::default()
            };
            assert_eq!(Style::parse(&s.encode()), Some(s));
            let (a, b) = s.pack();
            assert_eq!(Style::unpack(a, b), s);
        }
    }
    #[test]
    fn alpha_channels() {
        let mut s = Style {
            task_opacity: 50,
            fill_opacity: 50,
            on: [true; 3],
            ..Style::default()
        };
        assert!(s.config().contains("#20232D80"));
        assert_eq!(s.popup_pixel(), 0x801a2229);
        s.fill_opacity = 100;
        assert_eq!(s.popup_pixel(), 0xff344451);
        s.popup_clear = true;
        assert_eq!(s.popup_pixel(), 0);
        s.popup_clear = false;
        s.task_opacity = 0;
        s.fill_opacity = 0;
        assert_eq!(s.popup_pixel(), 0);
        assert!(s.config().contains("#00000000"));
    }
    #[test]
    fn slider_migration() {
        let v = Style::parse("popup-v2 0 1 20232D 1 9ADCCD 1 344451").unwrap();
        assert_eq!((v.task_opacity, v.fill_opacity, v.border_px), (100, 81, 2));
        for values in ["101 20 1", "40 255 2", "50 30 0", "12 34 9"] {
            assert!(
                Style::parse(&format!("popup-v3 0 1 20232D 1 9ADCCD 1 344451 {values}")).is_none()
            );
        }
    }
    #[test]
    fn stroke_tracks_panel() {
        assert_eq!(panel_inset(450, 140, 192, true, None), 24);
        assert_eq!(panel_inset(450, 140, 180, true, Some(24)), 24);
        assert_eq!(panel_inset(232, 112, 96, true, None), 12);
        assert_eq!(panel_inset(208, 88, 96, true, None), 0);
        assert_eq!(panel_inset(450, 140, 192, false, None), 0);
    }
    #[test]
    fn popup_clear_preserves_fill() {
        let mut s = Style::parse("popup-v1 1 234567 1 445566 1 123456").unwrap();
        let config = s.config();
        s.popup_clear = true;
        assert!(!s.popup_fill() && s.on[1]);
        assert_eq!(s.config(), config);
        let (a, b) = s.pack();
        assert_eq!(Style::unpack(a, b), s);
        assert_eq!(Style::parse(&s.encode()), Some(s));
        s.popup_clear = false;
        assert!(s.popup_fill());
    }
    #[test]
    fn modes() {
        for mask in 0..8 {
            let s = Style {
                on: [mask & 1 > 0, mask & 2 > 0, mask & 4 > 0],
                ..Style::default()
            };
            assert_eq!(Style::parse(&s.encode()), Some(s));
            assert_eq!(s.config().contains("#20232DFF"), mask & 1 != 0);
            assert_eq!(s.config().contains("#00000000"), mask & 1 == 0);
        }
    }
    #[test]
    fn clear_preserves_colors_and_tray() {
        for mask in 0..4 {
            let mut s = Style {
                on: [true, mask & 1 != 0, mask & 2 != 0],
                rgb: [0x146acd, 0xffffff, 0x223344],
                ..Style::default()
            };
            let original = s;
            s.set_clear(true);
            assert!(s.clear() && s.config().contains("#00000000"));
            assert!(!s.on[0]);
            assert_eq!(s.has_tray(), mask != 0);
            let (a, b) = s.pack();
            assert_eq!(Style::unpack(a, b), s);
            let mut reloaded = Style::parse(&s.encode()).unwrap();
            reloaded.set_clear(false);
            assert_eq!(reloaded, original);
            let (a, b) = reloaded.pack();
            assert_eq!(Style::unpack(a, b), original);
            {
                assert!(reloaded.config().contains("#146ACDFF"))
            }
        }
    }
    #[test]
    fn bad_data() {
        for s in [
            "",
            "4097 0 111111 0 222222 0 333333",
            "0 1 abcdef 0 000000 1 abcdeZ",
            "1 1 456",
        ] {
            assert!(Style::parse(s).is_none())
        }
    }
    #[test]
    fn legacy_width_is_ignored() {
        let v = Style::parse("320 1 445566 1 778899 1 AABBCC").unwrap();
        assert_eq!(v.on, [true; 3]);
        assert!(v.encode().starts_with("popup-v4"));
        assert_eq!(Style::parse(&v.encode()), Some(v));
    }
    #[test]
    fn popup_does_not_change_taskbar() {
        for clear in [true, false] {
            let mut s = Style::default();
            s.set_clear(clear);
            let original = s.config();
            for bits in 0..4 {
                s.on[1] = bits & 1 != 0;
                s.on[2] = bits & 2 != 0;
                s.rgb[1] = 0;
                s.rgb[2] = 0xffffff;
                assert_eq!(s.config(), original);
            }
        }
    }
}
