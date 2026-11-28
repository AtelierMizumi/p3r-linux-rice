use crate::image::{Region, Rgb8Image};
use crate::ssim::MetricError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mask {
    pub width: u32,
    pub height: u32,
    pub bits: Vec<bool>,
}

impl Mask {
    /// Pixels inside `region` whose BT.601 luma is at least `min_luma`; everything else is false.
    pub fn from_luma_threshold(img: &Rgb8Image, region: Region, min_luma: u8) -> Result<Mask, MetricError> {
        let in_x = region.x.checked_add(region.w).is_some_and(|e| e <= img.width);
        let in_y = region.y.checked_add(region.h).is_some_and(|e| e <= img.height);
        if region.w == 0 || region.h == 0 || !in_x || !in_y {
            return Err(MetricError::RegionOutOfBounds);
        }
        let mut bits = vec![false; img.width as usize * img.height as usize];
        for y in region.y..region.y + region.h {
            for x in region.x..region.x + region.w {
                let i = (y as usize * img.width as usize + x as usize) * 3;
                let luma = 0.299 * img.data[i] as f32 + 0.587 * img.data[i + 1] as f32 + 0.114 * img.data[i + 2] as f32;
                bits[y as usize * img.width as usize + x as usize] = luma >= min_luma as f32;
            }
        }
        Ok(Mask { width: img.width, height: img.height, bits })
    }
    pub fn count(&self) -> usize {
        self.bits.iter().filter(|b| **b).count()
    }
}

/// Fills triangles (pixel coordinates, either winding) at pixel centres; zero-area triangles are skipped.
pub fn rasterize(tris: &[[[f32; 2]; 3]], width: u32, height: u32) -> Mask {
    let mut bits = vec![false; width as usize * height as usize];
    for t in tris {
        if t.iter().flatten().any(|c| !c.is_finite()) {
            continue;
        }
        let area = (t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[1][1] - t[0][1]) * (t[2][0] - t[0][0]);
        if area.abs() < 1e-12 {
            continue;
        }
        let min_x = t.iter().map(|p| p[0]).fold(f32::MAX, f32::min).floor().max(0.0) as i64;
        let max_x = (t.iter().map(|p| p[0]).fold(f32::MIN, f32::max).ceil() as i64).min(width as i64 - 1);
        let min_y = t.iter().map(|p| p[1]).fold(f32::MAX, f32::min).floor().max(0.0) as i64;
        let max_y = (t.iter().map(|p| p[1]).fold(f32::MIN, f32::max).ceil() as i64).min(height as i64 - 1);
        let sign = area.signum();
        let edge = |a: [f32; 2], b: [f32; 2], p: [f32; 2]| ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) * sign;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                if edge(t[0], t[1], p) >= 0.0 && edge(t[1], t[2], p) >= 0.0 && edge(t[2], t[0], p) >= 0.0 {
                    bits[y as usize * width as usize + x as usize] = true;
                }
            }
        }
    }
    Mask { width, height, bits }
}

/// Otsu threshold of BT.601 luma inside `region`: the level that best separates dark from bright pixels.
/// Chosen by the data, not by eye.
pub fn otsu_threshold(img: &Rgb8Image, region: Region) -> Result<u8, MetricError> {
    let in_x = region.x.checked_add(region.w).is_some_and(|e| e <= img.width);
    let in_y = region.y.checked_add(region.h).is_some_and(|e| e <= img.height);
    if region.w == 0 || region.h == 0 || !in_x || !in_y {
        return Err(MetricError::RegionOutOfBounds);
    }
    let mut hist = [0u64; 256];
    for y in region.y..region.y + region.h {
        for x in region.x..region.x + region.w {
            let i = (y as usize * img.width as usize + x as usize) * 3;
            let l = 0.299 * img.data[i] as f32 + 0.587 * img.data[i + 1] as f32 + 0.114 * img.data[i + 2] as f32;
            hist[l.round().clamp(0.0, 255.0) as usize] += 1;
        }
    }
    let total: u64 = hist.iter().sum();
    let sum_all: f64 = hist.iter().enumerate().map(|(i, c)| i as f64 * *c as f64).sum();
    let (mut w0, mut sum0, mut best, mut best_t) = (0u64, 0f64, -1f64, 0u8);
    for t in 0..256usize {
        w0 += hist[t];
        if w0 == 0 {
            continue;
        }
        let w1 = total - w0;
        if w1 == 0 {
            break;
        }
        sum0 += t as f64 * hist[t] as f64;
        let (m0, m1) = (sum0 / w0 as f64, (sum_all - sum0) / w1 as f64);
        let between = w0 as f64 * w1 as f64 * (m0 - m1) * (m0 - m1);
        if between > best {
            best = between;
            best_t = (t + 1).min(255) as u8;
        }
    }
    Ok(best_t)
}

impl Mask {
    /// Same mask with every pixel outside `region` cleared.
    pub fn restrict(&self, region: Region) -> Mask {
        let mut bits = self.bits.clone();
        for y in 0..self.height {
            for x in 0..self.width {
                let inside = x >= region.x && x < region.x.saturating_add(region.w) && y >= region.y && y < region.y.saturating_add(region.h);
                if !inside {
                    bits[(y * self.width + x) as usize] = false;
                }
            }
        }
        Mask { width: self.width, height: self.height, bits }
    }

    /// Shrinks by an integer factor; a block is set when at least half of its pixels are.
    pub fn downsample(&self, factor: u32) -> Mask {
        let f = factor.max(1) as usize;
        let (nw, nh) = (self.width as usize / f, self.height as usize / f);
        let mut bits = vec![false; nw * nh];
        for y in 0..nh {
            for x in 0..nw {
                let mut c = 0;
                for dy in 0..f {
                    for dx in 0..f {
                        c += self.bits[(y * f + dy) * self.width as usize + x * f + dx] as usize;
                    }
                }
                bits[y * nw + x] = c * 2 >= f * f;
            }
        }
        Mask { width: nw as u32, height: nh as u32, bits }
    }
}

/// Intersection over union. Different sizes are an error; two empty masks score 0.0.
pub fn iou(a: &Mask, b: &Mask) -> Result<f64, MetricError> {
    if (a.width, a.height) != (b.width, b.height) {
        return Err(MetricError::SizeMismatch { a: (a.width, a.height), b: (b.width, b.height) });
    }
    let (mut inter, mut union) = (0usize, 0usize);
    for (x, y) in a.bits.iter().zip(&b.bits) {
        inter += (*x && *y) as usize;
        union += (*x || *y) as usize;
    }
    Ok(if union == 0 { 0.0 } else { inter as f64 / union as f64 })
}

/// A mask turned into a 0..1 field by `passes` box blurs of the given radius. Blurring makes the overlap
/// score change smoothly with small shifts, which a thin silhouette needs for coordinate descent.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub width: u32,
    pub height: u32,
    pub values: Vec<f32>,
}

pub fn blur(m: &Mask, radius: u32) -> Field {
    let (w, h) = (m.width as usize, m.height as usize);
    let mut cur: Vec<f32> = m.bits.iter().map(|b| *b as u8 as f32).collect();
    if radius > 0 {
        let r = radius as usize;
        for _ in 0..2 {
            let mut tmp = vec![0f32; w * h];
            for y in 0..h {
                let row = &cur[y * w..(y + 1) * w];
                let mut acc: f32 = row[..r.min(w - 1) + 1].iter().sum();
                for x in 0..w {
                    let (lo, hi) = (x.saturating_sub(r), (x + r).min(w - 1));
                    tmp[y * w + x] = acc / (hi - lo + 1) as f32;
                    if x + r + 1 < w {
                        acc += row[x + r + 1];
                    }
                    if x >= r {
                        acc -= row[x - r];
                    }
                }
            }
            let mut out = vec![0f32; w * h];
            for x in 0..w {
                let mut acc: f32 = (0..=r.min(h - 1)).map(|y| tmp[y * w + x]).sum();
                for y in 0..h {
                    let (lo, hi) = (y.saturating_sub(r), (y + r).min(h - 1));
                    out[y * w + x] = acc / (hi - lo + 1) as f32;
                    if y + r + 1 < h {
                        acc += tmp[(y + r + 1) * w + x];
                    }
                    if y >= r {
                        acc -= tmp[(y - r) * w + x];
                    }
                }
            }
            cur = out;
        }
    }
    Field { width: m.width, height: m.height, values: cur }
}

/// Sum of minima over sum of maxima. Equals `iou` for unblurred masks.
pub fn soft_iou(a: &Field, b: &Field) -> Result<f64, MetricError> {
    if (a.width, a.height) != (b.width, b.height) {
        return Err(MetricError::SizeMismatch { a: (a.width, a.height), b: (b.width, b.height) });
    }
    let (mut mn, mut mx) = (0f64, 0f64);
    for (x, y) in a.values.iter().zip(&b.values) {
        mn += x.min(*y) as f64;
        mx += x.max(*y) as f64;
    }
    Ok(if mx == 0.0 { 0.0 } else { mn / mx })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<[[f32; 2]; 3]> {
        vec![[[x0, y0], [x1, y0], [x1, y1]], [[x0, y0], [x1, y1], [x0, y1]]]
    }

    #[test]
    fn rasterize_unit_square_covers_expected_pixels() {
        let m = rasterize(&square(0.0, 0.0, 4.0, 4.0), 8, 8);
        assert_eq!(m.count(), 16);
        assert!(m.bits[0] && m.bits[3 * 8 + 3] && !m.bits[4] && !m.bits[4 * 8]);
    }
    #[test]
    fn rasterize_ignores_zero_area() {
        let m = rasterize(&[[[0.0, 0.0], [4.0, 4.0], [2.0, 2.0]]], 8, 8);
        assert_eq!(m.count(), 0);
    }
    #[test]
    fn either_winding_covers_the_same_pixels() {
        let a = rasterize(&[[[1.0, 1.0], [7.0, 2.0], [3.0, 6.5]]], 8, 8);
        let b = rasterize(&[[[1.0, 1.0], [3.0, 6.5], [7.0, 2.0]]], 8, 8);
        assert!(a.count() > 10);
        assert_eq!(a, b);
    }
    #[test]
    fn triangle_partly_outside_is_clipped_not_wrapped() {
        // x + y <= 50 covers the whole 8x8 mask; the triangle extends far outside it on every side.
        let m = rasterize(&[[[-50.0, -50.0], [100.0, -50.0], [-50.0, 100.0]]], 8, 8);
        assert_eq!(m.count(), 64);
        // a triangle that only touches the far side of the mask draws nothing inside it
        let none = rasterize(&[[[-50.0, -50.0], [50.0, -50.0], [-50.0, 50.0]]], 8, 8);
        assert_eq!(none.count(), 0);
    }
    #[test]
    fn iou_identical_is_one() {
        let m = rasterize(&square(0.0, 0.0, 4.0, 4.0), 8, 8);
        assert!((iou(&m, &m).unwrap() - 1.0).abs() < 1e-12);
    }
    #[test]
    fn iou_disjoint_is_zero_and_half_overlap_is_a_third() {
        let a = rasterize(&square(0.0, 0.0, 4.0, 4.0), 8, 8);
        let b = rasterize(&square(4.0, 4.0, 8.0, 8.0), 8, 8);
        assert_eq!(iou(&a, &b).unwrap(), 0.0);
        let c = rasterize(&square(2.0, 0.0, 6.0, 4.0), 8, 8); // overlap 2x4=8, union 24
        assert!((iou(&a, &c).unwrap() - 8.0 / 24.0).abs() < 1e-12);
    }
    #[test]
    fn iou_size_mismatch_is_error() {
        let a = rasterize(&[], 8, 8);
        let b = rasterize(&[], 8, 9);
        assert_eq!(iou(&a, &b).unwrap_err(), MetricError::SizeMismatch { a: (8, 8), b: (8, 9) });
    }
    #[test]
    fn both_empty_scores_zero() {
        let a = rasterize(&[], 8, 8);
        assert_eq!(iou(&a, &a).unwrap(), 0.0);
    }
    #[test]
    fn mask_from_luma_selects_bright_pixels_in_region_only() {
        let (w, h) = (4u32, 2u32);
        let mut data = vec![0u8; (w * h * 3) as usize];
        for px in [0usize, 1, 5] {
            data[px * 3..px * 3 + 3].copy_from_slice(&[200, 200, 200]);
        }
        let img = Rgb8Image { width: w, height: h, data };
        let m = Mask::from_luma_threshold(&img, Region { x: 0, y: 0, w: 2, h: 2 }, 128).unwrap();
        assert_eq!(m.bits, vec![true, true, false, false, false, true, false, false]);
        assert_eq!(
            Mask::from_luma_threshold(&img, Region { x: 3, y: 0, w: 3, h: 1 }, 128).unwrap_err(),
            MetricError::RegionOutOfBounds
        );
    }

    #[test]
    fn soft_iou_equals_iou_without_blur_and_is_smoother_with_it() {
        let a = rasterize(&square(10.0, 10.0, 14.0, 40.0), 64, 64);
        let b = rasterize(&square(13.0, 10.0, 17.0, 40.0), 64, 64); // thin bar shifted by 3 px
        let hard = iou(&a, &b).unwrap();
        assert!((soft_iou(&blur(&a, 0), &blur(&b, 0)).unwrap() - hard).abs() < 1e-9);
        assert!(soft_iou(&blur(&a, 4), &blur(&b, 4)).unwrap() > hard + 0.2);
        assert!((soft_iou(&blur(&a, 4), &blur(&a, 4)).unwrap() - 1.0).abs() < 1e-9);
    }
    #[test]
    fn blur_keeps_total_mass_away_from_edges() {
        let a = rasterize(&square(24.0, 24.0, 40.0, 40.0), 64, 64);
        let f = blur(&a, 3);
        let before = a.count() as f32;
        let after: f32 = f.values.iter().sum();
        assert!((before - after).abs() / before < 0.02, "{before} {after}");
    }
    #[test]
    fn soft_iou_size_mismatch_is_error() {
        let a = blur(&rasterize(&[], 8, 8), 1);
        let b = blur(&rasterize(&[], 8, 9), 1);
        assert!(soft_iou(&a, &b).is_err());
    }

    #[test]
    fn otsu_splits_a_two_level_image() {
        let (w, h) = (8u32, 8u32);
        let mut data = vec![20u8; (w * h * 3) as usize];
        for px in 0..32usize {
            data[px * 3..px * 3 + 3].copy_from_slice(&[220, 220, 220]);
        }
        let img = Rgb8Image { width: w, height: h, data };
        let t = otsu_threshold(&img, Region { x: 0, y: 0, w, h }).unwrap();
        assert!(t > 20 && t <= 220, "{t}");
        assert_eq!(Mask::from_luma_threshold(&img, Region { x: 0, y: 0, w, h }, t).unwrap().count(), 32);
        assert!(otsu_threshold(&img, Region { x: 5, y: 0, w: 9, h: 1 }).is_err());
    }
    #[test]
    fn downsample_uses_majority() {
        let m = rasterize(&square(0.0, 0.0, 4.0, 4.0), 8, 8).downsample(2);
        assert_eq!((m.width, m.height), (4, 4));
        assert_eq!(m.count(), 4);
        assert!(m.bits[0] && m.bits[5] && !m.bits[2]);
    }

    #[test]
    fn restrict_clears_pixels_outside_the_region() {
        let m = rasterize(&square(0.0, 0.0, 8.0, 8.0), 8, 8);
        let r = m.restrict(Region { x: 2, y: 2, w: 3, h: 4 });
        assert_eq!(r.count(), 12);
        assert!(r.bits[2 * 8 + 2] && !r.bits[1 * 8 + 2] && !r.bits[2 * 8 + 5]);
    }
}
