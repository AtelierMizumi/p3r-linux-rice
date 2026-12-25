//! The wallpaper as the shell of this session leaves it for the menu (`shell/p3r-shell/WallpaperLayer.qml`), so the water
//! shows the wallpaper and not the windows on it. Sessions without that shell have no such file and get the snapshot.
use p3r_data::Texture;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// Name of the file for one output of one compositor. The shell builds the same name.
pub fn file_name(display: &str, output: &str) -> String {
    let safe = |s: &str| s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect::<String>();
    format!("p3r-wallpaper-{}-{}.png", safe(display), safe(output))
}

pub fn decode(bytes: &[u8]) -> Option<Texture> {
    let mut dec = png::Decoder::new(bytes);
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let raw = &buf[..info.buffer_size()];
    let rgba8 = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Grayscale => raw.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => raw.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Rgb => raw.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        _ => return None,
    };
    Some(Texture { width: info.width, height: info.height, srgb: false, rgba8 })
}

pub struct Wallpapers {
    dir: PathBuf,
    display: String,
    last: Option<(PathBuf, SystemTime, Arc<Texture>)>,
}

impl Wallpapers {
    pub fn new(dir: PathBuf, display: String) -> Self {
        Wallpapers { dir, display, last: None }
    }

    pub fn from_env() -> Self {
        let var = |k| std::env::var(k).unwrap_or_default();
        Self::new(var("XDG_RUNTIME_DIR").into(), var("WAYLAND_DISPLAY"))
    }

    /// The wallpaper of `output`, whose screen has `size` pixels. `None` when the file is missing, damaged, left by an
    /// earlier session, or of another shape than the screen.
    pub fn load(&mut self, output: &str, size: (u32, u32)) -> Option<Arc<Texture>> {
        let path = self.dir.join(file_name(&self.display, output));
        let changed = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        let at = changed(&path)?;
        // The compositor makes its socket when it starts.
        if changed(&self.dir.join(&self.display)).is_some_and(|start| at < start) {
            return None;
        }
        let tex = match &self.last {
            Some((p, t, tex)) if *p == path && *t == at => Arc::clone(tex),
            _ => {
                let tex = Arc::new(decode(&std::fs::read(&path).ok()?)?);
                self.last = Some((path, at, Arc::clone(&tex)));
                tex
            }
        };
        let shape = |w: u32, h: u32| w as f32 / h.max(1) as f32;
        ((shape(tex.width, tex.height) / shape(size.0, size.1) - 1.0).abs() < 0.02).then_some(tex)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, w: u32, h: u32, value: u8) -> PathBuf {
        let p = dir.join(name);
        let mut e = png::Encoder::new(std::fs::File::create(&p).unwrap(), w, h);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&vec![value; (w * h * 3) as usize]).unwrap();
        p
    }

    #[test]
    fn each_output_has_its_own_and_a_new_file_replaces_the_old() {
        let d = tempfile::tempdir().unwrap();
        let mut w = Wallpapers::new(d.path().into(), "wayland-1".into());
        assert!(w.load("eDP-1", (1920, 1080)).is_none(), "no file yet");
        write(d.path(), "p3r-wallpaper-wayland-1-eDP-1.png", 160, 90, 10);
        let second = write(d.path(), "p3r-wallpaper-wayland-1-HDMI-A-1.png", 160, 90, 200);
        assert_eq!(w.load("eDP-1", (1920, 1080)).unwrap().rgba8[..4], [10, 10, 10, 255]);
        assert_eq!(w.load("HDMI-A-1", (1920, 1080)).unwrap().rgba8[0], 200);
        write(d.path(), "p3r-wallpaper-wayland-1-HDMI-A-1.png", 160, 90, 77);
        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        std::fs::File::options().write(true).open(&second).unwrap().set_modified(later).unwrap();
        assert_eq!(w.load("HDMI-A-1", (1920, 1080)).unwrap().rgba8[0], 77);
    }

    #[test]
    fn damaged_foreign_and_old_files_are_refused() {
        let d = tempfile::tempdir().unwrap();
        let mut w = Wallpapers::new(d.path().into(), "wayland-1".into());
        let p = write(d.path(), "p3r-wallpaper-wayland-1-eDP-1.png", 160, 90, 10);
        assert!(w.load("eDP-1", (1080, 1920)).is_none(), "another shape");
        let whole = std::fs::read(&p).unwrap();
        std::fs::write(&p, &whole[..whole.len() / 2]).unwrap();
        w.last = None;
        assert!(w.load("eDP-1", (1920, 1080)).is_none(), "cut off");
        std::fs::write(&p, &whole).unwrap();
        let socket = d.path().join("wayland-1");
        std::fs::File::create(&socket).unwrap().set_modified(SystemTime::now() + std::time::Duration::from_secs(60)).unwrap();
        assert!(w.load("eDP-1", (1920, 1080)).is_none(), "left by an earlier session");
    }

    #[test]
    fn names_cannot_leave_the_directory() {
        assert_eq!(file_name("wayland-1", "../x y"), "p3r-wallpaper-wayland-1-___x_y.png");
    }
}
