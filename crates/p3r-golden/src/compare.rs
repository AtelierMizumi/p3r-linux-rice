use crate::image::{ImageError, Region, Rgb8Image};
use crate::ssim::{ssim, MetricError};
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Score { ssim: f64 },
    /// The footage file is not present; this is never a pass.
    Skipped { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CompareError {
    #[error("io: {0}")]
    Io(String),
    #[error(transparent)]
    Image(#[from] ImageError),
    #[error(transparent)]
    Metric(#[from] MetricError),
    #[error("bad region '{0}' (expected x,y,w,h)")]
    BadRegion(String),
}

pub fn parse_region(s: &str) -> Result<Region, CompareError> {
    let bad = || CompareError::BadRegion(s.to_string());
    let v: Vec<u32> = s.split(',').map(|p| p.trim().parse::<u32>().map_err(|_| bad())).collect::<Result<_, _>>()?;
    match v[..] {
        [x, y, w, h] => Ok(Region { x, y, w, h }),
        _ => Err(bad()),
    }
}

pub fn compare_files(render: &Path, footage: &Path, region: Option<Region>) -> Result<Outcome, CompareError> {
    if !footage.exists() {
        return Ok(Outcome::Skipped { reason: format!("footage not found: {}", footage.display()) });
    }
    let load = |p: &Path| -> Result<Rgb8Image, CompareError> {
        let bytes = std::fs::read(p).map_err(|e| CompareError::Io(format!("{}: {e}", p.display())))?;
        Ok(Rgb8Image::from_png(&bytes)?)
    };
    let (a, b) = (load(render)?, load(footage)?);
    Ok(Outcome::Score { ssim: ssim(&a, &b, region)? })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, w: u32, h: u32, seed: u32) -> std::path::PathBuf {
        let mut s = seed;
        let data = (0..w * h * 3)
            .map(|_| {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                (s >> 24) as u8
            })
            .collect();
        let p = dir.join(name);
        std::fs::write(&p, Rgb8Image { width: w, height: h, data }.to_png()).unwrap();
        p
    }

    #[test]
    fn missing_footage_is_skipped_with_reason() {
        let d = tempfile::tempdir().unwrap();
        let a = write(d.path(), "a.png", 32, 32, 1);
        let missing = d.path().join("nope.png");
        match compare_files(&a, &missing, None).unwrap() {
            Outcome::Skipped { reason } => assert!(reason.contains("nope.png"), "{reason}"),
            o => panic!("{o:?}"),
        }
    }
    #[test]
    fn same_file_scores_one() {
        let d = tempfile::tempdir().unwrap();
        let a = write(d.path(), "a.png", 32, 32, 1);
        match compare_files(&a, &a, None).unwrap() {
            Outcome::Score { ssim } => assert!((ssim - 1.0).abs() < 1e-9),
            o => panic!("{o:?}"),
        }
    }
    #[test]
    fn size_mismatch_is_an_error_naming_both_sizes() {
        let d = tempfile::tempdir().unwrap();
        let a = write(d.path(), "a.png", 32, 32, 1);
        let b = write(d.path(), "b.png", 40, 32, 1);
        let msg = compare_files(&a, &b, None).unwrap_err().to_string();
        assert!(msg.contains("32") && msg.contains("40"), "{msg}");
    }
    #[test]
    fn bad_region_text_is_an_error() {
        assert_eq!(parse_region("1,2,3").unwrap_err(), CompareError::BadRegion("1,2,3".into()));
        assert_eq!(parse_region("a,b,c,d").unwrap_err(), CompareError::BadRegion("a,b,c,d".into()));
        assert_eq!(parse_region("1,2,3,4").unwrap(), Region { x: 1, y: 2, w: 3, h: 4 });
    }
}
