//! The water that opens one screen onto the next, with the game's own shapes.
//!
//! - **Opening:** ten pictures of foam (`SPR_UI_Camp` 140 to 149) over five masks (`In_Mask_00` to `In_Mask_04` of
//!   `PLG_UI_Camp`). Inside the mask is the menu, outside it the world.
//! - **Into a page:** `Wipe_In_Mask_A` grows with the old picture in it, larger and blue; `Wipe_In_Mask_B` grows in
//!   that with the new page. Both turn as they grow.
//! - **Back:** two plain circles, on Makoto's face and at the top right.
//! - **Closing** is in no footage. It uses the circles of the way back: that is the game's way of leaving.
//!
//! Times, places and sizes were fitted to footage `4d6x1CIgLSc` on 2026-12-28 (opening: frames 138 to 171; into:
//! 251, 587 and 857; back: 500 and 797), see `docs/superpowers/specs/2026-12-22-look-and-motion-design.md`.
use p3r_data::{Plg, Spr, Texture};
use p3r_render::{Blend, StencilMode, UiItem, UiVertex};
use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::app::AppError;
use crate::policy::Screen;
use crate::screens::{RootVfxAssets, CANVAS};

/// Marks what the drops have opened. The screens themselves use small numbers.
pub const WIPE_STENCIL: u32 = 200;
const FPS: f32 = 60.0;
/// First frame of each foam picture. The second one is never seen in the footage, which drops frames there; it stands
/// halfway between its neighbours.
const FOAM_AT: [f32; 10] = [0.0, 0.5, 1.0, 4.0, 5.0, 6.0, 10.0, 14.0, 20.0, 25.0];
/// Multiplied with the old picture: white becomes this blue, red becomes black.
const WASH: [u8; 4] = [0, 110, 255, 255];
/// How much larger the old picture is in the blue, about the middle of the screen.
const WASH_ZOOM: f32 = 1.4;
/// Where both drops of `Into` grow, on the canvas of the game.
const DROP: [f32; 2] = [623.0, 420.0];
/// Centre and final radius of the circles of `Back`.
const CIRCLES: [([f32; 2], f32); 2] = [([437.0, 1004.0], 1200.0), ([1396.0, 92.0], 1650.0)];
const POINTS: u32 = 96;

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
    /// Parts of the menu are see-through while this wipe runs.
    pub fn shows_desktop(self) -> bool {
        matches!(self, WipeKind::Open | WipeKind::Close)
    }

    pub fn between(from: Screen, to: Screen) -> WipeKind {
        match (from, to) {
            (_, Screen::Root) | (Screen::Config | Screen::Shortcuts, Screen::System) => WipeKind::Back,
            _ => WipeKind::Into,
        }
    }

    pub fn duration(self) -> Duration {
        Duration::from_secs_f32(self.frames() / FPS)
    }

    fn frames(self) -> f32 {
        match self {
            WipeKind::Open => 34.0,
            WipeKind::Into => 24.0,
            WipeKind::Back | WipeKind::Close => 16.0,
        }
    }
}

/// One picture of the foam: the sheet, its number in the renderer and `U0, V0, U1, V1`.
#[derive(Debug, Clone)]
pub struct Foam {
    pub texture: Arc<Texture>,
    pub id: u64,
    pub uv: [f32; 4],
}

/// The shapes of the game.
#[derive(Debug, Clone)]
pub struct WipeArt {
    /// What the first five pictures of foam have opened, on the canvas.
    masks: Vec<Mesh>,
    wash: Mesh,
    page: Mesh,
    foam: Vec<Foam>,
}

impl WipeArt {
    pub fn load(plg: &Plg, spr: &Spr, vfx: &RootVfxAssets) -> Result<WipeArt, AppError> {
        let mesh = |name: &str| -> Result<Mesh, AppError> {
            let p = plg.polygon(name).ok_or_else(|| AppError::Pack(format!("PLG_UI_Camp has no {name}")))?;
            Ok((p.vertices.iter().map(|v| [v[0], v[1]]).collect(), p.indices.clone()))
        };
        Ok(WipeArt {
            masks: (0..5).map(|i| mesh(&format!("In_Mask_{i:02}"))).collect::<Result<_, _>>()?,
            wash: mesh("Wipe_In_Mask_A")?,
            page: mesh("Wipe_In_Mask_B")?,
            foam: (0..FOAM_AT.len()).map(|i| vfx.foam(spr, i)).collect::<Result<_, _>>()?,
        })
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

    /// Drawn after the picture that stays. `old` is the kept frame for `Into` and `Back`; opening and closing cut
    /// through to the desktop instead.
    pub fn items(&self, now: Instant, out: (u32, u32), art: &WipeArt, white: &Arc<Texture>, old: Option<u64>) -> Vec<UiItem> {
        if now >= self.end() {
            return Vec::new();
        }
        let frame = now.saturating_duration_since(self.start).as_secs_f32() * FPS;
        let size = [out.0 as f32, out.1 as f32];
        let flat = |mesh: Mesh, blend, stencil| UiItem {
            vertices: mesh.0.into_iter().map(|pos| UiVertex { pos, uv: [0.5, 0.5], rgba: [0; 4] }).collect(),
            indices: mesh.1,
            texture: white.clone(),
            texture_id: None,
            blend,
            stencil,
        };
        let opened = |mesh: Mesh| flat(mesh, Blend::Alpha, StencilMode::WriteRef(WIPE_STENCIL));
        let outside = StencilMode::TestNotEqual(WIPE_STENCIL);
        // The old picture, `zoom` times larger about the middle, where nothing is opened yet.
        let kept = |id: u64, mesh: Mesh, zoom: f32, rgba| UiItem {
            vertices: mesh
                .0
                .into_iter()
                .map(|pos| UiVertex { pos, uv: [0, 1].map(|i| (pos[i] / size[i] - 0.5) / zoom + 0.5), rgba })
                .collect(),
            indices: mesh.1,
            texture: white.clone(),
            texture_id: Some(id),
            blend: Blend::Alpha,
            stencil: outside,
        };
        match self.kind {
            WipeKind::Open => {
                let shown = foam_at(frame);
                let mut items = Vec::new();
                if let Some(mask) = art.masks.get(shown) {
                    items.push(opened(placed(mask, |p| [p[0] / CANVAS[0] * size[0], p[1] / CANVAS[1] * size[1]])));
                    items.push(flat(rect(size), Blend::Erase, outside));
                }
                if let Some(f) = art.foam.get(shown) {
                    let [u0, v0, u1, v1] = f.uv;
                    let (pos, indices) = rect(size);
                    items.push(UiItem {
                        vertices: pos.into_iter().zip([[u0, v0], [u1, v0], [u1, v1], [u0, v1]]).map(|(pos, uv)| UiVertex { pos, uv, rgba: [255; 4] }).collect(),
                        indices,
                        texture: f.texture.clone(),
                        texture_id: Some(f.id),
                        blend: Blend::Alpha,
                        stencil: StencilMode::None,
                    });
                }
                items
            }
            WipeKind::Close => circles(frame, size).into_iter().map(|c| flat(c, Blend::Erase, StencilMode::None)).collect(),
            WipeKind::Back => {
                let Some(id) = old else { return Vec::new() };
                let mut items: Vec<UiItem> = circles(frame, size).into_iter().map(opened).collect();
                items.push(kept(id, rect(size), 1.0, [255; 4]));
                items
            }
            WipeKind::Into => {
                let Some(id) = old else { return Vec::new() };
                vec![
                    opened(drop(&art.page, page_scale(frame), size)),
                    kept(id, rect(size), 1.0, [255; 4]),
                    kept(id, drop(&art.wash, wash_scale(frame), size), WASH_ZOOM, WASH),
                ]
            }
        }
    }
}

type Mesh = (Vec<[f32; 2]>, Vec<u32>);

fn foam_at(frame: f32) -> usize {
    FOAM_AT.iter().rposition(|at| frame >= *at).unwrap_or(0)
}

/// Fast, then slower.
fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(2)
}

/// Size of the blue drop: within 0.05 of the footage at every frame that shows its edge.
fn wash_scale(frame: f32) -> f32 {
    2.6 * ease_out((frame + 0.2) / 20.0)
}

/// Size of the drop with the new page. It starts four frames later, slowly.
fn page_scale(frame: f32) -> f32 {
    let t = (frame - 4.0).max(0.0);
    0.05 * t + 0.00027 * t.powi(3)
}

/// How much larger than the canvas something round has to be to cover this output too.
fn cover(size: [f32; 2]) -> f32 {
    (size[0] / CANVAS[0]).max(size[1] / CANVAS[1])
}

/// A mask of the game about its own origin, turning as it grows; upright at its own size.
fn drop(mesh: &Mesh, scale: f32, size: [f32; 2]) -> Mesh {
    let (sin, cos) = (0.755 * (scale - 1.0)).sin_cos();
    let k = scale * cover(size);
    let at = [DROP[0] / CANVAS[0] * size[0], DROP[1] / CANVAS[1] * size[1]];
    placed(mesh, |[x, y]| [at[0] + k * (x * cos - y * sin), at[1] + k * (x * sin + y * cos)])
}

fn circles(frame: f32, size: [f32; 2]) -> Vec<Mesh> {
    // Eleven steps of about three frames; the page is there before they are over.
    let grown = ease_out((1.0 + (frame - 1.0) / 3.1) / 11.0);
    CIRCLES
        .iter()
        .map(|(c, r)| {
            let r = r * grown * cover(size);
            let mut v = vec![[c[0] / CANVAS[0] * size[0], c[1] / CANVAS[1] * size[1]]];
            v.extend((0..POINTS).map(|i| {
                let (sin, cos) = (TAU * i as f32 / POINTS as f32).sin_cos();
                [v[0][0] + cos * r, v[0][1] + sin * r]
            }).collect::<Vec<_>>());
            (v, (0..POINTS).flat_map(|i| [0, 1 + i, 1 + (i + 1) % POINTS]).collect())
        })
        .collect()
}

fn placed(mesh: &Mesh, f: impl Fn([f32; 2]) -> [f32; 2]) -> Mesh {
    (mesh.0.iter().map(|p| f(*p)).collect(), mesh.1.clone())
}

fn rect([w, h]: [f32; 2]) -> Mesh {
    (vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]], vec![0, 1, 2, 0, 2, 3])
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
    fn only_the_wipes_to_and_from_the_desktop_let_it_show() {
        assert!(WipeKind::Open.shows_desktop() && WipeKind::Close.shows_desktop());
        assert!(!WipeKind::Into.shows_desktop() && !WipeKind::Back.shows_desktop());
    }

    #[test]
    fn no_screen_uses_the_mark_of_the_drops() {
        let used = [0, 1, crate::screens::PLATE_STENCIL, crate::screens::SHAPE_STENCIL];
        assert!(!used.contains(&WIPE_STENCIL), "{used:?}");
    }

    #[test]
    fn deeper_and_back_open_differently() {
        let equip = Screen::Camp(CampScreenKind::Equip);
        assert_eq!(WipeKind::between(Screen::Root, equip), WipeKind::Into);
        assert_eq!(WipeKind::between(Screen::System, Screen::Config), WipeKind::Into);
        assert_eq!(WipeKind::between(equip, Screen::Root), WipeKind::Back);
        assert_eq!(WipeKind::between(Screen::Config, Screen::System), WipeKind::Back);
            }

    /// Round stand-ins for the shapes of the game: discs for the drops, wider and wider bands for the masks.
    fn art() -> WipeArt {
        let disc: Mesh = {
            let mut v = vec![[0.0, 0.0]];
            v.extend((0..64).map(|i| (TAU * i as f32 / 64.0).sin_cos()).map(|(s, c)| [c * 600.0, s * 600.0]));
            (v, (0..64).flat_map(|i| [0, 1 + i, 1 + (i + 1) % 64]).collect())
        };
        WipeArt {
            masks: (1..=5).map(|i| rect([CANVAS[0] * i as f32 / 6.0, CANVAS[1]])).collect(),
            wash: disc.clone(),
            page: disc,
            foam: (0..10).map(|i| Foam { texture: Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![0; 4] }), id: 700 + i, uv: [0.0, 0.0, 1.0, 1.0] }).collect(),
        }
    }

    #[test]
    fn the_foam_follows_the_footage() {
        // Frames after the first foam (138 in the footage) and the picture seen there, counted from sprite 140.
        for (frame, picture) in [(0, 0), (1, 2), (3, 2), (4, 3), (5, 4), (6, 5), (9, 5), (10, 6), (13, 6), (14, 7), (19, 7), (20, 8), (24, 8)] {
            assert_eq!(foam_at(frame as f32), picture, "frame {frame}");
        }
    }

    #[test]
    fn the_drops_grow_as_in_the_footage() {
        // Fitted sizes at frames after the choice, from three page changes.
        for (frame, seen) in [(2.0, 0.54), (3.0, 0.80), (4.0, 0.98), (5.0, 1.20), (6.0, 1.38), (7.0, 1.52), (8.0, 1.67), (9.0, 1.82), (11.0, 2.08), (12.0, 2.20)] {
            assert!((wash_scale(frame) - seen).abs() < 0.08, "blue at {frame}: {} for {seen}", wash_scale(frame));
        }
        for (frame, seen) in [(6.0, 0.10), (8.0, 0.22), (9.0, 0.30), (11.0, 0.46), (13.0, 0.66), (15.0, 0.92), (17.0, 1.26), (19.0, 1.62)] {
            assert!((page_scale(frame) - seen).abs() < 0.08, "page at {frame}: {} for {seen}", page_scale(frame));
        }
        // Radius of the left circle on the way back.
        for (frame, seen) in [(1.0, 210.0), (4.0, 390.0), (7.0, 560.0), (10.0, 710.0), (13.5, 840.0)] {
            let c = &circles(frame, CANVAS)[0].0;
            assert!(((c[1][0] - c[0][0]) - seen).abs() < 25.0, "circle at {frame}: {} for {seen}", c[1][0] - c[0][0]);
        }
    }

    #[test]
    fn nothing_is_drawn_once_a_wipe_is_over() {
        let t0 = Instant::now();
        for kind in KINDS {
            let w = Wipe::new(kind, t0);
            assert!(w.items(w.end(), OUT, &art(), &white(), Some(1)).is_empty(), "{kind:?}");
        }
    }

    /// With the real shapes: hardly anything of the old picture is left to vanish at the end, on any screen.
    #[test]
    fn the_shapes_of_the_game_open_the_whole_screen() {
        // Other tests point HOME elsewhere for a moment.
        let _alone = crate::TEST_ENV.lock().unwrap_or_else(|e| e.into_inner());
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
        let pack = std::env::var_os("P3R_PACK").map_or(home.join(".local/share/p3r-desktop/pack-dev"), Into::into);
        let Ok(pack) = p3r_data::Pack::open(&pack) else {
            assert!(std::env::var_os("P3R_REQUIRE_ASSETS").is_none(), "no assets");
            return;
        };
        let dir = "Xrd777/UI/Camp/Root";
        let plg = Plg::from_json(&pack.read(&format!("{dir}/Plg/PLG_UI_Camp.json")).unwrap()).unwrap();
        let spr = Spr::from_json(&pack.read(&format!("{dir}/Texture/SPR_UI_Camp.json")).unwrap()).unwrap();
        let art = WipeArt::load(&plg, &spr, &RootVfxAssets::load(&pack).unwrap()).unwrap();
        assert_eq!((art.masks.len(), art.foam.len()), (5, 10));
        let holds = |m: &Mesh, p: [f32; 2]| m.1.chunks(3).any(|t| {
            let [a, b, c] = [0, 1, 2].map(|i| m.0[t[i] as usize]);
            let side = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
            let s = [side(a, b), side(b, c), side(c, a)];
            s.iter().all(|x| *x >= 0.0) || s.iter().all(|x| *x <= 0.0)
        });
        for size in [[1920.0, 1080.0], [1200.0, 1920.0], [3440.0, 1440.0]] {
            for (kind, shapes) in [
                (WipeKind::Into, vec![drop(&art.page, page_scale(WipeKind::Into.frames()), size)]),
                (WipeKind::Back, circles(WipeKind::Back.frames(), size)),
            ] {
                let points: Vec<[f32; 2]> = (0..=20).flat_map(|i| (0..=20).map(move |j| [size[0] * i as f32 / 20.0, size[1] * j as f32 / 20.0])).collect();
                let open = points.iter().filter(|p| shapes.iter().any(|m| holds(m, **p))).count() as f32 / points.len() as f32;
                assert!(open > 0.95, "{kind:?} {size:?}: {open}");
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
            items.extend(Wipe::new(kind, t0).items(t0 + kind.duration().mul_f32(p), OUT, &art(), &white(), None));
            let img = r.draw_ui(OUT.0, OUT.1, [0.0, 0.0, 0.0, 1.0], &items).unwrap();
            img.rgba.chunks(4).filter(|c| c[3] < 0.5).count() as f32 / (OUT.0 * OUT.1) as f32
        };
        // The masks are over after 6 of the 34 frames; the foam runs on over the menu.
        let open: Vec<f32> = [0.0, 2.0, 4.5, 5.5].iter().map(|f| share_clear(WipeKind::Open, f / 34.0)).collect();
        assert!(open[0] > 0.8 && open.windows(2).all(|w| w[1] < w[0]), "{open:?}");
        assert_eq!(share_clear(WipeKind::Open, 6.5 / 34.0), 0.0);
        assert_eq!(share_clear(WipeKind::Open, 1.0), 0.0, "all of the menu");
        assert!(share_clear(WipeKind::Close, 0.0) < 0.1);
        assert!((0.1..0.9).contains(&share_clear(WipeKind::Close, 0.5)));
        assert!(share_clear(WipeKind::Close, 0.99) > 0.95);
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
                items.extend(Wipe::new(kind, t0).items(t0 + kind.duration().mul_f32(p), OUT, &art(), &white(), Some(kept.id())));
                let img = r.draw_ui(OUT.0, OUT.1, [0.0, 0.0, 0.0, 1.0], &items).unwrap();
                assert!(img.rgba.chunks(4).all(|c| c[3] > 0.99), "{kind:?}: no hole to the desktop");
                img.rgba.chunks(4).filter(|c| c[1] > 0.9).count() as f32 / (OUT.0 * OUT.1) as f32
            };
            assert!(green(0.0) < 0.1, "{kind:?}");
            assert!((0.05..0.95).contains(&green(0.6)), "{kind:?}");
            assert_eq!(green(1.0), 1.0, "{kind:?}");
        }
    }
}
