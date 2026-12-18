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
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Grid {
    pub left: i32,
    pub top: i32,
    pub cols: i32,
    pub rows: i32,
    pub dx: i32,
    pub dy: i32,
}
impl Grid {
    pub fn new(
        w: i32,
        h: i32,
        dpi: i32,
        classic: bool,
        toolbar: Option<(i32, i32, i32, i32, i32, i32)>,
    ) -> Option<Self> {
        if !(96..=768).contains(&dpi) || !(1..=2048).contains(&w) || !(1..=2048).contains(&h) {
            return None;
        }
        let px = |n: i32| (n * dpi + 48) / 96;
        let mut area = (0, 0, w, h);
        if classic {
            if let Some((x, y, width, height, dx, dy)) = toolbar {
                if x >= 0 && y >= 0 && width > 0 && height > 0 && x + width <= w && y + height <= h
                {
                    area = (x, y, width, height);
                    if [dx, dy].iter().all(|&d| (px(28)..=px(64)).contains(&d))
                        && width >= dx
                        && height >= dy
                    {
                        return Some(Self {
                            left: x + (width % dx) / 2,
                            top: y + (height % dy) / 2,
                            cols: width / dx,
                            rows: height / dy,
                            dx,
                            dy,
                        });
                    }
                }
            }
        }
        let (x, y, width, height) = area;
        let steps: &[i32] = if classic { &[32, 40] } else { &[40] };
        let step = steps
            .iter()
            .map(|&n| px(n))
            .filter(|&d| width >= d && height >= d && width % d <= px(18) && height % d <= px(18))
            .min_by_key(|&d| width % d + height % d)?;
        Some(Self {
            left: x + (width % step) / 2,
            top: y + (height % step) / 2,
            cols: width / step,
            rows: height / step,
            dx: step,
            dy: step,
        })
    }
    pub fn cell(self, x: i32, y: i32) -> Option<(i32, i32)> {
        let (x, y) = (x - self.left, y - self.top);
        if !(0..self.cols * self.dx).contains(&x) || !(0..self.rows * self.dy).contains(&y) {
            return None;
        }
        Some((
            self.left + x / self.dx * self.dx,
            self.top + y / self.dy * self.dy,
        ))
    }
}

pub fn foreground(pixels: &[u32], w: i32, dpi: i32, grid: Grid) -> Option<Vec<Run>> {
    let px = |v: i32| (v * dpi + 48) / 96;
    let at = |x: i32, y: i32| pixels[(y * w + x) as usize] & 0xffffff;
    let mut runs = Vec::new();
    let r = px(12);
    let ring = px(14).min(grid.dx.min(grid.dy) / 2 - 1);
    for row in 0..grid.rows {
        let cy = grid.top + grid.dy / 2 + row * grid.dy;
        for col in 0..grid.cols {
            let cx = grid.left + grid.dx / 2 + col * grid.dx;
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
    fn classic_toolbar_geometry() {
        for dpi in [96, 120, 144, 192] {
            let d = 32 * dpi / 96;
            let grid = Grid::new(d * 5 + 8, d * 2 + 8, dpi, true, None).unwrap();
            assert_eq!(grid.cell(4 + d * 4, 4 + d), Some((4 + d * 4, 4 + d)));
            assert_eq!(grid.cell(3, 6), None);
        }
        let g = Grid::new(120, 90, 96, true, Some((6, 5, 108, 80, 36, 40))).unwrap();
        assert_eq!(g.cell(45, 56), Some((42, 45)));
        let mut data = vec![0; 120 * 90];
        for y in 57..73 {
            data[y * 120 + 52..y * 120 + 68].fill(0xffffff);
        }
        let runs = foreground(&data, 120, 96, g).unwrap();
        assert_eq!(runs[0], (57, 52, 68));
        assert_eq!(runs.len(), 16);
    }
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
        let runs = foreground(&data, 88, 96, Grid::new(88, 48, 96, false, None).unwrap()).unwrap();
        assert_eq!(runs.len(), 32);
        assert_eq!(&runs[..2], &[(16, 16, 20), (16, 28, 32)]);
    }
    #[test]
    fn ignores_unpainted_frames_and_panel_noise() {
        let mut data = vec![0x282828; 96 * 96];
        data[46 * 96 + 46] = 0x2b2b2b;
        assert!(foreground(&data, 96, 192, Grid::new(96, 96, 192, false, None).unwrap()).is_none());
        for y in 32..64 {
            data[y * 96 + 32..y * 96 + 64].fill(0x00ff88);
        }
        assert_eq!(
            foreground(&data, 96, 192, Grid::new(96, 96, 192, false, None).unwrap())
                .unwrap()
                .len(),
            32
        );
    }
}
