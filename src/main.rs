#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(test)]
mod cleanup;
#[cfg(windows)]
mod desktop;
#[cfg(test)]
mod logon;
#[cfg(any(windows, test))]
mod mask;
#[cfg(windows)]
mod protocol;
#[cfg(any(windows, test))]
mod readiness;
#[cfg(windows)]
fn main() {
    unsafe { desktop::run() }
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Subtle requires Windows 11.")
}

#[cfg(test)]
mod height;
#[cfg(test)]
use height::settings_height;
#[cfg(any(windows, test))]
#[allow(dead_code)]
mod style;
#[cfg(any(windows, test))]
use style::Style;
#[cfg(any(windows, test))]
mod cache;
#[cfg(any(windows, test))]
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
    fn settings_fit_scaled_work_areas() {
        assert_eq!(settings_height(1032, 96), 688);
        assert_eq!(settings_height(900, 144), 544);
        for (work, dpi) in [(720, 96), (840, 120), (1008, 144), (1344, 192)] {
            assert!((settings_height(work, dpi) + 56) * dpi as i32 <= work * 96);
        }
        assert_eq!(settings_height(0, 0), 688);
    }
    #[test]
    fn hover_settings_are_independent() {
        let old = Style::parse("popup-v3 0 1 123456 1 9ADCCD 1 344451 65 32 4").unwrap();
        assert_eq!((old.task_hover, old.popup_hover), (0, 0));
        assert_eq!(
            Style::parse("popup-v4 0 1 123456 1 9ADCCD 1 344451 65 32 4 40 55"),
            Some(old)
        );
        assert_eq!(Style::pixel(0xff8000, 50), 0x80804000);
        assert!(Style::parse(&old.encode().replace("FFFFFF", "GGFFFF")).is_none());
        for n in 0..=100 {
            let s = Style {
                task_hover: n,
                popup_hover: 100 - n,
                hover_rgb: [0x123456, 0xff0088],
                ..old
            };
            assert_eq!(Style::parse(&s.encode()), Some(s));
            assert_eq!(old.config(), s.config());
            assert_eq!(old.popup_pixel(), s.popup_pixel());
        }
        assert!(Style::parse(&old.encode().replace("0 0\nFFFFFF", "101 55\nFFFFFF")).is_none());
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
            let mut reloaded = Style::parse(&s.encode()).unwrap();
            reloaded.set_clear(false);
            assert_eq!(reloaded, original);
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
        assert!(v.encode().starts_with("popup-v5"));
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
