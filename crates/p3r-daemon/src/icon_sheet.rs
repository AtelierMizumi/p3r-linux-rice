//! The pictures of the installed applications in one texture, drawn at exactly the size they are shown at.
//! Finding and drawing a few hundred of them takes a moment, so it happens on a thread of its own.
use p3r_actions::desktop::App;
use p3r_actions::icons::{chosen_theme, find_all, icon_roots};
use p3r_data::Texture;
use resvg::{tiny_skia, usvg};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

const WIDTH: u32 = 2048;
/// Transparent pixels between pictures.
const GAP: u32 = 2;
/// Larger files are not icons.
const MAX_FILE: u64 = 8 << 20;

#[derive(Default)]
pub struct IconSheet {
    /// Changes with every new sheet: the GPU keeps textures by number.
    pub generation: u64,
    pub texture: Option<Arc<Texture>>,
    /// Side of every picture in pixels.
    pub px: u32,
    /// Upper left corner by desktop file id.
    cells: HashMap<String, [u32; 2]>,
    /// Other names a window may give for its application, in lower case.
    aliases: HashMap<String, String>,
    /// What it was made from, to see when nothing changed.
    made_from: Vec<(String, Option<String>)>,
    theme: Option<String>,
}

fn straight(p: tiny_skia::Pixmap) -> Vec<u8> {
    p.pixels().iter().flat_map(|c| { let c = c.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect()
}

/// Averages the pixels each target pixel covers, weighted by how opaque they are; enlarges by repeating.
fn resized(src: &[u8], (w, h): (u32, u32), px: u32) -> Vec<u8> {
    let scale = w.max(h) as f32 / px as f32;
    let (ox, oy) = ((px as f32 - w as f32 / scale) / 2.0, (px as f32 - h as f32 / scale) / 2.0);
    // Overlap of target pixel `i` with the source pixels along one axis.
    let span = |i: u32, o: f32, n: u32| {
        let (a, b) = (((i as f32 - o) * scale).max(0.0), ((i as f32 + 1.0 - o) * scale).min(n as f32));
        (a.floor() as u32..b.ceil().max(0.0) as u32).filter_map(move |s| { let k = b.min(s as f32 + 1.0) - a.max(s as f32); (k > 1e-4).then_some((s, k)) })
    };
    let mut out = Vec::with_capacity((px * px * 4) as usize);
    for y in 0..px {
        for x in 0..px {
            let mut c = [0f32; 4];
            for (sy, ky) in span(y, oy, h) {
                for (sx, kx) in span(x, ox, w) {
                    let p = &src[((sy * w + sx) * 4) as usize..][..4];
                    let k = kx * ky * p[3] as f32 / 255.0;
                    (0..3).for_each(|i| c[i] += p[i] as f32 * k);
                    c[3] += k;
                }
            }
            let rgb = [0, 1, 2].map(|i| if c[3] > 0.0 { (c[i] / c[3]).round() as u8 } else { 0 });
            out.extend([rgb[0], rgb[1], rgb[2], (c[3] / (scale * scale) * 255.0).round().min(255.0) as u8]);
        }
    }
    out
}

/// One picture as `px` by `px` RGBA8, or `None` if the file cannot be read.
fn draw(path: &Path, px: u32) -> Option<Vec<u8>> {
    if std::fs::metadata(path).ok()?.len() > MAX_FILE {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if path.extension().is_some_and(|e| e == "png") {
        let t = crate::wallpaper::decode(&bytes).filter(|t| t.width > 0 && t.height > 0)?;
        return Some(resized(&t.rgba8, (t.width, t.height), px));
    }
    // Pictures of other files named inside are never opened.
    let mut resolvers = usvg::Resolvers::default();
    resolvers.image_href.resolve_string = Box::new(|_, _, _| None);
    let tree = usvg::Tree::from_data(&bytes, &usvg::Options::default(), &resolvers).ok()?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let k = px as f32 / w.max(h);
    let mut map = tiny_skia::Pixmap::new(px, px)?;
    let at = tiny_skia::Transform::from_scale(k, k).post_translate((px as f32 - w * k) / 2.0, (px as f32 - h * k) / 2.0);
    resvg::render(&tree, at, &mut map.as_mut());
    Some(straight(map))
}

impl IconSheet {
    /// Draws the pictures of `apps`. `old` is returned as `None` (nothing to do) when it was made from the same.
    pub fn build(apps: &[App], px: u32, theme: Option<String>, roots: &[PathBuf], old: (&[(String, Option<String>)], u32, Option<&str>)) -> Option<Self> {
        let made_from: Vec<_> = apps.iter().map(|a| (a.id.clone(), a.icon.clone())).collect();
        if old == (made_from.as_slice(), px, theme.as_deref()) {
            return None;
        }
        let names: HashSet<String> = apps.iter().filter_map(|a| a.icon.clone()).collect();
        let files = find_all(&names, px, theme.as_deref(), roots);
        let (mut cells, mut done, mut pixels) = (HashMap::new(), HashMap::<&str, Option<[u32; 2]>>::new(), Vec::<u8>::new());
        let step = px + GAP;
        let per_row = ((WIDTH - GAP) / step).max(1);
        let mut n = 0;
        for a in apps {
            let Some(icon) = a.icon.as_deref() else { continue };
            let at = *done.entry(icon).or_insert_with(|| {
                let rgba = files.get(icon).and_then(|f| draw(f, px)).filter(|p| p.chunks_exact(4).any(|c| c[3] > 0))?;
                let at = [GAP + n % per_row * step, GAP + n / per_row * step];
                n += 1;
                pixels.resize(pixels.len().max(((at[1] + step) * WIDTH * 4) as usize), 0);
                for (y, line) in rgba.chunks_exact((px * 4) as usize).enumerate() {
                    let to = (((at[1] + y as u32) * WIDTH + at[0]) * 4) as usize;
                    pixels[to..to + line.len()].copy_from_slice(line);
                }
                Some(at)
            });
            if let Some(at) = at {
                cells.insert(a.id.clone(), at);
            }
        }
        let mut aliases = HashMap::new();
        for a in apps.iter().filter(|a| cells.contains_key(&a.id)) {
            let id = a.id.trim_end_matches(".desktop").to_lowercase();
            // A window says `code`, `org.kde.dolphin` or `Spotify`; the exact id wins over its last part and the name.
            for (weak, alias) in [(false, id.clone()), (true, id.rsplit('.').next().unwrap_or("").to_string()), (true, a.name.to_lowercase())] {
                if weak {
                    aliases.entry(alias).or_insert_with(|| a.id.clone());
                } else {
                    aliases.insert(alias, a.id.clone());
                }
            }
        }
        let height = pixels.len() as u32 / (WIDTH * 4);
        let texture = (height > 0).then(|| Arc::new(Texture { width: WIDTH, height, srgb: false, rgba8: pixels }));
        Some(Self { generation: 0, texture, px, cells, aliases, made_from, theme })
    }

    /// Texture coordinates of the picture for a desktop file id or the name a window gives.
    pub fn uv(&self, key: &str) -> Option<[f32; 4]> {
        let tex = self.texture.as_ref()?;
        let at = self.cells.get(key).or_else(|| {
            let k = key.trim().to_lowercase();
            let id = self.aliases.get(&k).or_else(|| self.aliases.get(k.rsplit('.').next()?))?;
            self.cells.get(id)
        })?;
        let (w, h, px) = (tex.width as f32, tex.height as f32, self.px as f32);
        Some([at[0] as f32 / w, at[1] as f32 / h, (at[0] as f32 + px) / w, (at[1] as f32 + px) / h])
    }
}

/// Keeps the sheet up to date in the background.
#[derive(Default)]
pub struct Icons {
    pub sheet: IconSheet,
    coming: Option<Receiver<Option<IconSheet>>>,
}

impl Icons {
    /// Looks for new or changed applications; `load` runs on the other thread.
    pub fn refresh(&mut self, px: u32, load: impl FnOnce() -> Vec<App> + Send + 'static) {
        if self.coming.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let (from, old_px, old_theme) = (self.sheet.made_from.clone(), self.sheet.px, self.sheet.theme.clone());
        std::thread::spawn(move || {
            let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
            let theme = config.and_then(|c| chosen_theme(&c));
            let _ = tx.send(IconSheet::build(&load(), px, theme, &icon_roots(), (&from, old_px, old_theme.as_deref())));
        });
        self.coming = Some(rx);
    }

    pub fn is_waiting(&self) -> bool {
        self.coming.is_some()
    }

    /// Takes a finished sheet. Returns the generation it replaces.
    pub fn take(&mut self) -> Option<u64> {
        let got = match self.coming.as_ref()?.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty) => return None,
            got => got.ok().flatten(),
        };
        self.coming = None;
        let mut new = got?;
        let old = self.sheet.generation;
        new.generation = old + 1;
        self.sheet = new;
        Some(old)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, name: &str, icon: Option<&Path>) -> App {
        App { id: id.into(), name: name.into(), comment: None, icon: icon.map(|p| p.to_str().unwrap().into()), categories: vec![], exec: "x".into(), try_exec: None, terminal: false, path: None, desktop_file: "/x".into() }
    }

    const NEW: (&[(String, Option<String>)], u32, Option<&str>) = (&[], 0, None);

    #[test]
    fn png_and_svg_are_drawn_at_the_size_asked_for_and_broken_ones_left_out() {
        let d = tempfile::tempdir().unwrap();
        let (svg, png, bad) = (d.path().join("a.svg"), d.path().join("b.png"), d.path().join("c.svg"));
        std::fs::write(&svg, r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="#ff0000"/></svg>"##).unwrap();
        let mut e = png::Encoder::new(std::fs::File::create(&png).unwrap(), 256, 256);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&[0, 255, 0, 255].repeat(256 * 256)).unwrap();
        std::fs::write(&bad, "<svg").unwrap();
        let apps = [app("org.x.Red.desktop", "Red One", Some(&svg)), app("green.desktop", "Green", Some(&png)), app("bad.desktop", "Bad", Some(&bad)), app("none.desktop", "None", None)];
        let s = IconSheet::build(&apps, 44, None, &[], NEW).unwrap();
        let t = s.texture.clone().unwrap();
        let colours = |key: &str| {
            let uv = s.uv(key).unwrap();
            let (x, y) = ((uv[0] * t.width as f32).round() as u32, (uv[1] * t.height as f32).round() as u32);
            (0..44 * 44).map(|i| { let p = (((y + i / 44) * t.width + x + i % 44) * 4) as usize; <[u8; 4]>::try_from(&t.rgba8[p..p + 4]).unwrap() }).collect::<HashSet<_>>()
        };
        assert_eq!(colours("org.x.Red.desktop"), HashSet::from([[255, 0, 0, 255]]));
        assert_eq!(colours("green.desktop"), HashSet::from([[0, 255, 0, 255]]));
        assert!(s.uv("bad.desktop").is_none() && s.uv("none.desktop").is_none());
        for window in ["org.x.Red", "red", "red one"] {
            assert_eq!(s.uv(window), s.uv("org.x.Red.desktop"), "{window}");
        }
        assert!(s.uv("something else").is_none());
        assert!(IconSheet::build(&apps, 44, None, &[], (&s.made_from, 44, None)).is_none(), "nothing changed");
    }

    #[test]
    fn transparent_pixels_do_not_darken_the_edge_of_a_reduced_picture() {
        // Left half opaque white, right half transparent black.
        let src: Vec<u8> = (0..64).flat_map(|i| if i % 8 < 3 { [255; 4] } else { [0; 4] }).collect();
        let out = resized(&src, (8, 8), 4);
        assert_eq!(out[..8], [255, 255, 255, 255, 255, 255, 255, 128]);
        // A wide picture is centred.
        let wide = resized(&[255; 8 * 4 * 4], (8, 4), 8);
        assert_eq!([wide[3], wide[(3 * 8 * 4) + 3], wide[(7 * 8 * 4) + 3]], [0, 255, 0]);
    }

    #[test]
    fn no_application_has_a_picture() {
        let s = IconSheet::build(&[app("a", "A", None)], 44, None, &[], NEW).unwrap();
        assert!(s.texture.is_none() && s.uv("a").is_none());
    }
}
