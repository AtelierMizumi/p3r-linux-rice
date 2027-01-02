//! The game sprites of the sub-screens, cut out of five large textures (up to 2048x2048) into one small one.

use crate::app::AppError;
use p3r_data::{Spr, Texture};
use p3r_ui::art::sprite;
use p3r_ui::SpriteAt;
use std::collections::HashMap;
use std::sync::Arc;

pub struct Sheet {
    pub texture: Arc<Texture>,
    /// By sprite index: size, and `u0, v0, u1, v1` in `texture`.
    cells: HashMap<usize, ([f32; 2], [f32; 4])>,
}

const WIDTH: u32 = 2048;
/// Transparent pixels between cells, so filtering never reaches a neighbour.
const GAP: u32 = 2;

impl Sheet {
    #[cfg(test)]
    pub fn blank() -> Self {
        Self { texture: Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![0; 4] }), cells: HashMap::new() }
    }

    /// `load` reads one texture of an atlas by its name (`T_UI_Camp_02_texture`). `icons` are the pictures of items; a pack
    /// made before the menu used them has none, and the rows then show their plates alone.
    pub fn build(spr: &Spr, icons: Option<&Spr>, mut load: impl FnMut(&str) -> Result<Texture, AppError>) -> Result<Self, AppError> {
        let missing = |id: usize| AppError::Pack(format!("SPR_UI_Camp has no usable sprite {id}"));
        // Group by texture so only one large picture is in memory at a time; tall cells first pack tighter.
        let mut wanted = Vec::new();
        for id in sprite::all() {
            let s = spr.sprite(id).ok_or_else(|| missing(id))?;
            let tex = s.texture.clone().ok_or_else(|| missing(id))?;
            wanted.push((tex, id, s.clone()));
        }
        for n in p3r_ui::item_icon::USED {
            if let Some((s, tex)) = icons.and_then(|i| i.sprite(n)).and_then(|s| Some((s, s.texture.clone()?))) {
                wanted.push((tex, sprite::ITEM_ICON + n, s.clone()));
            }
        }
        wanted.sort_by(|a, b| a.0.cmp(&b.0).then(b.2.height.total_cmp(&a.2.height)));

        let mut rgba: Vec<u8> = Vec::new();
        let mut at = HashMap::new();
        let (mut x, mut y, mut row_h) = (GAP, GAP, 0u32);
        let mut open: Option<(String, Texture)> = None;
        for (name, id, s) in wanted {
            if open.as_ref().map(|(n, _)| n != &name).unwrap_or(true) {
                drop(open.take()); // free the last one before reading the next
                open = Some((name.clone(), load(&name)?));
            }
            let src = &open.as_ref().expect("just opened").1;
            let px = |v: f32, n: u32| (v * n as f32).round().clamp(0.0, n as f32) as u32;
            let (sx0, sy0, sx1, sy1) = (px(s.uv[0], src.width), px(s.uv[1], src.height), px(s.uv[2], src.width), px(s.uv[3], src.height));
            let (w, h) = (sx1.saturating_sub(sx0), sy1.saturating_sub(sy0));
            if w == 0 || h == 0 || w + 2 * GAP > WIDTH {
                return Err(missing(id));
            }
            if x + w + GAP > WIDTH {
                x = GAP;
                y += row_h + GAP;
                row_h = 0;
            }
            row_h = row_h.max(h);
            let need = ((y + h + GAP) * WIDTH * 4) as usize;
            if rgba.len() < need {
                rgba.resize(need, 0);
            }
            for line in 0..h {
                let from = (((sy0 + line) * src.width + sx0) * 4) as usize;
                let to = (((y + line) * WIDTH + x) * 4) as usize;
                rgba[to..to + (w * 4) as usize].copy_from_slice(&src.rgba8[from..from + (w * 4) as usize]);
            }
            at.insert(id, ([s.width, s.height], [x, y, x + w, y + h]));
            x += w + GAP;
        }
        let height = (rgba.len() / (WIDTH as usize * 4)) as u32;
        let cells = at
            .into_iter()
            .map(|(id, (size, r))| (id, (size, [r[0] as f32 / WIDTH as f32, r[1] as f32 / height as f32, r[2] as f32 / WIDTH as f32, r[3] as f32 / height as f32])))
            .collect();
        Ok(Self { texture: Arc::new(Texture { width: WIDTH, height, srgb: false, rgba8: rgba }), cells })
    }

    /// Corners of a placed sprite on the canvas with their texture coordinates.
    pub fn quad(&self, s: &SpriteAt) -> Option<[([f32; 2], [f32; 2]); 4]> {
        let ([w, h], [u0, v0, u1, v1]) = *self.cells.get(&s.id)?;
        let [px, py] = s.pivot.unwrap_or([w / 2.0, h / 2.0]);
        let (sin, cos) = s.angle.to_radians().sin_cos();
        let at = |x: f32, y: f32, u: f32, v: f32| {
            let (x, y) = ((x - px) * s.scale[0], (y - py) * s.scale[1]);
            ([s.pos[0] + x * cos - y * sin, s.pos[1] + x * sin + y * cos], [u, v])
        };
        Some([at(0.0, 0.0, u0, v0), at(w, 0.0, u1, v0), at(0.0, h, u0, v1), at(w, h, u1, v1)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every sprite sits in its own 8x8 cell of one 1024x1024 texture, filled with a value of its own.
    fn fixture() -> (Spr, Texture) {
        let n = sprite::all().into_iter().max().unwrap() + 1;
        let mut rgba8 = vec![0u8; 1024 * 1024 * 4];
        let mut data = Vec::new();
        for i in 0..n {
            let (x, y) = ((i % 128) * 8, (i / 128) * 8);
            for p in 0..64 {
                let at = ((y + p / 8) * 1024 + x + p % 8) * 4;
                rgba8[at..at + 4].copy_from_slice(&[(i % 251) as u8, (i / 251) as u8, 9, 255]);
            }
            let u = |v: usize| v as f64 / 1024.0;
            data.push(serde_json::json!({"Width": 8.0, "Height": 8.0, "U0": u(x), "V0": u(y), "U1": u(x + 8), "V1": u(y + 8),
                "Texture": {"ObjectName": "Texture2D'T_one'"}, "RGBA": 0, "RGBA[1]": 0, "RGBA[2]": 0, "RGBA[3]": 0}));
        }
        let json = serde_json::json!({"exports": [{"Type": "SprAsset", "Properties": {"mTexArray": [{"ObjectName": "Texture2D'T_one'"}],
            "SprDatas": [{"Key": "0", "Value": {"SprDatas": data}}]}}]});
        (Spr::from_json(json.to_string().as_bytes()).unwrap(), Texture { width: 1024, height: 1024, srgb: false, rgba8 })
    }

    #[test]
    fn every_sprite_keeps_its_own_pixels_and_the_sheet_reads_each_texture_once() {
        let (spr, tex) = fixture();
        let mut reads = 0;
        let sheet = Sheet::build(&spr, None, |_| { reads += 1; Ok(tex.clone()) }).unwrap();
        assert_eq!(reads, 1);
        let t = &sheet.texture;
        for id in sprite::all() {
            let q = sheet.quad(&SpriteAt { id, pos: [100.0, 50.0], pivot: None, scale: [2.0; 2], angle: 0.0, tint: [255; 4] }).unwrap();
            assert_eq!((q[0].0, q[3].0), ([92.0, 42.0], [108.0, 58.0]));
            let (x, y) = ((q[0].1[0] * t.width as f32).round() as usize, (q[0].1[1] * t.height as f32).round() as usize);
            let at = (y * t.width as usize + x) * 4;
            assert_eq!(t.rgba8[at..at + 3], [(id % 251) as u8, (id / 251) as u8, 9], "sprite {id}");
        }
    }

    #[test]
    fn the_pictures_of_items_are_a_bonus_of_newer_packs() {
        let (spr, tex) = fixture();
        let quad = |s: &Sheet, n: usize| s.quad(&SpriteAt { id: sprite::ITEM_ICON + n, pos: [0.0; 2], pivot: None, scale: [1.0; 2], angle: 0.0, tint: [255; 4] });
        let old = Sheet::build(&spr, None, |_| Ok(tex.clone())).unwrap();
        assert!(quad(&old, 7).is_none());
        let new = Sheet::build(&spr, Some(&spr), |_| Ok(tex.clone())).unwrap();
        let (t, q) = (&new.texture, quad(&new, 7).unwrap());
        let at = ((q[0].1[1] * t.height as f32).round() as usize * t.width as usize + (q[0].1[0] * t.width as f32).round() as usize) * 4;
        assert_eq!(t.rgba8[at], 7, "its own pixels, not those of the page's sprite 7");
    }
}
