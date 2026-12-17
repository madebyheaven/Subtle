#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod desktop;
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
}
impl Default for Style {
    fn default() -> Self {
        Self {
            on: [false; 3],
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
            self.rgb[2] as isize,
        )
    }
    fn unpack(a: usize, b: isize) -> Self {
        Self {
            on: [a & (1 << 48) != 0, a & (1 << 49) != 0, a & (1 << 50) != 0],
            rgb: [
                a as u32 & 0xffffff,
                (a >> 24) as u32 & 0xffffff,
                b as u32 & 0xffffff,
            ],
        }
    }
    fn encode(self) -> String {
        let mut s = String::from("popup-v1\n");
        for i in 0..3 {
            s += &format!("{} {:06X}\n", self.on[i] as u8, self.rgb[i]);
        }
        s
    }
    fn parse(s: &str) -> Option<Self> {
        let mut it = s.split_whitespace();
        // Versions 0.1 and 0.2 stored the obsolete strip width first.
        let header = it.next()?;
        if header != "popup-v1" && header.parse::<u32>().ok()? > 4096 {
            return None;
        }
        let mut v = Self::default();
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
        it.next().is_none().then_some(v)
    }
    fn has_tray(self) -> bool {
        self.on[1] || self.on[2]
    }
    // Only the taskbar controls may change the helper configuration.
    fn config(self) -> String {
        let color = if !self.clear() {
            self.rgb[0] << 8 | 255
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
#[cfg(test)]
mod tests {
    use super::*;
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
        assert!(v.encode().starts_with("popup-v1"));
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
