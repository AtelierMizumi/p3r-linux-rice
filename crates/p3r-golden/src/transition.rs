//! `p3r-golden transition-frames`: how many frames a screen change takes, measured from footage.
use crate::{Region, Rgb8Image};

/// Mean absolute difference (0..255, over the RGB channels of `region`) of every frame to the last one.
pub fn transition_curve(frames: &[(u32, Rgb8Image)], region: Region) -> Result<Vec<(u32, f64)>, String> {
    let last = &frames.last().ok_or("no frames")?.1;
    let (w, h) = (last.width, last.height);
    let fits = |o: u32, len: u32, max: u32| o.checked_add(len).is_some_and(|end| end <= max);
    if region.w == 0 || region.h == 0 || !fits(region.x, region.w, w) || !fits(region.y, region.h, h) {
        return Err(format!("region {region:?} is outside the {w}x{h} frames"));
    }
    let mut out = Vec::with_capacity(frames.len());
    for (n, f) in frames {
        if (f.width, f.height) != (w, h) {
            return Err(format!("frame {n} is {}x{}, the last frame {w}x{h}", f.width, f.height));
        }
        let mut sum = 0u64;
        for y in region.y..region.y + region.h {
            let row = ((y * w + region.x) * 3) as usize;
            let len = (region.w * 3) as usize;
            sum += f.data[row..row + len].iter().zip(&last.data[row..row + len]).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>();
        }
        out.push((*n, sum as f64 / (region.w * region.h * 3) as f64));
    }
    Ok(out)
}

/// First frame from which the curve stays at or under `fraction` of its first value for `hold` frames in a row
/// (and the curve has `hold` frames left). `None` when it never does. `fraction` and `hold` are chosen constants.
pub fn settle(curve: &[(u32, f64)], fraction: f64, hold: usize) -> Option<u32> {
    if hold == 0 {
        return None;
    }
    let first = curve.first()?.1;
    let limit = first * fraction;
    (0..curve.len().saturating_sub(hold - 1)).find(|&i| curve[i..i + hold].iter().all(|(_, v)| *v <= limit)).map(|i| curve[i].0)
}

/// First frame whose value drops below `fraction` of the first value: where the change starts.
pub fn departure(curve: &[(u32, f64)], fraction: f64) -> Option<u32> {
    let first = curve.first()?.1;
    if first <= 0.0 {
        return None;
    }
    curve.iter().find(|(_, v)| *v < first * fraction).map(|(n, _)| *n)
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionReport {
    pub departure_frame: Option<u32>,
    pub settle_frame: Option<u32>,
    pub curve: Vec<(u32, f64)>,
}

pub fn run(frames_dir: &str, from: u32, to: u32, region: Region, fraction: f64, hold: usize) -> Result<serde_json::Value, String> {
    if to <= from || hold == 0 {
        return Err("need to > from and hold >= 1".into());
    }
    let mut frames = Vec::new();
    for n in from..=to {
        let path = format!("{frames_dir}/{n:06}.png");
        frames.push((n, Rgb8Image::from_png(&std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?).map_err(|e| e.to_string())?));
    }
    let curve = transition_curve(&frames, region)?;
    let report = TransitionReport { departure_frame: departure(&curve, 0.9), settle_frame: settle(&curve, fraction, hold), curve };
    Ok(serde_json::json!({
        "from": from, "to": to, "region": [region.x, region.y, region.w, region.h],
        "settleFraction": fraction, "settleHold": hold, "departureFraction": 0.9,
        "departureFrame": report.departure_frame, "settleFrame": report.settle_frame,
        "openingFrames": report.departure_frame.zip(report.settle_frame).map(|(a, b)| b - a),
        "curve": report.curve,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(v: u8) -> Rgb8Image {
        Rgb8Image { width: 8, height: 8, data: vec![v; 8 * 8 * 3] }
    }
    const ALL: Region = Region { x: 0, y: 0, w: 8, h: 8 };

    #[test]
    fn the_curve_is_the_mean_absolute_difference_to_the_last_frame() {
        let frames = vec![(10, flat(90)), (11, flat(95)), (12, flat(100))];
        let c = transition_curve(&frames, ALL).unwrap();
        assert_eq!(c, vec![(10, 10.0), (11, 5.0), (12, 0.0)]);
    }
    #[test]
    fn a_linear_ramp_that_ends_at_frame_28_settles_there() {
        let curve: Vec<(u32, f64)> = (0..60).map(|k| (100 + k, (100.0 * (1.0 - k as f64 / 28.0)).max(0.0))).collect();
        assert_eq!(settle(&curve, 0.02, 10), Some(128));
    }
    #[test]
    fn a_curve_that_never_stays_low_does_not_settle() {
        let curve: Vec<(u32, f64)> = (0..60).map(|k| (k, if k % 2 == 0 { 50.0 } else { 0.0 })).collect();
        assert_eq!(settle(&curve, 0.02, 10), None);
        let rising: Vec<(u32, f64)> = (0..60).map(|k| (k, 1.0 + k as f64)).collect();
        assert_eq!(settle(&rising, 0.02, 10), None);
    }
    #[test]
    fn a_flat_zero_curve_settles_at_its_first_frame_and_a_short_one_not_at_all() {
        let zero: Vec<(u32, f64)> = (0..30).map(|k| (k + 5, 0.0)).collect();
        assert_eq!(settle(&zero, 0.02, 10), Some(5));
        assert_eq!(settle(&zero[..9], 0.02, 10), None);
    }
    #[test]
    fn the_departure_is_the_first_frame_that_drops_below_the_start_fraction() {
        let curve = vec![(1, 100.0), (2, 99.0), (3, 80.0), (4, 10.0), (5, 0.0)];
        assert_eq!(departure(&curve, 0.9), Some(3));
        assert_eq!(departure(&[(1, 0.0), (2, 0.0)], 0.9), None);
    }
    #[test]
    fn a_region_whose_end_overflows_is_an_error_not_a_wrapped_value() {
        assert!(transition_curve(&[(0, flat(1)), (1, flat(2))], Region { x: u32::MAX - 5, y: 0, w: 10, h: 4 }).is_err());
        assert!(transition_curve(&[(0, flat(1)), (1, flat(2))], Region { x: 0, y: u32::MAX, w: 4, h: 4 }).is_err());
    }
    #[test]
    fn settle_with_a_zero_hold_is_none_not_a_panic() {
        assert_eq!(settle(&[(0, 1.0), (1, 0.0)], 0.02, 0), None);
    }
    #[test]
    fn frames_of_different_sizes_or_a_region_outside_are_errors() {
        let mut small = flat(1);
        small.width = 4;
        small.data.truncate(4 * 8 * 3);
        assert!(transition_curve(&[(0, flat(1)), (1, small)], ALL).is_err());
        assert!(transition_curve(&[(0, flat(1)), (1, flat(2))], Region { x: 4, y: 4, w: 8, h: 8 }).is_err());
        assert!(transition_curve(&[], ALL).is_err());
    }
}
