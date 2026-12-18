// Measure the local panel color around each icon. Return horizontal runs of
// foreground pixels, keeping the original Explorer glyphs and their detail.
pub type Run = (i32, i32, i32); // y, left, exclusive right

pub fn button_background(pixels: &[u32], w: i32, h: i32) -> u32 {
    let mut samples = [0; 12];
    for (i, n) in [1, 2, 3].into_iter().enumerate() {
        let at = |x, y| pixels[(y * w + x) as usize] & 0xffffff;
        let edge = (h.min(w) / 10).max(1);
        samples[i * 4..i * 4 + 4].copy_from_slice(&[
            at(w * n / 4, edge),
            at(w * n / 4, h - 1 - edge),
            at(edge, h * n / 4),
            at(w - 1 - edge, h * n / 4),
        ]);
    }
    samples.sort_unstable();
    samples[6]
}
pub fn distance(a: u32, b: u32) -> u32 {
    [0, 8, 16]
        .into_iter()
        .map(|s| ((a >> s) & 255).abs_diff((b >> s) & 255))
        .max()
        .unwrap()
}
pub fn foreground(pixels: &[u32], w: i32, h: i32, dpi: i32) -> Option<Vec<Run>> {
    let px = |v: i32| (v * dpi + 48) / 96;
    let step = px(40);
    let (cols, rows) = (w / step, h / step);
    if cols < 1 || rows < 1 || w % step > px(18) || h % step > px(18) {
        return None;
    }
    let at = |x: i32, y: i32| pixels[(y * w + x) as usize] & 0xffffff;
    let mut runs = Vec::new();
    let r = px(12);
    let ring = px(14);
    for row in 0..rows {
        let cy = (h - rows * step + step) / 2 + row * step;
        for col in 0..cols {
            let cx = (w - cols * step + step) / 2 + col * step;
            let mut samples = [0u32; 12];
            for (i, d) in [-r, 0, r].into_iter().enumerate() {
                samples[i * 4..i * 4 + 4].copy_from_slice(&[
                    at(cx - ring, cy + d),
                    at(cx + ring, cy + d),
                    at(cx + d, cy - ring),
                    at(cx + d, cy + ring),
                ]);
            }
            samples.sort_unstable();
            let bg = samples[6];
            let mut noise = samples.map(|p| distance(p, bg));
            noise.sort_unstable();
            // Wallpaper or a partially drawn animation isn't a reliable mask.
            if noise[8] > 12 {
                return None;
            }
            let threshold = (noise[8] + 3).max(5);
            let before = runs.len();
            let mut count = 0;
            for y in cy - r..cy + r {
                let mut left = None;
                for x in cx - r..=cx + r {
                    if x < cx + r && distance(at(x, y), bg) > threshold {
                        left.get_or_insert(x);
                        count += 1;
                    } else if let Some(start) = left.take() {
                        runs.push((y, start, x));
                    }
                }
            }
            if count < px(2).pow(2) {
                runs.truncate(before);
            }
            if count > px(21).pow(2) {
                return None;
            }
        }
    }
    runs.sort_unstable();
    (!runs.is_empty()).then_some(runs)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn button_sample_ignores_center_and_badge() {
        let mut pixels = vec![0x222222; 40 * 40];
        pixels[20 * 40 + 20] = 0xffffff;
        pixels[4 * 40 + 30] = 0xff0000;
        assert_eq!(button_background(&pixels, 40, 40), 0x222222);
    }
    #[test]
    fn leaves_gaps_inside_and_between_glyphs() {
        let mut data = vec![0x292929; 88 * 48];
        for y in 16..32 {
            for x in 16..32 {
                if !(20..28).contains(&x) {
                    data[y * 88 + x] = 0xffffff;
                }
            }
        }
        let runs = foreground(&data, 88, 48, 96).unwrap();
        assert_eq!(runs.len(), 32);
        assert_eq!(&runs[..2], &[(16, 16, 20), (16, 28, 32)]);
    }
    #[test]
    fn ignores_unpainted_frames_and_panel_noise() {
        let mut data = vec![0x282828; 96 * 96];
        data[46 * 96 + 46] = 0x2b2b2b;
        assert!(foreground(&data, 96, 96, 192).is_none());
        for y in 32..64 {
            data[y * 96 + 32..y * 96 + 64].fill(0x00ff88);
        }
        assert_eq!(foreground(&data, 96, 96, 192).unwrap().len(), 32);
    }
}
