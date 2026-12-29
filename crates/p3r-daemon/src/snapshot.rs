//! Desktop snapshot taken with wlr-screencopy, converted to tightly packed RGBA8.
use wayland_client::protocol::{wl_output::Transform, wl_shm::Format};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotImage {
    pub width: u32,
    pub height: u32,
    /// RGBA8, rows top to bottom, `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

#[derive(Debug, thiserror::Error)]
pub enum SnapshotError {
    #[error("compositor offered shm format {0:?}, which this build cannot convert")]
    Format(Format),
    #[error("buffer of {len} bytes is too small for {width}x{height} with stride {stride}")]
    Size { len: usize, width: u32, height: u32, stride: u32 },
    #[error("screencopy failed: {0}")]
    Failed(String),
}

/// Returns `true` if `format` can be converted to RGBA8 by [`convert`].
pub fn is_supported_format(format: Format) -> bool {
    matches!(
        format,
        Format::Argb8888 | Format::Xrgb8888 | Format::Abgr8888 | Format::Xbgr8888
    )
}

/// Converts a screencopy shm buffer. `y_invert` is the frame's flag: rows then arrive bottom to top.
pub fn convert(format: Format, width: u32, height: u32, stride: u32, y_invert: bool, data: &[u8]) -> Result<SnapshotImage, SnapshotError> {
    let (w, h, st) = (width as usize, height as usize, stride as usize);
    if width == 0 || height == 0 || st < w * 4 || data.len() < st * (h - 1) + w * 4 {
        return Err(SnapshotError::Size { len: data.len(), width, height, stride });
    }
    // Little-endian memory order of the 32-bit word: Argb8888 is B,G,R,A; Abgr8888 is R,G,B,A.
    let (ri, gi, bi, ai) = match format {
        Format::Argb8888 | Format::Xrgb8888 => (2, 1, 0, 3),
        Format::Abgr8888 | Format::Xbgr8888 => (0, 1, 2, 3),
        other => return Err(SnapshotError::Format(other)),
    };
    let opaque = matches!(format, Format::Xrgb8888 | Format::Xbgr8888);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for row in 0..h {
        let src_row = if y_invert { h - 1 - row } else { row };
        let line = &data[src_row * st..src_row * st + w * 4];
        for px in line.chunks_exact(4) {
            rgba.extend_from_slice(&[px[ri], px[gi], px[bi], if opaque { 255 } else { px[ai] }]);
        }
    }
    Ok(SnapshotImage { width, height, rgba })
}

/// Screencopy returns the output in its physical orientation. `wl_output.transform` says how the compositor
/// turns upright (logical) content into that orientation, so the upright image is its inverse applied to the
/// capture. (A nested niri reports Flipped180 and its capture arrives mirrored top to bottom.)
pub fn to_logical(img: &SnapshotImage, transform: Transform) -> Result<SnapshotImage, SnapshotError> {
    let (w, h) = (img.width as usize, img.height as usize);
    let px = |x: usize, y: usize| -> [u8; 4] {
        let i = (y * w + x) * 4;
        [img.rgba[i], img.rgba[i + 1], img.rgba[i + 2], img.rgba[i + 3]]
    };
    // Logical size and, for each logical pixel, the physical pixel it came from.
    let (lw, lh, src): (usize, usize, Box<dyn Fn(usize, usize) -> (usize, usize)>) = match transform {
        Transform::Normal => (w, h, Box::new(|x, y| (x, y))),
        // physical = logical rotated 90 deg counter-clockwise (wl_output), so logical is that rotation undone.
        Transform::_90 => (h, w, Box::new(move |x, y| (y, h - 1 - x))),
        Transform::_180 => (w, h, Box::new(move |x, y| (w - 1 - x, h - 1 - y))),
        Transform::_270 => (h, w, Box::new(move |x, y| (w - 1 - y, x))),
        // Flipped* = mirror left-right first, then rotate.
        Transform::Flipped => (w, h, Box::new(move |x, y| (w - 1 - x, y))),
        Transform::Flipped90 => (h, w, Box::new(move |x, y| (y, x))),
        Transform::Flipped180 => (w, h, Box::new(move |x, y| (x, h - 1 - y))),
        Transform::Flipped270 => (h, w, Box::new(move |x, y| (w - 1 - y, h - 1 - x))),
        other => return Err(SnapshotError::Failed(format!("unknown output transform {other:?}"))),
    };
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..lh {
        for x in 0..lw {
            let (sx, sy) = src(x, y);
            rgba.extend_from_slice(&px(sx, sy));
        }
    }
    Ok(SnapshotImage { width: lw as u32, height: lh as u32, rgba })
}

/// [`to_logical`], but an upright capture (every screen that is not turned) is handed on as it is.
pub fn into_logical(img: SnapshotImage, transform: Transform) -> Result<SnapshotImage, SnapshotError> {
    if transform == Transform::Normal {
        return Ok(img);
    }
    to_logical(&img, transform)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2 wide, 3 tall; pixel value = 10 * y + x so every position is distinct.
    fn grid() -> SnapshotImage {
        let mut rgba = vec![];
        for y in 0..3u8 {
            for x in 0..2u8 {
                rgba.extend_from_slice(&[10 * y + x, 0, 0, 255]);
            }
        }
        SnapshotImage { width: 2, height: 3, rgba }
    }
    fn reds(i: &SnapshotImage) -> Vec<u8> {
        i.rgba.chunks_exact(4).map(|p| p[0]).collect()
    }

    #[test]
    fn normal_is_identity_and_flipped180_mirrors_top_to_bottom() {
        assert_eq!(reds(&to_logical(&grid(), Transform::Normal).unwrap()), vec![0, 1, 10, 11, 20, 21]);
        assert_eq!(reds(&to_logical(&grid(), Transform::Flipped180).unwrap()), vec![20, 21, 10, 11, 0, 1]);
    }

    #[test]
    fn an_upright_capture_is_handed_on_without_a_copy() {
        let img = grid();
        let at = img.rgba.as_ptr();
        assert_eq!(into_logical(img, Transform::Normal).unwrap().rgba.as_ptr(), at);
        assert_eq!(reds(&into_logical(grid(), Transform::Flipped180).unwrap()), vec![20, 21, 10, 11, 0, 1]);
    }

    #[test]
    fn rotations_swap_dimensions_and_180_reverses_everything() {
        assert_eq!(reds(&to_logical(&grid(), Transform::_180).unwrap()), vec![21, 20, 11, 10, 1, 0]);
        let r90 = to_logical(&grid(), Transform::_90).unwrap();
        assert_eq!((r90.width, r90.height), (3, 2));
        // The physical image is the logical one rotated 90 deg counter-clockwise: its top-left (0) came from
        // the logical top-right, so logical top-right is 0 and logical top-left is 20.
        assert_eq!(reds(&r90), vec![20, 10, 0, 21, 11, 1]);
        let r270 = to_logical(&grid(), Transform::_270).unwrap();
        assert_eq!(reds(&r270), vec![1, 11, 21, 0, 10, 20]);
    }

    #[test]
    fn every_transform_followed_by_its_forward_is_the_identity_in_size() {
        for t in [Transform::Flipped, Transform::Flipped90, Transform::Flipped270] {
            let r = to_logical(&grid(), t).unwrap();
            assert_eq!(r.rgba.len(), grid().rgba.len());
        }
        let f90 = to_logical(&grid(), Transform::Flipped90).unwrap();
        assert_eq!((f90.width, f90.height), (3, 2));
    }

    #[test]
    fn xrgb_is_bgr_in_memory_and_forced_opaque() {
        let img = convert(Format::Xrgb8888, 1, 1, 4, false, &[10, 20, 30, 0]).unwrap();
        assert_eq!(img.rgba, vec![30, 20, 10, 255]);
    }

    #[test]
    fn abgr_is_rgba_in_memory() {
        let img = convert(Format::Abgr8888, 1, 1, 4, false, &[1, 2, 3, 4]).unwrap();
        assert_eq!(img.rgba, vec![1, 2, 3, 4]);
    }

    #[test]
    fn stride_padding_is_skipped_and_y_invert_flips_rows() {
        // 1 pixel wide, stride 8, two rows: top row 0xAA, bottom row 0xBB.
        let data = [0xAA, 0xAA, 0xAA, 0xFF, 0, 0, 0, 0, 0xBB, 0xBB, 0xBB, 0xFF, 0, 0, 0, 0];
        let up = convert(Format::Abgr8888, 1, 2, 8, false, &data).unwrap();
        assert_eq!(up.rgba, vec![0xAA, 0xAA, 0xAA, 0xFF, 0xBB, 0xBB, 0xBB, 0xFF]);
        let flipped = convert(Format::Abgr8888, 1, 2, 8, true, &data).unwrap();
        assert_eq!(flipped.rgba, vec![0xBB, 0xBB, 0xBB, 0xFF, 0xAA, 0xAA, 0xAA, 0xFF]);
    }

    #[test]
    fn unknown_format_and_short_buffers_are_errors() {
        assert!(matches!(convert(Format::Rgb565, 1, 1, 4, false, &[0; 4]), Err(SnapshotError::Format(_))));
        assert!(matches!(convert(Format::Xrgb8888, 2, 2, 8, false, &[0; 8]), Err(SnapshotError::Size { .. })));
        assert!(matches!(convert(Format::Xrgb8888, 0, 2, 8, false, &[0; 16]), Err(SnapshotError::Size { .. })));
    }

    #[test]
    fn is_supported_format_accepts_8bit_rgba_variants_and_rejects_others() {
        for f in [Format::Argb8888, Format::Xrgb8888, Format::Abgr8888, Format::Xbgr8888] {
            assert!(is_supported_format(f), "{f:?} should be supported");
        }
        for f in [Format::Rgb565, Format::Abgr2101010, Format::Xbgr2101010] {
            assert!(!is_supported_format(f), "{f:?} should not be supported");
        }
    }
}
