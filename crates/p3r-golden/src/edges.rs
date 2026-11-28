//! Colour-independent evidence for camera fitting: how much footage edge strength lies under the
//! boundary of a rendered silhouette.
use crate::{Region, Rgb8Image};


/// Gradient value (0..255) from which a footage pixel counts as an edge. Chosen constant, not a measurement.
pub const EDGE_MIN: u8 = 40;
/// Distances beyond this many pixels count as this many, so a stray edge or a missing one costs a bounded amount.
pub const CAP_PX: f32 = 30.0;
/// Fewest boundary pixels inside the region for a score to exist: a speck sitting on any edge would
/// otherwise score about 1. Chosen constant, not a measurement.
pub const MIN_BOUNDARY: u64 = 40;

/// Distance (pixels) from every pixel to the nearest footage edge pixel inside a region. It depends only on
/// the footage frame and the region, so it is computed once per frame and reused for every render.
pub struct EdgeField {
    width: u32,
    height: u32,
    region: Region,
    dist: Vec<f32>,
}

impl EdgeField {
    /// `None` when the region holds no pixel with gradient >= `EDGE_MIN`.
    pub fn new(footage_grad: &Rgb8Image, region: Region) -> Option<EdgeField> {
        let (w, h) = (footage_grad.width as i64, footage_grad.height as i64);
        let in_region = |x: i64, y: i64| x >= region.x as i64 && y >= region.y as i64 && x < (region.x + region.w) as i64 && y < (region.y + region.h) as i64;
        // Distance transform of the edge map (two-pass chamfer, 1 and sqrt 2).
        let mut d = vec![f32::INFINITY; (w * h) as usize];
        let mut any_edge = false;
        for y in 0..h {
            for x in 0..w {
                if in_region(x, y) && footage_grad.data[((y * w + x) * 3) as usize] >= EDGE_MIN {
                    d[(y * w + x) as usize] = 0.0;
                    any_edge = true;
                }
            }
        }
        if !any_edge {
            return None;
        }
        let step = |d: &mut Vec<f32>, x: i64, y: i64, nbrs: &[(i64, i64, f32)]| {
            let mut v = d[(y * w + x) as usize];
            for (dx, dy, c) in nbrs {
                let (nx, ny) = (x + dx, y + dy);
                if nx >= 0 && ny >= 0 && nx < w && ny < h {
                    v = v.min(d[(ny * w + nx) as usize] + c);
                }
            }
            d[(y * w + x) as usize] = v;
        };
        let r2 = std::f32::consts::SQRT_2;
        for y in 0..h {
            for x in 0..w {
                step(&mut d, x, y, &[(-1, 0, 1.0), (0, -1, 1.0), (-1, -1, r2), (1, -1, r2)]);
            }
        }
        for y in (0..h).rev() {
            for x in (0..w).rev() {
                step(&mut d, x, y, &[(1, 0, 1.0), (0, 1, 1.0), (1, 1, r2), (-1, 1, r2)]);
            }
        }
        Some(EdgeField { width: footage_grad.width, height: footage_grad.height, region, dist: d })
    }

    /// Chamfer score of a rendered silhouette against these footage edges: for each boundary pixel of
    /// `coverage` inside the region, the distance to the nearest edge pixel, capped at `CAP_PX`; the score is
    /// `1 - mean / CAP_PX` (1 = every boundary pixel sits on an edge). `None` when the size disagrees or
    /// fewer than `MIN_BOUNDARY` boundary pixels lie in the region: a render that does not reach the region
    /// has no evidence to offer, so it must not score 0 or high.
    pub fn score(&self, coverage: &[bool]) -> Option<f64> {
        let (w, h) = (self.width as i64, self.height as i64);
        if coverage.len() != (w * h) as usize {
            return None;
        }
        let region = self.region;
        let in_region = |x: i64, y: i64| x >= region.x as i64 && y >= region.y as i64 && x < (region.x + region.w) as i64 && y < (region.y + region.h) as i64;
        let cov = |x: i64, y: i64| coverage[(y * w + x) as usize];
        let (mut sum, mut n) = (0.0f64, 0u64);
        for y in 0..h {
            for x in 0..w {
                if !cov(x, y) || !in_region(x, y) {
                    continue;
                }
                let boundary = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| {
                    let (nx, ny) = (x + dx, y + dy);
                    nx >= 0 && ny >= 0 && nx < w && ny < h && !cov(nx, ny)
                });
                if boundary {
                    sum += self.dist[(y * w + x) as usize].min(CAP_PX) as f64;
                    n += 1;
                }
            }
        }
        if n < MIN_BOUNDARY {
            return None;
        }
        Some(1.0 - sum / n as f64 / CAP_PX as f64)
    }
}

/// One-shot form of `EdgeField::new(..)?.score(..)`; `None` also when sizes disagree or the region has no edge.
pub fn edge_chamfer(coverage: &[bool], width: u32, height: u32, footage_grad: &Rgb8Image, region: Region) -> Option<f64> {
    if (footage_grad.width, footage_grad.height) != (width, height) {
        return None;
    }
    EdgeField::new(footage_grad, region)?.score(coverage)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::makoto::gradient_image;

    const N: u32 = 100;

    fn rect_cov(x0: u32, y0: u32, x1: u32, y1: u32) -> Vec<bool> {
        (0..N * N).map(|i| { let (x, y) = (i % N, i / N); x >= x0 && x < x1 && y >= y0 && y < y1 }).collect()
    }
    fn footage(rect: (u32, u32, u32, u32), bar: bool) -> Rgb8Image {
        let mut data = vec![0u8; (N * N * 3) as usize];
        for y in 0..N {
            for x in 0..N {
                let inside = x >= rect.0 && x < rect.2 && y >= rect.1 && y < rect.3;
                let in_bar = bar && (5..8).contains(&x);
                if inside || in_bar {
                    data[((y * N + x) * 3) as usize..][..3].copy_from_slice(&[255, 255, 255]);
                }
            }
        }
        gradient_image(&Rgb8Image { width: N, height: N, data })
    }
    const ALL: Region = Region { x: 0, y: 0, w: N, h: N };

    #[test]
    fn aligned_boundary_scores_near_one() {
        let s = edge_chamfer(&rect_cov(30, 30, 70, 70), N, N, &footage((30, 30, 70, 70), false), ALL).unwrap();
        assert!(s > 0.9, "{s}");
    }
    #[test]
    fn score_falls_with_the_offset_up_to_the_cap() {
        let f = footage((30, 30, 70, 70), false);
        let at = |d: u32| edge_chamfer(&rect_cov(30 + d, 30 + d, 70 + d, 70 + d), N, N, &f, ALL).unwrap();
        let (s0, s5, s10) = (at(0), at(5), at(10));
        assert!(s0 > s5 && s5 > s10, "{s0} {s5} {s10}");
    }
    #[test]
    fn ui_edges_beyond_the_cap_do_not_change_a_misaligned_score() {
        // Coverage 15 px off the footage rectangle; a bright bar 37 px from the coverage boundary (> CAP_PX)
        // must not move the score, while a bar 5 px from it must (so the test can fail).
        let cov = rect_cov(45, 45, 85, 85);
        let plain = edge_chamfer(&cov, N, N, &footage((30, 30, 70, 70), false), ALL).unwrap();
        let far = edge_chamfer(&cov, N, N, &footage((30, 30, 70, 70), true), ALL).unwrap();
        assert!((plain - far).abs() < 0.01, "far bar moved the score: {plain} vs {far}");
        let mut near = footage((30, 30, 70, 70), false);
        for y in 0..N {
            for c in 0..3 {
                near.data[((y * N + 40) * 3 + c) as usize] = 255;
            }
        }
        let with_near = edge_chamfer(&cov, N, N, &near, ALL).unwrap();
        assert!(with_near > plain + 0.02, "near bar should raise the score: {plain} vs {with_near}");
    }
    #[test]
    fn a_tiny_silhouette_has_no_evidence() {
        // A 3x3 blob sitting on a footage edge would otherwise score ~1.
        let f = footage((30, 30, 70, 70), false);
        assert_eq!(edge_chamfer(&rect_cov(29, 40, 32, 43), N, N, &f, ALL), None);
    }
    #[test]
    fn no_evidence_is_no_result() {
        let f = footage((30, 30, 70, 70), false);
        assert_eq!(edge_chamfer(&rect_cov(0, 0, 0, 0), N, N, &f, ALL), None, "empty coverage");
        let far = Region { x: 0, y: 0, w: 10, h: 10 };
        assert_eq!(edge_chamfer(&rect_cov(30, 30, 70, 70), N, N, &f, far), None, "boundary outside region");
        let flat = gradient_image(&Rgb8Image { width: N, height: N, data: vec![0; (N * N * 3) as usize] });
        assert_eq!(edge_chamfer(&rect_cov(30, 30, 70, 70), N, N, &flat, ALL), None, "no edges in the region");
    }
    #[test]
    fn mismatched_sizes_are_no_result() {
        let f = footage((30, 30, 70, 70), false);
        assert_eq!(edge_chamfer(&vec![true; 10], N, N, &f, ALL), None);
    }
    #[test]
    fn a_reused_field_scores_exactly_like_the_one_shot_form() {
        let f = footage((30, 30, 70, 70), true);
        let field = EdgeField::new(&f, ALL).unwrap();
        for d in [0u32, 3, 9, 20] {
            let cov = rect_cov(30 + d, 30 + d, 70 + d, 70 + d);
            assert_eq!(field.score(&cov), edge_chamfer(&cov, N, N, &f, ALL), "offset {d}");
        }
    }
}
