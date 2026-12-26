//! Two ingredients of the Camp menu, prepared once on the CPU so that drawing them costs a texture read:
//! the sunlight on the water (`UIM_UI_Camp_Top_WaterLight_a/b_00..29`, a flipbook of flat shapes) and the glass shards
//! that float behind Makoto (`MB_UI_P_Hologram`).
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

/// `MB_UI_P_Hologram`, the glass on every Camp screen: up to four masks, each flying to a place of its own. Hard light of
/// a colour that runs across the screen, given as two items: the frame loses `absorb` and gains `light`.
pub struct ShardLayer {
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub turn: [f32; 2],
    pub scale: f32,
}

pub struct ShardRow {
    /// `ScaleGradient_Holo`.
    pub gradient: f32,
    /// Phase of the colour, measured on the footage where it shows the screen.
    pub color: f32,
    /// MaskTexA..D; a scale of 0 leaves one out.
    pub layers: [ShardLayer; 4],
}

const fn l(su: f32, sv: f32, eu: f32, ev: f32, r0: f32, r1: f32, scale: f32) -> ShardLayer {
    ShardLayer { start: [su, sv], end: [eu, ev], turn: [r0, r1], scale }
}

/// `DT_CampHologramTable`.
#[rustfmt::skip]
pub mod shard_rows {
    use super::{l, ShardRow};
    pub const TOP: ShardRow = ShardRow { gradient: 1.32, color: 0.12, layers: [
        l(0.43, 0.046, 0.480181, -0.066665, 1.366063, 1.366063, 0.638096),
        l(0.73, -0.07, 0.790477, -0.142856, 0.685719, 0.685719, 0.791542),
        l(0.284286, 0.26, 0.361901, 0.180954, 2.010696, 2.010696, -0.400304),
        l(0.22, 0.58, 0.27619, 0.421227, -0.057142, -0.057142, 0.791596),
    ] };
    pub const SKILL: ShardRow = ShardRow { gradient: 0.98, color: 0.5, layers: [
        l(0.48, 0.37, 0.5, 0.35, 0.0, 0.0, 0.4),
        l(0.09, 0.64, 0.1, 0.6, 0.0, 0.0, 0.5),
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(-0.342857, -0.333334, -0.27619, -0.428571, -1.484353, -1.484353, 0.8),
    ] };
    pub const ITEM: ShardRow = ShardRow { gradient: 1.0, color: 0.12, layers: [
        l(0.95, 0.25, 0.883865, 0.194516, -1.781991, -1.781991, 0.699181),
        l(-0.766037, -0.422657, -0.766037, -0.422657, -1.623981, -1.623981, 0.42024),
        l(-0.23, -0.23, -0.304218, -0.276188, -0.657143, -0.657143, 0.557145),
        l(0.0, 0.39, -0.028573, 0.361905, -0.47619, -0.47619, 0.542857),
    ] };
    pub const EQUIP: ShardRow = ShardRow { gradient: 2.0, color: 0.12, layers: [
        l(-0.5, -0.3, -0.523806, -0.409526, 0.066667, 0.066667, 1.04446),
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(-0.580862, -0.1, -0.580862, -0.142853, 1.989011, 1.989011, 0.514285),
        l(-0.047619, -0.53, -0.047619, -0.561907, -0.730364, -0.730364, 0.752381),
    ] };
    pub const PERSONA: ShardRow = ShardRow { gradient: 4.0, color: 0.12, layers: [
        l(-0.88306, 0.42, -0.88306, 0.380955, 0.304762, 0.304762, 0.494628),
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(-0.656328, 0.36, -0.656328, 0.29524, 0.104761, 0.104761, 0.6),
        l(0.072033, -0.24, 0.072033, -0.257144, 1.099426, 1.099426, 0.627577),
    ] };
    pub const STATUS: ShardRow = ShardRow { gradient: 1.6, color: 0.24, layers: [
        l(-0.01, -0.45, 0.047619, -0.504763, 0.64762, 0.64762, 0.518165),
        l(-1.0, 0.0, -0.838096, -0.009525, 0.533334, 0.533334, 0.490474),
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(-0.6, -0.28, -0.552382, -0.333334, -1.001243, -1.001243, 0.666666),
    ] };
    pub const QUEST: ShardRow = ShardRow { gradient: 1.8, color: 0.22, layers: [
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(-0.742857, 0.12, -0.742857, 0.047618, -1.418432, -1.418432, 0.4),
        l(-0.38, -0.342857, -0.399194, -0.395, -0.961274, -0.961274, 0.7),
    ] };
    pub const COMMU: ShardRow = ShardRow { gradient: 2.0, color: 0.12, layers: [
        l(0.24, -0.142857, 0.2, -0.142857, 3.812147, 3.812147, 0.414286),
        l(0.88, 0.452407, 0.798914, 0.452407, 0.87619, 0.87619, 0.523809),
        l(-0.12, -0.485714, -0.171428, -0.485714, -0.171429, -0.171429, 0.609525),
        l(-0.65, -0.333334, -0.685715, -0.333334, -1.898682, -1.898682, 0.6),
    ] };
    pub const CALENDAR: ShardRow = ShardRow { gradient: 0.05, color: 0.12, layers: [
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(-0.5, -0.1, -0.676191, -0.17143, -0.009524, -0.009524, 0.459029),
        l(0.02, -0.4, -0.038095, -0.457142, -0.095238, -0.095238, 0.576193),
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
    ] };
    pub const SYSTEM: ShardRow = ShardRow { gradient: 2.232485, color: 0.051, layers: [
        l(0.02, -0.17, -0.016996, -0.209523, 0.50476, 0.50476, 0.471428),
        l(0.62, -0.1, 0.5619, -0.152379, 0.838098, 0.838098, 0.371428),
        l(0.36, -0.5, 0.333333, -0.523811, -0.019048, -0.019048, 0.77619),
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
    ] };
    pub const CONFIG: ShardRow = ShardRow { gradient: 1.0, color: 0.12, layers: [
        l(-0.809523, 0.438095, -0.780952, 0.380952, 0.228571, 0.228571, 0.490476),
        l(0.72381, -0.190476, 0.771429, -0.247619, 0.751472, 0.751472, 0.461905),
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(-0.552381, 0.219047, -0.514286, 0.123809, 0.257143, 0.26, 1.0),
    ] };
    pub const TUTORIAL: ShardRow = ShardRow { gradient: 0.4, color: 0.5, layers: [
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(0.644219, 0.333333, 0.691838, 0.247619, 0.485715, 0.485715, 0.6),
        l(-0.75353, -0.628572, -0.715435, -0.657143, 1.633209, 1.633209, 0.6),
        l(-0.44762, -0.209523, -0.419049, -0.27619, 0.009525, 0.009525, 0.7),
    ] };
}

/// `CRV_UI_CampHologram_00` in the colour atlas.
const SHARD_CURVE_ROW: f32 = 10.0;
/// Strips the screen is cut into, so that the colour can run across.
const SHARD_STRIPS: usize = 48;

/// One corner of a strip: place (0 to 1), mask coordinate, what the frame loses and gains (0 to 1).
pub struct ShardVertex {
    pub at: [f32; 2],
    pub uv: [f32; 2],
    pub absorb: [f32; 3],
    pub light: [f32; 3],
}

fn sample(t: &Texture, u: f32, v: f32) -> [f32; 4] {
    let (w, h) = (t.width as i32, t.height as i32);
    let (x, y) = (u * w as f32 - 0.5, v * h as f32 - 0.5);
    let at = |x: i32| {
        let i = (((y.round() as i32).clamp(0, h - 1) * w + x.rem_euclid(w)) * 4) as usize;
        [0, 1, 2, 3].map(|c| t.rgba8[i + c] as f32 / 255.0)
    };
    let (a, b, f) = (at(x.floor() as i32), at(x.floor() as i32 + 1), x - x.floor());
    [0, 1, 2, 3].map(|i| a[i] * (1.0 - f) + b[i] * f)
}

/// The strips of mask `layer` for `row`, top and bottom corner in turn, or `None` where the row leaves it out.
/// `rate` runs from 0 to 1 while the glass flies in. After that `drift` seconds let every piece float a little by itself.
pub fn shard_strip(row: &ShardRow, layer: usize, curve: &Texture, rate: f32, drift: f32) -> Option<Vec<ShardVertex>> {
    let l = &row.layers[layer];
    if l.scale == 0.0 {
        return None;
    }
    let mix = |a: [f32; 2]| a[0] + (a[1] - a[0]) * rate;
    let wave = |period: f32, phase: f32| (drift * std::f32::consts::TAU / period + phase).sin() - phase.sin();
    let k = layer as f32;
    let shift = [mix([l.start[0], l.end[0]]) + 0.009 * wave(11.0 + 2.3 * k, k * 1.7), mix([l.start[1], l.end[1]]) + 0.014 * wave(8.0 + 1.9 * k, k * 2.6)];
    let (s, c) = ((mix(l.turn) + 0.004 * wave(14.0 + 3.1 * k, k)) * std::f32::consts::TAU).sin_cos();
    let mut out = Vec::with_capacity((SHARD_STRIPS + 1) * 2);
    for i in 0..=SHARD_STRIPS {
        let u = i as f32 / SHARD_STRIPS as f32;
        let grad = sample(curve, (u - 1.0 + row.color * 2.0) * row.gradient, (SHARD_CURVE_ROW + 0.5) / curve.height as f32);
        // Hard light with blend b: frame * (1 - |2b - 1|) + max(2b - 1, 0).
        let d = [0, 1, 2].map(|ch| grad[3] * (grad[ch] - 0.5) * 2.0);
        for v in [0.0, 1.0] {
            let (px, py) = (u * 16.0 / 9.0 - 8.0 / 9.0 + shift[0], v - 0.5 + shift[1]);
            let place = |r: f32| (r + 0.5) / l.scale + 0.5 - 0.5 / l.scale;
            out.push(ShardVertex { at: [u, v], uv: [place(px * c - py * s), place(px * s + py * c)], absorb: d.map(f32::abs), light: d.map(|x| x.max(0.0)) });
        }
    }
    Some(out)
}

/// The mask as the blend needs it: its square, in every channel. The outermost pixels are emptied, because the sampler
/// repeats them without end and a piece that touches the edge would become a beam across the screen.
pub fn shard_mask(mask: &Texture) -> Texture {
    let (w, h) = (mask.width as usize, mask.height as usize);
    let rgba8 = mask.rgba8.chunks_exact(4).enumerate().flat_map(|(i, p)| {
        let edge = i % w == 0 || i % w == w - 1 || i / w == 0 || i / w == h - 1;
        let m = if edge { 0 } else { (p[0] as u32 * p[0] as u32 / 255) as u8 };
        [m, m, m, 255]
    }).collect();
    Texture { width: mask.width, height: mask.height, srgb: false, rgba8 }
}
