//! Two still ingredients of the Camp menu, baked once on the CPU so that drawing them costs a texture read:
//! the sunlight on the water (`UIM_UI_Camp_Top_WaterLight_a/b_00..29`, a flipbook of flat shapes) and the glass shards
//! that hang over the whole picture (`MB_UI_P_Hologram`).
use crate::RenderError;
use p3r_data::{Texture, Uim};

/// Shapes in the flipbook, per layer.
pub const WATER_LIGHT_FRAMES: u32 = 30;
/// Size of one tile: the upper 600 lines of the 1920x1080 canvas at half size. The light never reaches lower.
pub const LIGHT_TILE: (u32, u32) = (960, 300);
/// Tiles across and down. A tile holds two shapes: red and green are layers A and B of the even one, blue and alpha of
/// the odd one.
pub const LIGHT_GRID: (u32, u32) = (3, 5);
/// Samples per tile pixel and axis.
const SS: usize = 2;

/// Shape shown `seconds` after the menu opened. `NamiOneFrame` 5, two ticks of 1/60 s each; the phase of 13 ticks was
/// measured on the footage.
pub fn water_light_frame(seconds: f32) -> u32 {
    ((((seconds.max(0.0) as f64) * 60.0 + 13.0 + 1e-3) / 10.0) as u64 % WATER_LIGHT_FRAMES as u64) as u32
}

fn fill(uim: &Uim, scale: f32, offset_y: f32, w: usize, h: usize, out: &mut [bool]) -> Result<(), RenderError> {
    let moved = uim.positions_at(0).map_err(|e| RenderError::Vulkan(e.to_string()))?;
    let to_sample = SS as f32 / 2.0; // canvas pixels are two tile pixels
    let p: Vec<[f32; 2]> = uim
        .vertices
        .iter()
        .zip(&moved)
        .map(|(v, m)| [(960.0 + (v.x + m[0]) * scale) * to_sample, (540.0 + offset_y + (v.y + m[1]) * scale) * to_sample])
        .collect();
    for t in uim.indices.chunks_exact(3) {
        let (a, b, c) = (p[t[0] as usize], p[t[1] as usize], p[t[2] as usize]);
        let lo = a[1].min(b[1]).min(c[1]).max(0.0);
        let hi = a[1].max(b[1]).max(c[1]).min(h as f32);
        let mut y = (lo - 0.5).ceil().max(0.0) as usize;
        while (y as f32 + 0.5) < hi && y < h {
            let cy = y as f32 + 0.5;
            let (mut x0, mut x1) = (f32::MAX, f32::MIN);
            for (s, e) in [(a, b), (b, c), (c, a)] {
                if (s[1] <= cy) != (e[1] <= cy) {
                    let x = s[0] + (cy - s[1]) / (e[1] - s[1]) * (e[0] - s[0]);
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                }
            }
            if x0 <= x1 {
                let from = (x0 - 0.5).ceil().max(0.0) as usize;
                let to = ((x1 - 0.5).ceil().max(0.0) as usize).min(w);
                if from < to {
                    out[y * w + from..y * w + to].fill(true);
                }
            }
            y += 1;
        }
    }
    Ok(())
}

/// The whole flipbook in one texture. `a` and `b` are the layers in order; missing shapes stay dark.
pub fn bake_water_light(a: &[Uim], b: &[Uim]) -> Result<Texture, RenderError> {
    let (tw, th) = (LIGHT_TILE.0 as usize, LIGHT_TILE.1 as usize);
    let (w, h) = (tw * LIGHT_GRID.0 as usize, th * LIGHT_GRID.1 as usize);
    let mut rgba8 = vec![0u8; w * h * 4];
    let mut grid = vec![false; tw * SS * th * SS];
    // DT_CampParamCommon NamiTopA/BScale and OfsPos.
    for (layer, shapes, scale, offset_y) in [(0, a, 0.75, -150.0), (1, b, 1.0, -120.0)] {
        for (i, uim) in shapes.iter().take(WATER_LIGHT_FRAMES as usize).enumerate() {
            grid.fill(false);
            fill(uim, scale, offset_y, tw * SS, th * SS, &mut grid)?;
            let tile = i / 2;
            let (ox, oy) = (tile % LIGHT_GRID.0 as usize * tw, tile / LIGHT_GRID.0 as usize * th);
            for y in 0..th {
                for x in 0..tw {
                    let hits = (0..SS * SS).filter(|s| grid[(y * SS + s / SS) * tw * SS + x * SS + s % SS]).count();
                    rgba8[((oy + y) * w + ox + x) * 4 + i % 2 * 2 + layer] = (hits * 255 / (SS * SS)) as u8;
                }
            }
        }
    }
    Ok(Texture { width: w as u32, height: h as u32, srgb: false, rgba8 })
}

/// The shards as two pictures: the finished frame loses `absorb` (`Blend::Absorb`) and gains `light` (`Blend::Additive`).
/// Together that is the hard light of the game's material.
pub struct Shards {
    pub absorb: Texture,
    pub light: Texture,
}

struct ShardLayer {
    end: [f32; 2],
    turn: f32,
    scale: f32,
}

/// `DT_CampHologramTable.Top`, at the end of the move, where the shards stay.
const SHARD_LAYERS: [ShardLayer; 4] = [
    ShardLayer { end: [0.480181, -0.066665], turn: 1.366063, scale: 0.638096 },
    ShardLayer { end: [0.790477, -0.142856], turn: 0.685719, scale: 0.791542 },
    ShardLayer { end: [0.361901, 0.180954], turn: 2.010696, scale: -0.400304 },
    ShardLayer { end: [0.27619, 0.421227], turn: -0.057142, scale: 0.791596 },
];
const SHARD_GRADIENT_SCALE: f32 = 1.32;
/// Phase of the colour, measured on the footage.
const SHARD_COLOR_OFFSET: f32 = 0.12;
/// `CRV_UI_CampHologram_00` in the colour atlas.
const SHARD_CURVE_ROW: f32 = 10.0;

fn sample(t: &Texture, u: f32, v: f32, wrap: bool) -> [f32; 4] {
    let (w, h) = (t.width as i32, t.height as i32);
    let (x, y) = (u * w as f32 - 0.5, v * h as f32 - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let at = |x: i32, y: i32| {
        let x = if wrap { x.rem_euclid(w) } else { x.clamp(0, w - 1) };
        let i = ((y.clamp(0, h - 1) * w + x) * 4) as usize;
        [0, 1, 2, 3].map(|c| t.rgba8[i + c] as f32 / 255.0)
    };
    let (x0, y0) = (x0 as i32, y0 as i32);
    let (a, b, c, d) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
    [0, 1, 2, 3].map(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy)
}

/// `Pixel_3784b7e0ddd9` of `MB_UI_P_Hologram`, for the Root menu. `masks` are MaskTexA..D, `curve` the colour atlas.
pub fn bake_shards(masks: &[Texture; 4], curve: &Texture, width: u32, height: u32) -> Shards {
    let n = (width * height * 4) as usize;
    let (mut absorb, mut light) = (vec![0u8; n], vec![0u8; n]);
    let turns = SHARD_LAYERS.each_ref().map(|l| (l.turn * std::f32::consts::TAU).sin_cos());
    for y in 0..height {
        for x in 0..width {
            let (u, v) = ((x as f32 + 0.5) / width as f32, (y as f32 + 0.5) / height as f32);
            let mut mask = 0.0f32;
            for ((l, (s, c)), tex) in SHARD_LAYERS.iter().zip(turns).zip(masks) {
                let (px, py) = (u * 16.0 / 9.0 - 8.0 / 9.0 + l.end[0], v - 0.5 + l.end[1]);
                let place = |r: f32| (r + 0.5) / l.scale + 0.5 - 0.5 / l.scale;
                mask = mask.max(sample(tex, place(px * c - py * s), place(px * s + py * c), false)[0]);
            }
            let i = ((y * width + x) * 4) as usize;
            absorb[i + 3] = 255;
            light[i + 3] = 255;
            let m2 = mask * mask;
            if m2 <= 0.0 {
                continue;
            }
            let g = m2 * 0.1 + (u - 1.0 + SHARD_COLOR_OFFSET * 2.0) * SHARD_GRADIENT_SCALE;
            let grad = sample(curve, g, (SHARD_CURVE_ROW + 0.5) / curve.height as f32, true);
            for ch in 0..3 {
                // Hard light with blend b: frame * (1 - |2b - 1|) + max(2b - 1, 0).
                let d = grad[3] * m2 * (grad[ch] - 0.5) * 2.0;
                absorb[i + ch] = (d.abs() * 255.0).round().min(255.0) as u8;
                light[i + ch] = (d.max(0.0) * 255.0).round().min(255.0) as u8;
            }
        }
    }
    let tex = |rgba8| Texture { width, height, srgb: false, rgba8 };
    Shards { absorb: tex(absorb), light: tex(light) }
}
