//! Two ingredients of the Camp menu, prepared once on the CPU so that drawing them costs a texture read:
//! the sunlight on the water (`UIM_UI_Camp_Top_WaterLight_a/b_00..29`, a flipbook of flat shapes) and the glass shards
//! (`MB_UI_P_Hologram`).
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

/// `MB_UI_P_Hologram`, the glass on every Camp screen: up to four masks, each flying to a place of its own and staying
/// there. Hard light of a colour that runs across the screen; `shaders/glass.frag` has the rule.
pub struct ShardLayer {
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub turn: [f32; 2],
    pub scale: f32,
}

pub struct ShardRow {
    /// `ScaleGradient_Holo`.
    pub gradient: f32,
    /// MaskTexA..D; a scale of 0 leaves one out.
    pub layers: [ShardLayer; 4],
    /// Ours: which pieces of each mask belong to which layer of the page, in the order of [`ShardOn`]. Bit n is piece n + 1
    /// of `shard_mask`. Fitted to where the figure rests: a piece goes to the layer that shows most of it.
    pub owned: [[u16; 3]; 4],
}

/// The layers of a page that carry glass. The game lays one sheet over all of them, so a piece runs from his hair over the
/// shadow into the page; here every piece lies in one layer and ends where that ends. Skin and shirt carry none: light on
/// white cannot be seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShardOn {
    /// Hair, jacket and trousers, through which the water shows.
    Dark = 0,
    /// The planes and the title behind him.
    Shapes = 1,
    /// Bare water.
    Water = 2,
}

const fn l(su: f32, sv: f32, eu: f32, ev: f32, r0: f32, r1: f32, scale: f32) -> ShardLayer {
    ShardLayer { start: [su, sv], end: [eu, ev], turn: [r0, r1], scale }
}

/// `DT_CampHologramTable`.
#[rustfmt::skip]
pub mod shard_rows {
    use super::{l, ShardRow};
    pub const TOP: ShardRow = ShardRow { gradient: 1.32, layers: [
        l(0.43, 0.046, 0.480181, -0.066665, 1.366063, 1.366063, 0.638096),
        l(0.73, -0.07, 0.790477, -0.142856, 0.685719, 0.685719, 0.791542),
        l(0.284286, 0.26, 0.361901, 0.180954, 2.010696, 2.010696, -0.400304),
        l(0.22, 0.58, 0.27619, 0.421227, -0.057142, -0.057142, 0.791596),
    ], owned: [[0b110101000, 0b10010, 0], [0b11, 0b100, 0], [0b1101000100011, 0, 0], [0b10001011100, 0b10000000, 0]] };
    pub const SKILL: ShardRow = ShardRow { gradient: 0.98, layers: [
        l(0.48, 0.37, 0.5, 0.35, 0.0, 0.0, 0.4),
        l(0.09, 0.64, 0.1, 0.6, 0.0, 0.0, 0.5),
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(-0.342857, -0.333334, -0.27619, -0.428571, -1.484353, -1.484353, 0.8),
    ], owned: [[0, 0b101000, 0b111010110], [0b10000, 0, 0b1100000], [0, 0, 0], [0, 0b1000000000, 0b10110100000]] };
    pub const ITEM: ShardRow = ShardRow { gradient: 1.0, layers: [
        l(0.95, 0.25, 0.883865, 0.194516, -1.781991, -1.781991, 0.699181),
        l(-0.766037, -0.422657, -0.766037, -0.422657, -1.623981, -1.623981, 0.42024),
        l(-0.23, -0.23, -0.304218, -0.276188, -0.657143, -0.657143, 0.557145),
        l(0.0, 0.39, -0.028573, 0.361905, -0.47619, -0.47619, 0.542857),
    ], owned: [[0, 0b1000000, 0b110000000], [0, 0, 0b111111], [0, 0, 0b1111000011100], [0, 0, 0b1100]] };
    pub const EQUIP: ShardRow = ShardRow { gradient: 2.0, layers: [
        l(-0.5, -0.3, -0.523806, -0.409526, 0.066667, 0.066667, 1.04446),
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(-0.580862, -0.1, -0.580862, -0.142853, 1.989011, 1.989011, 0.514285),
        l(-0.047619, -0.53, -0.047619, -0.561907, -0.730364, -0.730364, 0.752381),
    ], owned: [[0b1111010, 0b100, 0], [0, 0, 0], [0b10001010, 0b1111000000000, 0], [0, 0b1001111, 0]] };
    pub const PERSONA: ShardRow = ShardRow { gradient: 4.0, layers: [
        l(-0.88306, 0.42, -0.88306, 0.380955, 0.304762, 0.304762, 0.494628),
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(-0.656328, 0.36, -0.656328, 0.29524, 0.104761, 0.104761, 0.6),
        l(0.072033, -0.24, 0.072033, -0.257144, 1.099426, 1.099426, 0.627577),
    ], owned: [[0, 0, 0b111111], [0, 0, 0], [0, 0, 0b1111010111101], [0, 0, 0b10111111111]] };
    pub const STATUS: ShardRow = ShardRow { gradient: 1.6, layers: [
        l(-0.01, -0.45, 0.047619, -0.504763, 0.64762, 0.64762, 0.518165),
        l(-1.0, 0.0, -0.838096, -0.009525, 0.533334, 0.533334, 0.490474),
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(-0.6, -0.28, -0.552382, -0.333334, -1.001243, -1.001243, 0.666666),
    ], owned: [[0b110101000, 0, 0], [0b1110, 0, 0], [0, 0, 0], [0b111111001, 0, 0]] };
    pub const QUEST: ShardRow = ShardRow { gradient: 1.8, layers: [
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(-0.742857, 0.12, -0.742857, 0.047618, -1.418432, -1.418432, 0.4),
        l(-0.38, -0.342857, -0.399194, -0.395, -0.961274, -0.961274, 0.7),
    ], owned: [[0, 0, 0], [0, 0, 0], [0b1111010111110, 0, 0], [0b1011111, 0, 0b10100000]] };
    pub const COMMU: ShardRow = ShardRow { gradient: 2.0, layers: [
        l(0.24, -0.142857, 0.2, -0.142857, 3.812147, 3.812147, 0.414286),
        l(0.88, 0.452407, 0.798914, 0.452407, 0.87619, 0.87619, 0.523809),
        l(-0.12, -0.485714, -0.171428, -0.485714, -0.171429, -0.171429, 0.609525),
        l(-0.65, -0.333334, -0.685715, -0.333334, -1.898682, -1.898682, 0.6),
    ], owned: [[0b110101000, 0, 0], [0, 0, 0b11111], [0b1111000000001, 0, 0b110000], [0, 0b1, 0b111111110]] };
    pub const CALENDAR: ShardRow = ShardRow { gradient: 0.05, layers: [
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(-0.5, -0.1, -0.676191, -0.17143, -0.009524, -0.009524, 0.459029),
        l(0.02, -0.4, -0.038095, -0.457142, -0.095238, -0.095238, 0.576193),
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
    ], owned: [[0, 0, 0], [0, 0, 0], [0, 0, 0b1111000001001], [0, 0, 0]] };
    pub const SYSTEM: ShardRow = ShardRow { gradient: 2.232485, layers: [
        l(0.02, -0.17, -0.016996, -0.209523, 0.50476, 0.50476, 0.471428),
        l(0.62, -0.1, 0.5619, -0.152379, 0.838098, 0.838098, 0.371428),
        l(0.36, -0.5, 0.333333, -0.523811, -0.019048, -0.019048, 0.77619),
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
    ], owned: [[0, 0b1111111, 0b110000000], [0, 0b11, 0], [0, 0b10110110, 0], [0, 0, 0]] };
    pub const CONFIG: ShardRow = ShardRow { gradient: 1.0, layers: [
        l(-0.809523, 0.438095, -0.780952, 0.380952, 0.228571, 0.228571, 0.490476),
        l(0.72381, -0.190476, 0.771429, -0.247619, 0.751472, 0.751472, 0.461905),
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(-0.552381, 0.219047, -0.514286, 0.123809, 0.257143, 0.26, 1.0),
    ], owned: [[0b101101, 0, 0], [0, 0b100111, 0], [0, 0, 0], [0b10001011010, 0b101, 0b1110100000]] };
    pub const TUTORIAL: ShardRow = ShardRow { gradient: 0.4, layers: [
        l(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        l(0.644219, 0.333333, 0.691838, 0.247619, 0.485715, 0.485715, 0.6),
        l(-0.75353, -0.628572, -0.715435, -0.657143, 1.633209, 1.633209, 0.6),
        l(-0.44762, -0.209523, -0.419049, -0.27619, 0.009525, 0.009525, 0.7),
    ], owned: [[0, 0, 0], [0, 0b1111111, 0], [0, 0, 0b1100000000000], [0, 0b110110011, 0b1001100]] };
}

/// `CRV_UI_CampHologram_00` in the colour atlas.
const SHARD_CURVE_ROW: u32 = 10;
/// Colours in that row, `CURVE` in `shaders/glass.frag`.
const SHARD_CURVE_COLOURS: u32 = 64;

/// One corner of the glass: place on the page (0 to 1), mask coordinate, and the vertex colour: place on the colour curve
/// (0 to 8 in 16 bits, high byte first) and the pieces wanted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShardVertex {
    pub at: [f32; 2],
    pub uv: [f32; 2],
    /// Place on the curve, then the pieces to draw, each a 16-bit number.
    pub rgba: [u8; 4],
}

/// Mask coordinate of a page: `uv = (p.x * c - p.y * s, p.x * s + p.y * c) + 0.5` with `p = (x * 16 / 9 - 8 / 9 + shift.x,
/// y - 0.5 + shift.y)`, as `[shift.x, shift.y, c, s]`.
fn placed(l: &ShardLayer, rate: f32) -> [f32; 4] {
    let mix = |a: f32, b: f32| a + (b - a) * rate;
    let (s, c) = (mix(l.turn[0], l.turn[1]) * std::f32::consts::TAU).sin_cos();
    [mix(l.start[0], l.end[0]), mix(l.start[1], l.end[1]), c / l.scale, s / l.scale]
}

/// The page-sized quad of mask `layer` for `row` (upper left, lower left, upper right, lower right) with the pieces in
/// `pieces`, or `None` where there are none. `rate` runs from 0 to 1 while the glass flies in; at 1 it stands still.
pub fn shard_quad(row: &ShardRow, layer: usize, pieces: u16, rate: f32) -> Option<[ShardVertex; 4]> {
    let l = &row.layers[layer];
    if l.scale == 0.0 || pieces == 0 {
        return None;
    }
    let [sx, sy, c, s] = placed(l, rate);
    let [p1, p0] = pieces.to_be_bytes();
    Some([[0.0, 0.0], [0.0, 1.0], [1.0, 0.0], [1.0, 1.0]].map(|[u, v]: [f32; 2]| {
        let (px, py) = (u * 16.0 / 9.0 - 8.0 / 9.0 + sx, v - 0.5 + sy);
        // The game starts the curve at (u - 1 + 2 * offset) * gradient; on the footage that is a whole turn everywhere.
        let [hi, lo] = ((u * row.gradient / 8.0 * 65535.0).round() as u16).to_be_bytes();
        ShardVertex { at: [u, v], uv: [px * c - py * s + 0.5, px * s + py * c + 0.5], rgba: [hi, lo, p1, p0] }
    }))
}

/// The glass of his hair and clothes, for `chara_toon.frag`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShardWindow {
    /// Where each mask lies; see `placed`.
    rows: [[f32; 4]; 4],
    /// The pieces of each mask, as whole numbers.
    pieces: [f32; 4],
    /// From the output (0 to 1) to the page: scale, then shift.
    page: [f32; 4],
    /// x = `ShardRow::gradient`.
    gradient: [f32; 4],
}

/// `page` is the rectangle of the page on an output of `out` pixels.
pub fn shard_window(row: &ShardRow, rate: f32, page: [f32; 4], out: (u32, u32)) -> ShardWindow {
    let mut w = ShardWindow { gradient: [row.gradient, 0.0, 0.0, 0.0], ..Default::default() };
    for (i, l) in row.layers.iter().enumerate().filter(|(_, l)| l.scale != 0.0) {
        w.rows[i] = placed(l, rate);
        w.pieces[i] = row.owned[i][ShardOn::Dark as usize] as f32;
    }
    let [x, y, pw, ph] = page;
    w.page = [out.0 as f32 / pw, out.1 as f32 / ph, -x / pw, -y / ph];
    w
}

/// The four textures of `shard_mask` as one: masks in the channels, below them the numbers of the pieces, then the rows
/// `shard_mask` ends with.
pub fn shard_sheet(masks: [&Texture; 4]) -> Result<Texture, RenderError> {
    let (w, rows) = (masks[0].width as usize, masks[0].height as usize);
    if masks.iter().any(|m| (m.width as usize, m.height as usize) != (w, rows)) {
        return Err(RenderError::ShaderInvalid("glass: masks of different sizes".into()));
    }
    let n = w * (rows - 2);
    let channel = |c: usize| (0..n).flat_map(move |i| [0, 1, 2, 3].map(|m: usize| masks[m].rgba8[i * 4 + c]));
    let mut rgba8: Vec<u8> = channel(0).chain(channel(1)).collect();
    rgba8.extend_from_slice(&masks[0].rgba8[n * 4..]);
    Ok(Texture { width: w as u32, height: (rows * 2 - 2) as u32, srgb: false, rgba8 })
}

/// The number of the piece at every pixel, 0 for none. A piece is what hangs together; they count from the one that ends
/// highest on the mask. Two pixels around a piece belong to it too, for its soft edge.
fn pieces_of(mask: &[u8], w: usize) -> Vec<u8> {
    let around = |i: usize| [(i % w > 0).then(|| i - 1), (i % w < w - 1).then_some(i + 1), i.checked_sub(w), (i + w < mask.len()).then_some(i + w)];
    let mut of = vec![0u32; mask.len()];
    let mut last = Vec::new();
    for i in 0..mask.len() {
        if mask[i] <= 5 || of[i] != 0 {
            continue;
        }
        last.push(i);
        let id = last.len();
        let mut open = vec![i];
        of[i] = id as u32;
        while let Some(j) = open.pop() {
            last[id - 1] = last[id - 1].max(j);
            for k in around(j).into_iter().flatten().filter(|&k| mask[k] > 5) {
                if of[k] == 0 {
                    of[k] = id as u32;
                    open.push(k);
                }
            }
        }
    }
    let mut order: Vec<usize> = (0..last.len()).collect();
    order.sort_by_key(|&i| last[i]);
    let mut number = vec![0u8; last.len() + 1];
    for (n, i) in order.into_iter().enumerate() {
        number[i + 1] = (n + 1).min(255) as u8;
    }
    let mut out: Vec<u8> = of.into_iter().map(|i| number[i as usize]).collect();
    for _ in 0..2 {
        let old = out.clone();
        for i in (0..out.len()).filter(|&i| old[i] == 0) {
            out[i] = around(i).into_iter().flatten().map(|k| old[k]).max().unwrap_or(0);
        }
    }
    out
}

/// What the shader reads: the mask (red) with the numbers of its pieces (green), an empty row, and the colours of the glass as the last row. The outermost pixels of the
/// mask are emptied, so that a piece that touches the edge ends there.
pub fn shard_mask(mask: &Texture, curve: &Texture) -> Result<Texture, RenderError> {
    let (w, h) = (mask.width as usize, mask.height as usize);
    if curve.width != SHARD_CURVE_COLOURS || curve.height <= SHARD_CURVE_ROW || mask.width < SHARD_CURVE_COLOURS {
        return Err(RenderError::ShaderInvalid(format!("glass: mask {w}x{h}, colour curve {}x{}", curve.width, curve.height)));
    }
    let red: Vec<u8> = mask.rgba8.chunks_exact(4).enumerate().map(|(i, p)| {
        let edge = i % w == 0 || i % w == w - 1 || i / w == 0 || i / w == h - 1;
        if edge { 0 } else { p[0] }
    }).collect();
    let mut rgba8: Vec<u8> = red.iter().zip(pieces_of(&red, w)).flat_map(|(r, n)| [*r, n, 0, 255]).collect();
    rgba8.resize(w * (h + 1) * 4, 0);
    let row = (SHARD_CURVE_ROW * curve.width * 4) as usize;
    rgba8.extend((0..w).flat_map(|x| {
        let i = row + x % curve.width as usize * 4;
        curve.rgba8[i..i + 4].to_vec()
    }));
    Ok(Texture { width: mask.width, height: mask.height + 2, srgb: false, rgba8 })
}
