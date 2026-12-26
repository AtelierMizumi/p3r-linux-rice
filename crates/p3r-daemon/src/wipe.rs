//! Drops of water that open one screen onto the next, as the Camp menu of the game does.
//!
//! Read off footage `4d6x1CIgLSc` at 60 fps. Into a screen (frames 584 to 608): blue runs over the old screen from
//! the left behind a wavy edge, and one uneven drop grows beside the chosen word, slowly first. Back to Root (797 to
//! 812): two drops, on Makoto's face and at the top right. Opening (138 to 162): foam over the world.
//! The times are a little shorter than the game's: this menu is opened many times a day.
use p3r_data::Texture;
use p3r_render::{Blend, StencilMode, UiItem, UiVertex};
use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::policy::Screen;

/// Marks what the drops have opened. The screens themselves use small numbers.
pub const WIPE_STENCIL: u32 = 200;
const POINTS: u32 = 96;
const FOAM: [u8; 4] = [169, 240, 255, 255];
const FOAM_PALE: [u8; 4] = [206, 247, 255, 255];
const FOAM_DEEP: [u8; 4] = [64, 196, 250, 255];
/// White becomes the blue of the game's wash, dark stays dark.
const WASH: [u8; 4] = [0, 110, 255, 255];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WipeKind {
    /// The menu over the desktop.
    Open,
    /// The desktop back through the menu.
    Close,
    /// Deeper into the menu.
    Into,
    /// One step back.
    Back,
}

impl WipeKind {
    pub fn between(from: Screen, to: Screen) -> WipeKind {
        match (from, to) {
            (_, Screen::Root) | (Screen::Config | Screen::Shortcuts, Screen::System) => WipeKind::Back,
            _ => WipeKind::Into,
        }
    }

    pub fn duration(self) -> Duration {
        Duration::from_millis(match self {
            WipeKind::Open => 420,
            WipeKind::Close => 260,
            WipeKind::Into => 330,
            WipeKind::Back => 270,
        })
    }

    /// How far a drop reaches at the end, in distances to its farthest corner. Two drops share the way.
    fn reach(self) -> f32 {
        match self {
            WipeKind::Back => 0.8,
            WipeKind::Open | WipeKind::Close => 0.95,
            WipeKind::Into => 1.25,
        }
    }

    /// Centre in shares of the output, and the share of the time after which the drop appears.
    fn drops(self) -> &'static [([f32; 2], f32)] {
        match self {
            WipeKind::Open => &[([0.56, 0.34], 0.0), ([0.24, 0.66], 0.16), ([0.86, 0.74], 0.24)],
            WipeKind::Close => &[([0.5, 0.5], 0.0), ([0.16, 0.24], 0.12), ([0.84, 0.8], 0.12)],
            WipeKind::Into => &[([0.32, 0.4], 0.2)],
            WipeKind::Back => &[([0.18, 0.84], 0.0), ([0.72, 0.18], 0.0)],
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Wipe {
    pub kind: WipeKind,
    pub start: Instant,
}

impl Wipe {
    pub fn new(kind: WipeKind, start: Instant) -> Wipe {
        Wipe { kind, start }
    }

    pub fn end(&self) -> Instant {
        self.start + self.kind.duration()
    }

    /// 0 at the start, 1 when nothing of the old picture is left.
    pub fn progress(&self, now: Instant) -> f32 {
        (now.saturating_duration_since(self.start).as_secs_f32() / self.kind.duration().as_secs_f32()).min(1.0)
    }

    /// Drawn after the picture that stays. `old` is the kept frame for `Into` and `Back`; opening and closing cut
    /// through to the desktop instead.
    pub fn items(&self, now: Instant, out: (u32, u32), white: &Arc<Texture>, old: Option<u64>) -> Vec<UiItem> {
        let p = self.progress(now);
        let size = [out.0 as f32, out.1 as f32];
        let holes: Vec<Vec<[f32; 2]>> = self.kind.drops().iter().enumerate().filter_map(|(i, d)| drop_outline(*d, self.kind.reach(), i, p, size)).collect();
        let solid = |mesh: Mesh, rgba, blend, stencil| UiItem {
            vertices: mesh.0.into_iter().map(|pos| UiVertex { pos, uv: [0.5, 0.5], rgba }).collect(),
            indices: mesh.1,
            texture: white.clone(),
            texture_id: None,
            blend,
            stencil,
        };
        let outside = StencilMode::TestNotEqual(WIPE_STENCIL);
        let mut items: Vec<UiItem> = holes.iter().map(|h| solid(fan(h), [0; 4], Blend::Alpha, StencilMode::WriteRef(WIPE_STENCIL))).collect();
        match self.kind {
            WipeKind::Open => {
                items.push(solid(rect(size), [0; 4], Blend::Erase, outside));
                items.extend(self.foam(p, size).into_iter().map(|(m, c)| solid(m, c, Blend::Alpha, outside)));
                items.extend(self.columns(p, size).into_iter().map(|(m, c)| solid(m, c, Blend::Alpha, StencilMode::None)));
            }
            WipeKind::Close => {
                items.extend(self.foam(p, size).into_iter().map(|(m, c)| solid(m, c, Blend::Alpha, outside)));
                items.extend(holes.iter().map(|h| solid(fan(h), [0; 4], Blend::Erase, StencilMode::None)));
            }
            WipeKind::Into | WipeKind::Back => {
                let Some(id) = old else { return Vec::new() };
                let kept = |mesh: Mesh, rgba| UiItem {
                    vertices: mesh.0.into_iter().map(|pos| UiVertex { pos, uv: [pos[0] / size[0], pos[1] / size[1]], rgba }).collect(),
                    indices: mesh.1,
                    texture: white.clone(),
                    texture_id: Some(id),
                    blend: Blend::Alpha,
                    stencil: outside,
                };
                items.push(kept(rect(size), [255; 4]));
                if self.kind == WipeKind::Into {
                    items.push(kept(wash(p, size), WASH));
                }
            }
        }
        items
    }

    /// Ragged foam around the drops, and splashes thrown ahead of it.
    fn foam(&self, p: f32, size: [f32; 2]) -> Vec<(Mesh, [u8; 4])> {
        let mut out = Vec::new();
        let drops = self.kind.drops();
        for (width, colour) in [(1.0, FOAM_DEEP), (0.72, FOAM)] {
            for (i, d) in drops.iter().enumerate() {
                let Some(r) = drop_radius(*d, self.kind.reach(), p, size) else { continue };
                let c = [d.0[0] * size[0], d.0[1] * size[1]];
                out.push((fan(&foam_outline(c, r, width, i as f32 * 2.7 + p)), colour));
            }
        }
        for (i, d) in drops.iter().enumerate() {
            let Some(r) = drop_radius(*d, self.kind.reach(), p, size) else { continue };
            for k in 0..14 {
                let seed = (i * 14 + k) as f32;
                let turn = seed * 2.399 + i as f32;
                let away = r * (1.35 + 0.55 * (seed * 1.7).sin().abs()) + size[1] * 0.03;
                let at = [d.0[0] * size[0] + turn.cos() * away, d.0[1] * size[1] + turn.sin() * away];
                // Most are small, a few are not.
                let radius = size[1] * (0.006 + 0.034 * (seed * 2.3).cos().abs().powi(3)) * (1.0 - p).sqrt();
                out.push((fan(&outline(at, radius, seed, 0.25)), if k % 3 == 0 { FOAM_DEEP } else { FOAM }));
            }
        }
        out
    }

    /// Water that pours down over the opened menu and thins out.
    fn columns(&self, p: f32, [w, h]: [f32; 2]) -> Vec<(Mesh, [u8; 4])> {
        const ROWS: u32 = 40;
        // Place, width and lean in shares of the width, and how early each one falls.
        [(0.36, 0.05, 0.05, 0.0), (0.5, 0.075, -0.02, 0.06), (0.63, 0.035, -0.07, 0.02), (0.74, 0.06, -0.1, 0.1)]
            .iter()
            .enumerate()
            .filter_map(|(n, &(x, wide, lean, late))| {
                let t = ((p - 0.12 - late) / (0.88 - late)).max(0.0);
                let thin = 1.0 - t;
                if t <= 0.0 || thin <= 0.0 {
                    return None;
                }
                let tip = (t * 2.6).min(1.15);
                let mut v = Vec::new();
                for i in 0..=ROWS {
                    let y = i as f32 / ROWS as f32;
                    let s = n as f32 * 2.1;
                    let middle = x + lean * y * tip + 0.006 * (y * 9.0 + s).sin();
                    let body = (1.0 - y).powf(0.55) * (1.0 + 0.35 * (y * 13.0 + s + p * 5.0).sin() * (y * 5.0 + s).cos());
                    let half = 0.5 * wide * thin.powf(0.7) * body;
                    v.push([(middle - half) * w, y * tip * h]);
                    v.push([(middle + half) * w, y * tip * h]);
                }
                Some(((v, strip(ROWS)), if n % 2 == 0 { FOAM } else { FOAM_PALE }))
            })
            .collect()
    }
}

type Mesh = (Vec<[f32; 2]>, Vec<u32>);

/// Slow, then fast.
fn drop_radius((centre, delay): ([f32; 2], f32), reach: f32, p: f32, size: [f32; 2]) -> Option<f32> {
    let t = (p - delay) / (1.0 - delay);
    if t <= 0.0 {
        return None;
    }
    let far = |i: usize| centre[i].max(1.0 - centre[i]) * size[i];
    Some(far(0).hypot(far(1)) * reach * t.powf(1.8))
}

fn drop_outline(drop: ([f32; 2], f32), reach: f32, index: usize, p: f32, size: [f32; 2]) -> Option<Vec<[f32; 2]>> {
    let r = drop_radius(drop, reach, p, size)?;
    Some(outline([drop.0[0] * size[0], drop.0[1] * size[1]], r, index as f32 * 1.9 + p * 2.0, 0.07))
}

/// A circle that is not quite one. The waves add up to at most `wave` of the radius.
fn outline(c: [f32; 2], r: f32, phase: f32, wave: f32) -> Vec<[f32; 2]> {
    (0..POINTS)
        .map(|i| {
            let a = TAU * i as f32 / POINTS as f32;
            let k = r * (1.0 + wave * (0.5 * (2.0 * a + phase).sin() + 0.3 * (3.0 * a - 1.3 * phase).sin() + 0.2 * (5.0 * a + 2.1 * phase).sin()));
            [c[0] + a.cos() * k, c[1] + a.sin() * k]
        })
        .collect()
}

/// Round lobes of uneven size: thin in places, thick in others.
fn foam_outline(c: [f32; 2], r: f32, width: f32, phase: f32) -> Vec<[f32; 2]> {
    const FINE: u32 = POINTS * 3;
    (0..FINE)
        .map(|i| {
            let a = TAU * i as f32 / FINE as f32;
            let thick = 0.5 + 0.5 * (2.0 * a + phase).sin() * (3.0 * a - phase).cos();
            let lobes = 0.55 * (4.5 * a + phase).sin().abs() + 0.3 * (9.0 * a - 2.0 * phase).sin().abs() + 0.15 * (17.0 * a).sin().abs();
            let k = r * (1.05 + width * (0.06 + 0.42 * thick * lobes));
            [c[0] + a.cos() * k, c[1] + a.sin() * k]
        })
        .collect()
}

/// Every outline here is seen whole from the mean of its points.
fn fan(o: &[[f32; 2]]) -> Mesh {
    let n = o.len() as u32;
    let sum = o.iter().fold([0.0, 0.0], |s, p| [s[0] + p[0], s[1] + p[1]]);
    let mut v = vec![[sum[0] / n as f32, sum[1] / n as f32]];
    v.extend_from_slice(o);
    (v, (0..n).flat_map(|i| [0, 1 + i, 1 + (i + 1) % n]).collect())
}

fn rect([w, h]: [f32; 2]) -> Mesh {
    (vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]], vec![0, 1, 2, 0, 2, 3])
}

/// The blue that runs in from the left; it has passed the right side at 60 % of the time.
fn wash(p: f32, [w, h]: [f32; 2]) -> Mesh {
    const ROWS: u32 = 48;
    let edge = w * (1.3 * (p / 0.6).min(1.0) - 0.15);
    let mut v = Vec::new();
    for i in 0..=ROWS {
        let y = i as f32 / ROWS as f32;
        let x = edge + w * 0.05 * ((y * 5.0 + p * 6.0).sin() + 0.5 * (y * 11.0 - p * 9.0).sin());
        v.push([0.0, y * h]);
        v.push([x.max(0.0), y * h]);
    }
    (v, strip(ROWS))
}

/// Triangles between a left and a right point per row.
fn strip(rows: u32) -> Vec<u32> {
    (0..rows).flat_map(|i| { let k = i * 2; [k, k + 1, k + 2, k + 1, k + 3, k + 2] }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3r_render::{Policy, Renderer};
    use p3r_ui::CampScreenKind;

    const OUT: (u32, u32) = (320, 180);
    const KINDS: [WipeKind; 4] = [WipeKind::Open, WipeKind::Close, WipeKind::Into, WipeKind::Back];

    fn white() -> Arc<Texture> {
        Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] })
    }

    #[test]
    fn no_screen_uses_the_mark_of_the_drops() {
        let used = [0, 1, crate::screens::PLATE_STENCIL];
        assert!(!used.contains(&WIPE_STENCIL), "{used:?}");
    }

    #[test]
    fn deeper_is_one_drop_and_back_is_two() {
        let equip = Screen::Camp(CampScreenKind::Equip);
        assert_eq!(WipeKind::between(Screen::Root, equip), WipeKind::Into);
        assert_eq!(WipeKind::between(Screen::System, Screen::Config), WipeKind::Into);
        assert_eq!(WipeKind::between(equip, Screen::Root), WipeKind::Back);
        assert_eq!(WipeKind::between(Screen::Config, Screen::System), WipeKind::Back);
        assert_eq!((WipeKind::Into.drops().len(), WipeKind::Back.drops().len()), (1, 2));
    }

    #[test]
    fn drops_only_grow_and_cover_the_whole_screen_at_the_end() {
        for size in [[1920.0, 1080.0], [1200.0, 1920.0], [3440.0, 1440.0]] {
            for kind in KINDS {
                let d = kind.drops()[0];
                let radii: Vec<f32> = (0..=20).map(|i| drop_radius(d, kind.reach(), i as f32 / 20.0, size).unwrap_or(0.0)).collect();
                assert!(radii.windows(2).all(|w| w[1] >= w[0]), "{kind:?}");
                // Centre and the smallest distance of each finished outline from it.
                let done: Vec<([f32; 2], f32)> = kind.drops().iter().enumerate().map(|(i, d)| {
                    let c = [d.0[0] * size[0], d.0[1] * size[1]];
                    (c, drop_outline(*d, kind.reach(), i, 1.0, size).unwrap().iter().map(|p| (p[0] - c[0]).hypot(p[1] - c[1])).fold(f32::MAX, f32::min))
                }).collect();
                for i in 0..=20 {
                    for j in 0..=20 {
                        let at = [size[0] * i as f32 / 20.0, size[1] * j as f32 / 20.0];
                        assert!(done.iter().any(|(c, r)| (at[0] - c[0]).hypot(at[1] - c[1]) < *r), "{kind:?} {size:?} {at:?}");
                    }
                }
            }
        }
    }

    /// Alpha and colour of a red screen under each wipe, halfway and at both ends.
    #[test]
    fn the_desktop_shows_exactly_where_the_menu_is_not() {
        let _alone = crate::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(r) = Renderer::new(Policy::intel_igpu()) else {
            assert!(std::env::var_os("P3R_REQUIRE_GPU").is_none(), "no GPU");
            return;
        };
        let t0 = Instant::now();
        let screen = UiItem {
            vertices: rect([320.0, 180.0]).0.into_iter().map(|pos| UiVertex { pos, uv: [0.5; 2], rgba: [255, 0, 0, 255] }).collect(),
            indices: vec![0, 1, 2, 0, 2, 3],
            texture: white(),
            texture_id: None,
            blend: Blend::Alpha,
            stencil: StencilMode::None,
        };
        let share_clear = |kind: WipeKind, p: f32| {
            let mut items = vec![screen.clone()];
            items.extend(Wipe::new(kind, t0).items(t0 + kind.duration().mul_f32(p), OUT, &white(), None));
            let img = r.draw_ui(OUT.0, OUT.1, [0.0, 0.0, 0.0, 1.0], &items).unwrap();
            img.rgba.chunks(4).filter(|c| c[3] < 0.5).count() as f32 / (OUT.0 * OUT.1) as f32
        };
        assert!(share_clear(WipeKind::Open, 0.0) > 0.999, "nothing of the menu yet");
        assert!((0.1..0.9).contains(&share_clear(WipeKind::Open, 0.4)));
        assert_eq!(share_clear(WipeKind::Open, 1.0), 0.0, "all of the menu");
        assert_eq!(share_clear(WipeKind::Close, 0.0), 0.0);
        assert!((0.1..0.9).contains(&share_clear(WipeKind::Close, 0.5)));
        assert_eq!(share_clear(WipeKind::Close, 1.0), 1.0);
    }

    #[test]
    fn the_old_screen_is_kept_outside_the_drop_and_gone_at_the_end() {
        let _alone = crate::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(r) = Renderer::new(Policy::intel_igpu()) else {
            assert!(std::env::var_os("P3R_REQUIRE_GPU").is_none(), "no GPU");
            return;
        };
        let t0 = Instant::now();
        let full = |rgba| UiItem {
            vertices: rect([320.0, 180.0]).0.into_iter().map(|pos| UiVertex { pos, uv: [0.5; 2], rgba }).collect(),
            indices: vec![0, 1, 2, 0, 2, 3],
            texture: white(),
            texture_id: None,
            blend: Blend::Alpha,
            stencil: StencilMode::None,
        };
        let kept = r.keep_ui(901, OUT.0, OUT.1, &[full([255, 0, 0, 255])]).unwrap();
        for kind in [WipeKind::Into, WipeKind::Back] {
            let green = |p: f32| {
                let mut items = vec![full([0, 255, 0, 255])];
                items.extend(Wipe::new(kind, t0).items(t0 + kind.duration().mul_f32(p), OUT, &white(), Some(kept.id())));
                let img = r.draw_ui(OUT.0, OUT.1, [0.0, 0.0, 0.0, 1.0], &items).unwrap();
                assert!(img.rgba.chunks(4).all(|c| c[3] > 0.99), "{kind:?}: no hole to the desktop");
                img.rgba.chunks(4).filter(|c| c[1] > 0.9).count() as f32 / (OUT.0 * OUT.1) as f32
            };
            assert_eq!(green(0.0), 0.0, "{kind:?}");
            assert!((0.05..0.95).contains(&green(0.6)), "{kind:?}");
            assert_eq!(green(1.0), 1.0, "{kind:?}");
        }
    }
}
