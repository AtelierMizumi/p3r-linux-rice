/// 8-bit RGB image, row-major, 3 bytes per pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgb8Image {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ImageError {
    #[error("png decode: {0}")]
    Decode(String),
    #[error("unsupported png: {0}")]
    Unsupported(String),
}

impl Rgb8Image {
    /// Conversion rules: RGBA drops alpha by compositing over black (`c * a / 255`, rounded);
    /// 16-bit samples keep their high byte; grayscale (with or without alpha) is expanded to RGB.
    /// Palette images are expanded by the decoder.
    pub fn from_png(bytes: &[u8]) -> Result<Rgb8Image, ImageError> {
        let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
        dec.set_transformations(png::Transformations::EXPAND);
        let mut reader = dec.read_info().map_err(|e| ImageError::Decode(e.to_string()))?;
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).map_err(|e| ImageError::Decode(e.to_string()))?;
        let bps = match info.bit_depth {
            png::BitDepth::Eight => 1,
            png::BitDepth::Sixteen => 2,
            d => return Err(ImageError::Unsupported(format!("bit depth {d:?} after expansion"))),
        };
        let channels = match info.color_type {
            png::ColorType::Grayscale => 1,
            png::ColorType::GrayscaleAlpha => 2,
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            c => return Err(ImageError::Unsupported(format!("color type {c:?}"))),
        };
        // High byte of each sample (samples are big-endian for 16-bit).
        let sample = |px: usize, ch: usize| buf[(px * channels + ch) * bps];
        let n = (info.width * info.height) as usize;
        let mut data = Vec::with_capacity(n * 3);
        for px in 0..n {
            let (rgb, alpha) = match channels {
                1 => ([sample(px, 0); 3], 255u32),
                2 => ([sample(px, 0); 3], sample(px, 1) as u32),
                3 => ([sample(px, 0), sample(px, 1), sample(px, 2)], 255),
                _ => ([sample(px, 0), sample(px, 1), sample(px, 2)], sample(px, 3) as u32),
            };
            for c in rgb {
                data.push(((c as u32 * alpha + 127) / 255) as u8);
            }
        }
        Ok(Rgb8Image { width: info.width, height: info.height, data })
    }

    pub fn to_png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, self.width, self.height);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        let mut w = e.write_header().expect("png header");
        w.write_image_data(&self.data).expect("png data");
        w.finish().expect("png finish");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enc(w: u32, h: u32, ct: png::ColorType, bd: png::BitDepth, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(ct);
        e.set_depth(bd);
        let mut wr = e.write_header().unwrap();
        wr.write_image_data(data).unwrap();
        wr.finish().unwrap();
        out
    }

    #[test]
    fn png_roundtrip_is_lossless() {
        let img = Rgb8Image { width: 3, height: 2, data: (0..18).map(|i| i * 13).collect() };
        assert_eq!(Rgb8Image::from_png(&img.to_png()).unwrap(), img);
    }
    #[test]
    fn rgba_png_is_converted_by_dropping_alpha_over_black() {
        let png = enc(1, 2, png::ColorType::Rgba, png::BitDepth::Eight, &[200, 100, 50, 255, 200, 100, 50, 128]);
        let img = Rgb8Image::from_png(&png).unwrap();
        assert_eq!(img.data, vec![200, 100, 50, 100, 50, 25]);
    }
    #[test]
    fn sixteen_bit_png_is_scaled_to_8_bit() {
        // one RGB pixel, big-endian 16-bit samples 0xFF00, 0x8000, 0x00FF
        let png = enc(1, 1, png::ColorType::Rgb, png::BitDepth::Sixteen, &[0xFF, 0x00, 0x80, 0x00, 0x00, 0xFF]);
        assert_eq!(Rgb8Image::from_png(&png).unwrap().data, vec![0xFF, 0x80, 0x00]);
    }
    #[test]
    fn grayscale_png_is_expanded() {
        let png = enc(2, 1, png::ColorType::Grayscale, png::BitDepth::Eight, &[10, 250]);
        assert_eq!(Rgb8Image::from_png(&png).unwrap().data, vec![10, 10, 10, 250, 250, 250]);
    }
    #[test]
    fn garbage_is_a_decode_error() {
        assert!(matches!(Rgb8Image::from_png(b"not a png"), Err(ImageError::Decode(_))));
    }
}
