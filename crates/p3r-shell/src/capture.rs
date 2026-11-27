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
struct PendingBufferInfo {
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
            finished: false,
            failed: false,
            started_at: None,
            result: None,
        }
    }

    pub fn begin(&mut self) {
        self.cleanup_shm();
        self.pending_info = None;
        self.y_invert = false;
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
                let rgba = swizzle_shm_to_rgba(raw, info, helper.y_invert);
                helper.result = Some(CaptureResult {
                    width: info.width,
                    height: info.height,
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
    qh: &QueueHandle<D>,
    conn: &Connection,
    helper: &mut ScreencopyHelper,
) where
    D: Dispatch<zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1, ()> + 'static,
{
    helper.begin();
    let _frame = manager.capture_output(0, output, qh, ());
    let _ = conn.flush();
}

fn swizzle_shm_to_rgba(raw: &[u8], info: PendingBufferInfo, y_invert: bool) -> Vec<u8> {
    let w = info.width as usize;
    let h = info.height as usize;
    let stride = info.stride as usize;
    let mut out = vec![0u8; w * h * 4];
    let is_bgr = matches!(
        info.format,
        wl_shm::Format::Xrgb8888 | wl_shm::Format::Argb8888
    );

    for y in 0..h {
        let src_y = if y_invert { h - 1 - y } else { y };
        let src_row = &raw[src_y * stride..src_y * stride + w * 4];
        let dst_row = &mut out[y * w * 4..(y + 1) * w * 4];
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
    out
}
