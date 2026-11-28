use crate::image::{Region, Rgb8Image};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MetricError {
    #[error("images differ in size: {a:?} vs {b:?}")]
    SizeMismatch { a: (u32, u32), b: (u32, u32) },
    #[error("region is outside the image or smaller than the 11x11 window")]
    RegionOutOfBounds,
}

/// Mean SSIM on BT.601 luma, 11x11 Gaussian window (sigma 1.5), K1=0.01, K2=0.03, L=255,
/// over every window that lies entirely inside the image, or entirely inside `region` if given.
/// A region smaller than 11x11 is `RegionOutOfBounds`.
pub fn ssim(a: &Rgb8Image, b: &Rgb8Image, region: Option<Region>) -> Result<f64, MetricError> {
    if (a.width, a.height) != (b.width, b.height) {
        return Err(MetricError::SizeMismatch { a: (a.width, a.height), b: (b.width, b.height) });
    }
    const W: usize = 11;
    const HALF: u32 = 5;
    let (w, h) = (a.width, a.height);
    let r = region.unwrap_or(Region { x: 0, y: 0, w, h });
    if r.w == 0 || r.h == 0 || r.x.checked_add(r.w).is_none_or(|e| e > w) || r.y.checked_add(r.h).is_none_or(|e| e > h) {
        return Err(MetricError::RegionOutOfBounds);
    }
    // Every 11x11 window must lie entirely inside the region (and so inside the image): a region
    // narrower than the window cannot be scored, and is an error rather than a silently smaller area.
    if r.w < W as u32 || r.h < W as u32 {
        return Err(MetricError::RegionOutOfBounds);
    }
    let (cx0, cx1) = (r.x + HALF, r.x + r.w - HALF);
    let (cy0, cy1) = (r.y + HALF, r.y + r.h - HALF);

    let luma = |img: &Rgb8Image| -> Vec<f64> {
        img.data.chunks_exact(3).map(|p| 0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64).collect()
    };
    let (la, lb) = (luma(a), luma(b));
    let mut k = [0f64; W];
    for (i, v) in k.iter_mut().enumerate() {
        let d = i as f64 - 5.0;
        *v = (-(d * d) / (2.0 * 1.5 * 1.5)).exp();
    }
    let sum: f64 = k.iter().sum();
    k.iter_mut().for_each(|v| *v /= sum);

    // Separable valid-mode filter of one plane, evaluated only where needed.
    let (wu, hu) = (w as usize, h as usize);
    let filt = |plane: &[f64]| -> Vec<f64> {
        let mut tmp = vec![0f64; wu * hu];
        for y in 0..hu {
            for x in 5..wu - 5 {
                tmp[y * wu + x] = (0..W).map(|i| k[i] * plane[y * wu + x + i - 5]).sum();
            }
        }
        let mut out = vec![0f64; wu * hu];
        for y in 5..hu - 5 {
            for x in 5..wu - 5 {
                out[y * wu + x] = (0..W).map(|i| k[i] * tmp[(y + i - 5) * wu + x]).sum();
            }
        }
        out
    };
    let mu_a = filt(&la);
    let mu_b = filt(&lb);
    let aa: Vec<f64> = la.iter().map(|v| v * v).collect();
    let bb: Vec<f64> = lb.iter().map(|v| v * v).collect();
    let ab: Vec<f64> = la.iter().zip(&lb).map(|(x, y)| x * y).collect();
    let (saa, sbb, sab) = (filt(&aa), filt(&bb), filt(&ab));

    let (c1, c2) = ((0.01f64 * 255.0).powi(2), (0.03f64 * 255.0).powi(2));
    let mut total = 0.0;
    let mut n = 0u64;
    for y in cy0 as usize..cy1 as usize {
        for x in cx0 as usize..cx1 as usize {
            let i = y * wu + x;
            let (ma, mb) = (mu_a[i], mu_b[i]);
            let (va, vb, cov) = (saa[i] - ma * ma, sbb[i] - mb * mb, sab[i] - ma * mb);
            total += ((2.0 * ma * mb + c1) * (2.0 * cov + c2)) / ((ma * ma + mb * mb + c1) * (va + vb + c2));
            n += 1;
        }
    }
    Ok(total / n as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(w: u32, h: u32, seed: u32) -> Rgb8Image {
        let mut s = seed;
        let data = (0..w * h * 3)
            .map(|_| {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                (s >> 24) as u8
            })
            .collect();
        Rgb8Image { width: w, height: h, data }
    }

    #[test]
    fn identical_images_score_one() {
        let a = noise(64, 64, 1);
        assert!((ssim(&a, &a, None).unwrap() - 1.0).abs() < 1e-9);
    }
    #[test]
    fn inverted_image_scores_low() {
        let a = noise(64, 64, 2);
        let b = Rgb8Image { data: a.data.iter().map(|v| 255 - v).collect(), ..a.clone() };
        assert!(ssim(&a, &b, None).unwrap() < 0.1);
    }
    #[test]
    fn constant_shift_scores_below_one_above_zero() {
        let a = noise(64, 64, 3);
        let b = Rgb8Image { data: a.data.iter().map(|v| v.saturating_add(10).min(245)).collect(), ..a.clone() };
        let s = ssim(&a, &b, None).unwrap();
        assert!(s < 1.0 && s > 0.0, "{s}");
    }
    #[test]
    fn size_mismatch_is_error() {
        assert_eq!(
            ssim(&noise(32, 32, 1), &noise(32, 33, 1), None).unwrap_err(),
            MetricError::SizeMismatch { a: (32, 32), b: (32, 33) }
        );
    }
    #[test]
    fn region_out_of_bounds_is_error() {
        let a = noise(64, 64, 1);
        assert_eq!(ssim(&a, &a, Some(Region { x: 60, y: 0, w: 10, h: 20 })).unwrap_err(), MetricError::RegionOutOfBounds);
    }
    #[test]
    fn region_scores_only_the_region() {
        let a = noise(64, 64, 4);
        let mut b = a.clone();
        for y in 0..64usize {
            for x in 0..20usize {
                for c in 0..3 {
                    b.data[(y * 64 + x) * 3 + c] = 255 - b.data[(y * 64 + x) * 3 + c];
                }
            }
        }
        let r = Region { x: 32, y: 0, w: 32, h: 64 };
        assert!((ssim(&a, &b, Some(r)).unwrap() - 1.0).abs() < 1e-9);
        assert!(ssim(&a, &b, None).unwrap() < 0.99);
    }

    fn lcg(seed: u32, n: usize) -> Vec<u8> {
        let mut s = seed;
        (0..n)
            .map(|_| {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                (s >> 24) as u8
            })
            .collect()
    }

    /// Reference value from scikit-image (`structural_similarity`, gaussian_weights, sigma 1.5,
    /// use_sample_covariance=False, data_range 255) on BT.601 luma of the same deterministic pair.
    #[test]
    fn matches_scikit_image_reference() {
        let (w, h) = (96u32, 72u32);
        let n = (w * h * 3) as usize;
        let a = lcg(11, n);
        let b: Vec<u8> = a
            .iter()
            .zip(lcg(12, n))
            .map(|(&v, r)| ((v / 2) as i32 + 60 + (r % 41) as i32 - 20).clamp(0, 255) as u8)
            .collect();
        let s = ssim(&Rgb8Image { width: w, height: h, data: a }, &Rgb8Image { width: w, height: h, data: b }, None).unwrap();
        assert!((s - 0.786281616).abs() < 1e-6, "{s}");
    }
    #[test]
    fn region_smaller_than_the_window_is_an_error() {
        let a = noise(64, 64, 1);
        assert_eq!(ssim(&a, &a, Some(Region { x: 0, y: 0, w: 6, h: 6 })).unwrap_err(), MetricError::RegionOutOfBounds);
        assert_eq!(ssim(&a, &a, Some(Region { x: 10, y: 10, w: 40, h: 10 })).unwrap_err(), MetricError::RegionOutOfBounds);
    }
    #[test]
    fn windows_never_read_outside_the_region() {
        let a = noise(64, 64, 5);
        let mut b = a.clone();
        // Differences in columns 27..32, immediately left of the region that starts at x = 32.
        for y in 0..64usize {
            for x in 27..32usize {
                for c in 0..3 {
                    b.data[(y * 64 + x) * 3 + c] = 255 - b.data[(y * 64 + x) * 3 + c];
                }
            }
        }
        let r = Region { x: 32, y: 0, w: 32, h: 64 };
        assert!((ssim(&a, &b, Some(r)).unwrap() - 1.0).abs() < 1e-9);
    }
}
