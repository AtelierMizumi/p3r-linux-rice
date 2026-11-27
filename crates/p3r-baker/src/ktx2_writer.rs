use thiserror::Error;

const KTX2_MAGIC: [u8; 12] = [
    0xAB, 0x4B, 0x54, 0x58, 0x20, 0x32, 0x30, 0xBB, 0x0D, 0x0A, 0x1A, 0x0A,
];
const VK_FORMAT_BC7_UNORM_BLOCK: u32 = 145;
const VK_FORMAT_BC7_SRGB_BLOCK: u32 = 146;

#[derive(Debug, Error)]
pub enum Ktx2EncodeError {
    #[error("invalid image dimensions {0}x{1}")]
    InvalidDimensions(u32, u32),
    #[error("RGBA buffer length {actual} does not match {expected}")]
    BufferSizeMismatch { actual: usize, expected: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bc7Mode {
    SrgbOpaque,
    UnormAlpha,
}

fn pad_rgba_to_multiple_of_4(width: u32, height: u32, rgba: &[u8]) -> (u32, u32, Vec<u8>) {
    let pw = width.div_ceil(4) * 4;
    let ph = height.div_ceil(4) * 4;
    if pw == width && ph == height {
        return (pw, ph, rgba.to_vec());
    }
    let mut padded = vec![0u8; (pw * ph * 4) as usize];
    for y in 0..ph {
        let sy = y.min(height - 1);
        for x in 0..pw {
            let sx = x.min(width - 1);
            let src_idx = ((sy * width + sx) * 4) as usize;
            let dst_idx = ((y * pw + x) * 4) as usize;
            padded[dst_idx..dst_idx + 4].copy_from_slice(&rgba[src_idx..src_idx + 4]);
        }
    }
    (pw, ph, padded)
}

pub fn encode_rgba8_to_bc7_ktx2(
    width: u32,
    height: u32,
    rgba: &[u8],
    mode: Bc7Mode,
) -> Result<Vec<u8>, Ktx2EncodeError> {
    if width == 0 || height == 0 {
        return Err(Ktx2EncodeError::InvalidDimensions(width, height));
    }
    let expected = (width as usize) * (height as usize) * 4;
    if rgba.len() != expected {
        return Err(Ktx2EncodeError::BufferSizeMismatch {
            actual: rgba.len(),
            expected,
        });
    }

    let (pw, ph, padded) = pad_rgba_to_multiple_of_4(width, height, rgba);
    let surface = intel_tex_2::RgbaSurface {
        width: pw,
        height: ph,
        stride: pw * 4,
        data: &padded,
    };
    let settings = match mode {
        Bc7Mode::SrgbOpaque => intel_tex_2::bc7::opaque_ultra_fast_settings(),
        Bc7Mode::UnormAlpha => intel_tex_2::bc7::alpha_ultra_fast_settings(),
    };
    let bc7_blocks = intel_tex_2::bc7::compress_blocks(&settings, &surface);

    let vk_format = match mode {
        Bc7Mode::SrgbOpaque => VK_FORMAT_BC7_SRGB_BLOCK,
        Bc7Mode::UnormAlpha => VK_FORMAT_BC7_UNORM_BLOCK,
    };

    // 80-byte header + 24-byte level index = 104; 4-byte empty DFD at 104..108; 16-byte aligned level data at 112.
    let dfd_offset: u32 = 104;
    let dfd_length: u32 = 4;
    let data_offset: u64 = 112;
    let data_len: u64 = bc7_blocks.len() as u64;
    let mut out = Vec::with_capacity(data_offset as usize + bc7_blocks.len());

    out.extend_from_slice(&KTX2_MAGIC);
    out.extend_from_slice(&vk_format.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes()); // typeSize
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // pixelDepth
    out.extend_from_slice(&0u32.to_le_bytes()); // layerCount
    out.extend_from_slice(&1u32.to_le_bytes()); // faceCount
    out.extend_from_slice(&1u32.to_le_bytes()); // levelCount
    out.extend_from_slice(&0u32.to_le_bytes()); // supercompressionScheme
    // Index: dfdOffset, dfdLength, kvdOffset, kvdLength, sgdOffset, sgdLength
    out.extend_from_slice(&dfd_offset.to_le_bytes());
    out.extend_from_slice(&dfd_length.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes());

    // Level 0 index (24 bytes, offsets 80..104)
    out.extend_from_slice(&data_offset.to_le_bytes());
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(&data_len.to_le_bytes());

    // DFD totalSize = 4 bytes at offsets 104..108, then 4 bytes padding to 112
    out.extend_from_slice(&dfd_length.to_le_bytes());
    out.resize(data_offset as usize, 0);
    out.extend_from_slice(&bc7_blocks);

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_bc7_ktx2_header_and_payload() {
        let width = 16u32;
        let height = 16u32;
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        for (idx, chunk) in rgba.chunks_exact_mut(4).enumerate() {
            chunk[0] = ((idx * 7) & 0xff) as u8;
            chunk[1] = ((idx * 13) & 0xff) as u8;
            chunk[2] = 220;
            chunk[3] = 255;
        }

        let ktx2_bytes = encode_rgba8_to_bc7_ktx2(width, height, &rgba, Bc7Mode::SrgbOpaque)
            .expect("BC7 KTX2 encoding failed");
        let reader = ktx2::Reader::new(&ktx2_bytes).expect("ktx2::Reader failed");
        let header = reader.header();
        assert_eq!(header.pixel_width, 16);
        assert_eq!(header.pixel_height, 16);
        assert_eq!(header.level_count, 1);
        assert_eq!(header.format, Some(ktx2::Format::BC7_SRGB_BLOCK));
        let levels: Vec<_> = reader.levels().collect();
        assert_eq!(levels.len(), 1);
        assert_eq!(levels[0].data.len(), 4 * 4 * 16);
    }
}
