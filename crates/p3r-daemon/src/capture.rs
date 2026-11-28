//! `p3r-daemon capture PNG`: saves what the compositor currently shows, so a preview can be inspected.
use crate::surface::{SurfaceError, Wl};
use std::path::Path;

pub fn capture_png(path: &Path) -> Result<(), String> {
    let mut wl = Wl::connect().map_err(|e: SurfaceError| e.to_string())?;
    let snap = wl.snapshot().map_err(|e| e.to_string())?;
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), snap.width, snap.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut w| w.write_image_data(&snap.rgba)).map_err(|e| e.to_string())
}
