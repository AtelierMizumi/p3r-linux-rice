#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum TextureError {
    #[error("meta json: {0}")]
    Meta(String),
    #[error("png: {0}")]
    Png(String),
    #[error("png is {got:?} but meta says {want:?}")]
    SizeMismatch { got: (u32, u32), want: (u32, u32) },
    #[error("unsupported png colour type/depth")]
    Unsupported,
}

/// A decoded colour texture. `srgb` is the game's own flag from the texture asset.
#[derive(Debug, Clone, PartialEq)]
pub struct Texture {
    pub width: u32,
    pub height: u32,
    pub srgb: bool,
    pub rgba8: Vec<u8>,
}

impl Texture {
    pub fn from_png_and_meta(png_bytes: &[u8], meta: &[u8]) -> Result<Texture, TextureError> {
        let m: serde_json::Value = serde_json::from_slice(meta).map_err(|e| TextureError::Meta(e.to_string()))?;
        let get = |k: &str| m.get(k).and_then(serde_json::Value::as_u64).map(|v| v as u32).ok_or_else(|| TextureError::Meta(format!("missing {k}")));
        let want = (get("width")?, get("height")?);
        let srgb = m.get("srgb").and_then(serde_json::Value::as_bool).ok_or_else(|| TextureError::Meta("missing srgb".into()))?;
        let mut reader = png::Decoder::new(png_bytes).read_info().map_err(|e| TextureError::Png(e.to_string()))?;
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).map_err(|e| TextureError::Png(e.to_string()))?;
        if (info.width, info.height) != want {
            return Err(TextureError::SizeMismatch { got: (info.width, info.height), want });
        }
        if info.bit_depth != png::BitDepth::Eight {
            return Err(TextureError::Unsupported);
        }
        let raw = &buf[..info.buffer_size()];
        let rgba8 = match info.color_type {
            png::ColorType::Rgba => raw.to_vec(),
            png::ColorType::Rgb => raw.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
            png::ColorType::Grayscale => raw.iter().flat_map(|&g| [g, g, g, 255]).collect(),
            png::ColorType::GrayscaleAlpha => raw.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
            _ => return Err(TextureError::Unsupported),
        };
        Ok(Texture { width: want.0, height: want.1, srgb, rgba8 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32, color: png::ColorType, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(color);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(data).unwrap();
        out
    }
    fn meta(w: u32, h: u32, srgb: bool) -> Vec<u8> {
        format!(r#"{{"width":{w},"height":{h},"srgb":{srgb}}}"#).into_bytes()
    }

    #[test]
    fn decodes_rgba_and_keeps_srgb_flag() {
        let p = png(1, 2, png::ColorType::Rgba, &[1, 2, 3, 4, 5, 6, 7, 8]);
        let t = Texture::from_png_and_meta(&p, &meta(1, 2, true)).unwrap();
        assert!(t.srgb);
        assert_eq!(t.rgba8, vec![1, 2, 3, 4, 5, 6, 7, 8]);
        assert!(!Texture::from_png_and_meta(&p, &meta(1, 2, false)).unwrap().srgb);
    }

    #[test]
    fn expands_rgb_to_opaque_rgba() {
        let p = png(1, 1, png::ColorType::Rgb, &[9, 8, 7]);
        assert_eq!(Texture::from_png_and_meta(&p, &meta(1, 1, true)).unwrap().rgba8, vec![9, 8, 7, 255]);
    }

    #[test]
    fn expands_grayscale_and_grayscale_alpha_to_rgba() {
        let g = png(1, 1, png::ColorType::Grayscale, &[42]);
        assert_eq!(Texture::from_png_and_meta(&g, &meta(1, 1, false)).unwrap().rgba8, vec![42, 42, 42, 255]);
        let ga = png(1, 1, png::ColorType::GrayscaleAlpha, &[42, 128]);
        assert_eq!(Texture::from_png_and_meta(&ga, &meta(1, 1, false)).unwrap().rgba8, vec![42, 42, 42, 128]);
    }

    #[test]
    fn rejects_size_mismatch() {
        let p = png(1, 1, png::ColorType::Rgba, &[0; 4]);
        assert_eq!(Texture::from_png_and_meta(&p, &meta(2, 2, true)), Err(TextureError::SizeMismatch { got: (1, 1), want: (2, 2) }));
    }

    #[test]
    fn rejects_missing_srgb() {
        let p = png(1, 1, png::ColorType::Rgba, &[0; 4]);
        assert!(matches!(Texture::from_png_and_meta(&p, br#"{"width":1,"height":1}"#), Err(TextureError::Meta(_))));
    }
}
