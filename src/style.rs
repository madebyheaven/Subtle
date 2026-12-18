#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Style {
    pub(crate) on: [bool; 3], // taskbar, outline, fill
    pub(crate) rgb: [u32; 3],
    pub(crate) popup_clear: bool,
    pub(crate) task_opacity: u8,
    pub(crate) fill_opacity: u8,
    pub(crate) border_px: u8,
    pub(crate) task_hover: u8,
    pub(crate) popup_hover: u8,
    pub(crate) hover_rgb: [u32; 2],
}
impl Default for Style {
    fn default() -> Self {
        Self {
            on: [false; 3],
            popup_clear: false,
            task_opacity: 100,
            fill_opacity: 81,
            border_px: 2,
            task_hover: 0,
            popup_hover: 0,
            hover_rgb: [0xffffff; 2],
            rgb: [0x20232d, 0x9adccd, 0x344451],
        }
    }
}
impl Style {
    // Keep the old custom-background bit so existing settings migrate unchanged.
    pub(crate) fn clear(self) -> bool {
        !self.on[0]
    }
    pub(crate) fn set_clear(&mut self, clear: bool) {
        self.on[0] = !clear
    }
    pub(crate) fn encode(self) -> String {
        let mut s = format!("popup-v5 {}\n", self.popup_clear as u8);
        for i in 0..3 {
            s += &format!("{} {:06X}\n", self.on[i] as u8, self.rgb[i]);
        }
        s += &format!(
            "{} {} {}\n",
            self.task_opacity, self.fill_opacity, self.border_px
        );
        s += &format!("{} {}\n", self.task_hover, self.popup_hover);
        s += &format!("{:06X} {:06X}\n", self.hover_rgb[0], self.hover_rgb[1]);
        s
    }
    pub(crate) fn parse(s: &str) -> Option<Self> {
        let mut it = s.split_whitespace();
        // Versions 0.1 and 0.2 stored the obsolete strip width first.
        let header = it.next()?;
        let popup_clear = match header {
            "popup-v2" | "popup-v3" | "popup-v4" | "popup-v5" => match it.next()? {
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
        if matches!(header, "popup-v3" | "popup-v4" | "popup-v5") {
            v.task_opacity = it.next()?.parse().ok()?;
            v.fill_opacity = it.next()?.parse().ok()?;
            v.border_px = it.next()?.parse().ok()?;
            if v.task_opacity > 100 || v.fill_opacity > 100 || !(1..=8).contains(&v.border_px) {
                return None;
            }
        }
        if matches!(header, "popup-v4" | "popup-v5") {
            v.task_hover = it.next()?.parse().ok()?;
            v.popup_hover = it.next()?.parse().ok()?;
            if v.task_hover > 100 || v.popup_hover > 100 {
                return None;
            }
        }
        if header == "popup-v4" {
            // Glow strength has no equivalent in the flat Windows highlight.
            v.task_hover = 0;
            v.popup_hover = 0;
        }
        if header == "popup-v5" {
            for color in &mut v.hover_rgb {
                let hex = it.next()?;
                if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return None;
                }
                *color = u32::from_str_radix(hex, 16).ok()?;
            }
        }
        it.next().is_none().then_some(v)
    }
    pub(crate) fn has_tray(self) -> bool {
        self.on[1] || self.on[2] || self.popup_clear
    }
    pub(crate) fn popup_fill(self) -> bool {
        self.on[2] && !self.popup_clear
    }
    pub(crate) fn alpha(percent: u8) -> u32 {
        (percent as u32 * 255 + 50) / 100
    }
    #[cfg(any(windows, test))]
    pub(crate) fn popup_pixel(self) -> u32 {
        if !self.popup_fill() {
            return 0;
        }
        Self::pixel(self.rgb[2], self.fill_opacity)
    }
    pub(crate) fn pixel(rgb: u32, opacity: u8) -> u32 {
        let a = Self::alpha(opacity);
        let channel = |v: u32| ((v & 255) * a + 127) / 255;
        a << 24 | channel(rgb >> 16) << 16 | channel(rgb >> 8) << 8 | channel(rgb)
    }
    #[cfg(windows)]
    pub(crate) fn clip_background(self) -> bool {
        self.popup_clear || (self.popup_fill() && self.fill_opacity < 100)
    }
    // Only the taskbar controls may change the helper configuration.
    pub(crate) fn config(self) -> String {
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
