use smithay_client_toolkit::shm::{raw::RawPool, Shm};
use std::time::Instant;
use wayland_client::protocol::{wl_buffer, wl_output, wl_shm};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1, zwlr_screencopy_manager_v1,
};

#[derive(Debug, Clone)]
pub struct CaptureResult {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub capture_ms: f64,
    pub used_fallback: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct PendingBufferInfo {
    format: wl_shm::Format,
    width: u32,
    height: u32,
    stride: u32,
}

pub struct ScreencopyHelper {
    pool: Option<RawPool>,
    active_buffer: Option<wl_buffer::WlBuffer>,
    pending_info: Option<PendingBufferInfo>,
    y_invert: bool,
    output_transform: wl_output::Transform,
    pub finished: bool,
    pub failed: bool,
    started_at: Option<Instant>,
    pub result: Option<CaptureResult>,
}

impl ScreencopyHelper {
    pub fn new() -> Self {
        Self {
            pool: None,
            active_buffer: None,
            pending_info: None,
            y_invert: false,
            output_transform: wl_output::Transform::Normal,
            finished: false,
            failed: false,
            started_at: None,
            result: None,
        }
    }

    pub fn begin(&mut self, output_transform: wl_output::Transform) {
        self.cleanup_shm();
        self.pending_info = None;
        self.y_invert = false;
        self.output_transform = output_transform;
        self.finished = false;
        self.failed = false;
        self.result = None;
        self.started_at = Some(Instant::now());
    }

    fn cleanup_shm(&mut self) {
        if let Some(buf) = self.active_buffer.take() {
            buf.destroy();
        }
        self.pool = None;
    }

    pub fn fallback_result(&self, width: u32, height: u32) -> CaptureResult {
        let w = width.max(1);
        let h = height.max(1);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for px in rgba.chunks_exact_mut(4) {
            px[0] = 0x05;
            px[1] = 0x16;
            px[2] = 0x33;
            px[3] = 0xff;
        }
        CaptureResult {
            width: w,
            height: h,
            rgba,
            capture_ms: self
                .started_at
                .map(|t| t.elapsed().as_secs_f64() * 1000.0)
                .unwrap_or(0.0),
            used_fallback: true,
        }
    }
}

pub fn handle_screencopy_frame_event<D>(
    helper: &mut ScreencopyHelper,
    shm: &Shm,
    qh: &QueueHandle<D>,
    frame: &zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1,
    event: zwlr_screencopy_frame_v1::Event,
) where
    D: Dispatch<zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1, ()>
        + Dispatch<wl_buffer::WlBuffer, ()>
        + 'static,
{
    match event {
        zwlr_screencopy_frame_v1::Event::Buffer {
            format,
            width,
            height,
            stride,
        } => {
            if let WEnum::Value(fmt) = format {
                if matches!(
                    fmt,
                    wl_shm::Format::Xrgb8888
                        | wl_shm::Format::Argb8888
                        | wl_shm::Format::Xbgr8888
                        | wl_shm::Format::Abgr8888
                ) {
                    helper.pending_info = Some(PendingBufferInfo {
                        format: fmt,
                        width,
                        height,
                        stride,
                    });
                }
            }
        }
        zwlr_screencopy_frame_v1::Event::BufferDone => {
            let Some(info) = helper.pending_info else {
                helper.failed = true;
                helper.finished = true;
                frame.destroy();
                return;
            };
            let needed = (info.stride as usize) * (info.height as usize);
            helper.cleanup_shm();
            match RawPool::new(needed, shm) {
                Ok(mut pool) => {
                    let buffer = pool.create_buffer(
                        0,
                        info.width as i32,
                        info.height as i32,
                        info.stride as i32,
                        info.format,
                        (),
                        qh,
                    );
                    frame.copy(&buffer);
                    helper.pool = Some(pool);
                    helper.active_buffer = Some(buffer);
                }
                Err(_) => {
                    helper.failed = true;
                    helper.finished = true;
                    frame.destroy();
                }
            }
        }
        zwlr_screencopy_frame_v1::Event::Flags { flags } => {
            if let WEnum::Value(f) = flags {
                helper.y_invert = f.contains(zwlr_screencopy_frame_v1::Flags::YInvert);
            }
        }
        zwlr_screencopy_frame_v1::Event::Ready { .. } => {
            let elapsed_ms = helper
                .started_at
                .map(|t| t.elapsed().as_secs_f64() * 1000.0)
                .unwrap_or(0.0);
            if let (Some(info), Some(pool)) = (helper.pending_info, helper.pool.as_mut()) {
                let needed = (info.stride as usize) * (info.height as usize);
                let raw = &pool.mmap()[..needed];
                let (out_w, out_h, rgba) =
                    swizzle_shm_to_rgba(raw, info, helper.y_invert, helper.output_transform);
                helper.result = Some(CaptureResult {
                    width: out_w,
                    height: out_h,
                    rgba,
                    capture_ms: elapsed_ms,
                    used_fallback: false,
                });
            } else {
                helper.failed = true;
            }
            helper.cleanup_shm();
            helper.finished = true;
            frame.destroy();
        }
        zwlr_screencopy_frame_v1::Event::Failed => {
            helper.cleanup_shm();
            helper.failed = true;
            helper.finished = true;
            frame.destroy();
        }
        _ => {}
    }
}

pub fn trigger_screencopy<D>(
    manager: &zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
    output: &wl_output::WlOutput,
    output_transform: wl_output::Transform,
    qh: &QueueHandle<D>,
    conn: &Connection,
    helper: &mut ScreencopyHelper,
) where
    D: Dispatch<zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1, ()> + 'static,
{
    helper.begin(output_transform);
    let _frame = manager.capture_output(0, output, qh, ());
    let _ = conn.flush();
}

pub fn swizzle_shm_to_rgba(
    raw: &[u8],
    info: PendingBufferInfo,
    y_invert: bool,
    transform: wl_output::Transform,
) -> (u32, u32, Vec<u8>) {
    let w = info.width as usize;
    let h = info.height as usize;
    let stride = info.stride as usize;
    let mut upright = vec![0u8; w * h * 4];
    let is_bgr = matches!(
        info.format,
        wl_shm::Format::Xrgb8888 | wl_shm::Format::Argb8888
    );

    for y in 0..h {
        let src_y = if y_invert { h - 1 - y } else { y };
        let src_row = &raw[src_y * stride..src_y * stride + w * 4];
        let dst_row = &mut upright[y * w * 4..(y + 1) * w * 4];
        for x in 0..w {
            let s = x * 4;
            if is_bgr {
                dst_row[s] = src_row[s + 2];
                dst_row[s + 1] = src_row[s + 1];
                dst_row[s + 2] = src_row[s];
                dst_row[s + 3] = 255;
            } else {
                dst_row[s] = src_row[s];
                dst_row[s + 1] = src_row[s + 1];
                dst_row[s + 2] = src_row[s + 2];
                dst_row[s + 3] = 255;
            }
        }
    }

    match transform {
        wl_output::Transform::Normal => (w as u32, h as u32, upright),
        wl_output::Transform::_90 => {
            let mut rotated = vec![0u8; w * h * 4];
            for y in 0..h {
                for x in 0..w {
                    let dx = h - 1 - y;
                    let dy = x;
                    let src = (y * w + x) * 4;
                    let dst = (dy * h + dx) * 4;
                    rotated[dst..dst + 4].copy_from_slice(&upright[src..src + 4]);
                }
            }
            (h as u32, w as u32, rotated)
        }
        wl_output::Transform::_180 => {
            let mut rotated = vec![0u8; w * h * 4];
            for y in 0..h {
                for x in 0..w {
                    let src = (y * w + x) * 4;
                    let dst = ((h - 1 - y) * w + (w - 1 - x)) * 4;
                    rotated[dst..dst + 4].copy_from_slice(&upright[src..src + 4]);
                }
            }
            (w as u32, h as u32, rotated)
        }
        wl_output::Transform::_270 => {
            let mut rotated = vec![0u8; w * h * 4];
            for y in 0..h {
                for x in 0..w {
                    let dx = y;
                    let dy = w - 1 - x;
                    let src = (y * w + x) * 4;
                    let dst = (dy * h + dx) * 4;
                    rotated[dst..dst + 4].copy_from_slice(&upright[src..src + 4]);
                }
            }
            (h as u32, w as u32, rotated)
        }
        wl_output::Transform::Flipped => {
            let mut rotated = vec![0u8; w * h * 4];
            for y in 0..h {
                for x in 0..w {
                    let src = (y * w + x) * 4;
                    let dst = (y * w + (w - 1 - x)) * 4;
                    rotated[dst..dst + 4].copy_from_slice(&upright[src..src + 4]);
                }
            }
            (w as u32, h as u32, rotated)
        }
        wl_output::Transform::Flipped90 => {
            let mut rotated = vec![0u8; w * h * 4];
            for y in 0..h {
                for x in 0..w {
                    let dx = h - 1 - y;
                    let dy = w - 1 - x;
                    let src = (y * w + x) * 4;
                    let dst = (dy * h + dx) * 4;
                    rotated[dst..dst + 4].copy_from_slice(&upright[src..src + 4]);
                }
            }
            (h as u32, w as u32, rotated)
        }
        wl_output::Transform::Flipped180 => {
            // Vertical flip (what niri 26.04 winit backend emits with Flags::empty()).
            let mut rotated = vec![0u8; w * h * 4];
            for y in 0..h {
                let src = &upright[y * w * 4..(y + 1) * w * 4];
                let dst = &mut rotated[(h - 1 - y) * w * 4..(h - y) * w * 4];
                dst.copy_from_slice(src);
            }
            (w as u32, h as u32, rotated)
        }
        wl_output::Transform::Flipped270 => {
            let mut rotated = vec![0u8; w * h * 4];
            for y in 0..h {
                for x in 0..w {
                    let dx = y;
                    let dy = x;
                    let src = (y * w + x) * 4;
                    let dst = (dy * h + dx) * 4;
                    rotated[dst..dst + 4].copy_from_slice(&upright[src..src + 4]);
                }
            }
            (h as u32, w as u32, rotated)
        }
        _ => (w as u32, h as u32, upright),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_2x2_xrgb() -> Vec<u8> {
        // Row 0: [Red, Green], Row 1: [Blue, White] in XRGB8888 (BGRX in memory)
        vec![
            0, 0, 255, 255, // (0,0) Red
            0, 255, 0, 255, // (1,0) Green
            255, 0, 0, 255, // (0,1) Blue
            255, 255, 255, 255, // (1,1) White
        ]
    }

    #[test]
    fn swizzles_upright_across_flipped180_and_y_invert() {
        let raw = make_2x2_xrgb();
        let info = PendingBufferInfo {
            format: wl_shm::Format::Xrgb8888,
            width: 2,
            height: 2,
            stride: 8,
        };

        let (w, h, normal) = swizzle_shm_to_rgba(&raw, info, false, wl_output::Transform::Normal);
        assert_eq!((w, h), (2, 2));
        assert_eq!(&normal[0..4], &[255, 0, 0, 255]); // Top-left = Red

        // Flipped180 flips vertically: Row 0 becomes Blue, White
        let (_, _, f180) = swizzle_shm_to_rgba(&raw, info, false, wl_output::Transform::Flipped180);
        assert_eq!(&f180[0..4], &[0, 0, 255, 255]); // Top-left = Blue
        assert_eq!(&f180[8..12], &[255, 0, 0, 255]); // Bottom-left = Red

        // Flipped180 + y_invert cancel out on vertical axis
        let (_, _, both) = swizzle_shm_to_rgba(&raw, info, true, wl_output::Transform::Flipped180);
        assert_eq!(both, normal);

        // 90 deg rotation preserves non-square swap
        let rect_raw = vec![
            0, 0, 255, 255, 0, 255, 0, 255, 255, 0, 0, 255, // row 0 (3px)
            255, 255, 0, 255, 255, 0, 255, 255, 0, 255, 255, 255, // row 1 (3px)
        ];
        let rect_info = PendingBufferInfo {
            format: wl_shm::Format::Xrgb8888,
            width: 3,
            height: 2,
            stride: 12,
        };
        let (rw, rh, _) = swizzle_shm_to_rgba(&rect_raw, rect_info, false, wl_output::Transform::_90);
        assert_eq!((rw, rh), (2, 3));
    }
}
