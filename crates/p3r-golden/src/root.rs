//! `p3r-golden render-root`: draws the Root scene offscreen and compares named regions with footage.
use crate::makoto::{gradient_image, zncc};
use crate::{Region, Rgb8Image};

use p3r_data::{Pack, Plg, TriangularCursor, UiLayout};
use p3r_render::{Blend, Policy, Renderer, UiItem, UiVertex};
use p3r_ui::{ColourOrder, RootBindings, RootData, RootEntry, RootParams};
use serde_json::{json, Value};

/// Footage gradient value from which a pixel counts as an edge. Chosen constant, not a measurement.
pub const EDGE_MIN: u8 = 40;
/// A footage edge counts as drawn by the scene when a covered pixel lies within this many pixels. Chosen.
pub const NEAR_PX: i64 = 8;
/// A region is refused when more than this fraction of its footage edges are not near anything the scene drew.
pub const REFUSE_ABOVE: f64 = 0.9;

#[derive(Debug, Clone, PartialEq)]
pub enum RegionOutcome {
    Scored { zncc: f64, null_max: f64, null_samples: usize, uncovered_footage_fraction: f64, chamfer: Option<f64>, chamfer_null_max: Option<f64> },
    Refused { reason: String, uncovered_footage_fraction: f64 },
}

/// Offsets (pixels) at which the render is slid over the footage to build the null score of a region.
pub fn null_shifts() -> Vec<(i32, i32)> {
    let mut v = Vec::new();
    for dy in (-96..=96).step_by(24) {
        for dx in (-96..=96).step_by(24) {
            if !(dx == 0 && dy == 0) {
                v.push((dx, dy));
            }
        }
    }
    v
}

/// `out(x, y) = img(x - dx, y - dy)`, black where that falls outside the image.
pub fn shift_image(img: &Rgb8Image, dx: i32, dy: i32) -> Rgb8Image {
    let (w, h) = (img.width as i32, img.height as i32);
    let mut data = vec![0u8; img.data.len()];
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = (x - dx, y - dy);
            if sx >= 0 && sy >= 0 && sx < w && sy < h {
                let (d, s) = (((y * w + x) * 3) as usize, ((sy * w + sx) * 3) as usize);
                data[d..d + 3].copy_from_slice(&img.data[s..s + 3]);
            }
        }
    }
    Rgb8Image { width: img.width, height: img.height, data }
}

fn shift_mask(mask: &[bool], w: i32, h: i32, dx: i32, dy: i32) -> Vec<bool> {
    let mut out = vec![false; mask.len()];
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = (x - dx, y - dy);
            if sx >= 0 && sy >= 0 && sx < w && sy < h {
                out[(y * w + x) as usize] = mask[(sy * w + sx) as usize];
            }
        }
    }
    out
}

fn dilate(mask: &[bool], w: usize, h: usize, r: i64) -> Vec<bool> {
    let mut horiz = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            if mask[y * w + x] {
                for xx in (x as i64 - r).max(0)..=(x as i64 + r).min(w as i64 - 1) {
                    horiz[y * w + xx as usize] = true;
                }
            }
        }
    }
    let mut out = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            if horiz[y * w + x] {
                for yy in (y as i64 - r).max(0)..=(y as i64 + r).min(h as i64 - 1) {
                    out[yy as usize * w + x] = true;
                }
            }
        }
    }
    out
}

/// Compares the render with the footage inside `region` by the zero-normalised correlation of their Sobel
/// gradients, against the same score with the render slid by each of `shifts`. Refuses a region whose footage
/// edges the scene mostly does not draw (backdrop, Makoto, anything else), instead of scoring it.
pub fn score_region(render: &Rgb8Image, covered: &[bool], footage: &Rgb8Image, region: Region, shifts: &[(i32, i32)]) -> RegionOutcome {
    let (w, h) = (footage.width as usize, footage.height as usize);
    let gf = gradient_image(footage);
    let gr = gradient_image(render);
    let near = dilate(covered, w, h, NEAR_PX);
    let (mut edges, mut unexplained) = (0u64, 0u64);
    for y in region.y as usize..((region.y + region.h) as usize).min(h) {
        for x in region.x as usize..((region.x + region.w) as usize).min(w) {
            if gf.data[(y * w + x) * 3] >= EDGE_MIN {
                edges += 1;
                if !near[y * w + x] {
                    unexplained += 1;
                }
            }
        }
    }
    if edges == 0 {
        return RegionOutcome::Refused { reason: "the footage region has no edges".into(), uncovered_footage_fraction: 1.0 };
    }
    let fraction = unexplained as f64 / edges as f64;
    if fraction > REFUSE_ABOVE {
        return RegionOutcome::Refused { reason: format!("{:.0} % of the footage edges in the region are not near anything the scene draws", fraction * 100.0), uncovered_footage_fraction: fraction };
    }
    let Some(z) = zncc(&gr, &gf, region, None) else {
        return RegionOutcome::Refused { reason: "the render region is flat".into(), uncovered_footage_fraction: fraction };
    };
    let null_max = shifts.iter().map(|(dx, dy)| zncc(&shift_image(&gr, *dx, *dy), &gf, region, None).unwrap_or(-1.0)).fold(f64::MIN, f64::max);
    // Boundary-to-edge distance of the drawn shapes against the footage edges: unlike the gradient correlation it
    // does not need the fills, outlines and shadows of the footage text to match the flat shapes drawn here.
    let chamfer = crate::edges::edge_chamfer(covered, footage.width, footage.height, &gf, region);
    let chamfer_null_max = shifts.iter().filter_map(|(dx, dy)| crate::edges::edge_chamfer(&shift_mask(covered, w as i32, h as i32, *dx, *dy), footage.width, footage.height, &gf, region)).fold(None, |m: Option<f64>, v| Some(m.map_or(v, |x| x.max(v))));
    RegionOutcome::Scored { zncc: z, null_max, null_samples: shifts.len(), uncovered_footage_fraction: fraction, chamfer, chamfer_null_max }
}

pub fn report_json(rows: &[(String, Region, RegionOutcome)]) -> Value {
    let regions: Vec<Value> = rows
        .iter()
        .map(|(name, r, o)| match o {
            RegionOutcome::Scored { zncc, null_max, null_samples, uncovered_footage_fraction, chamfer, chamfer_null_max } => json!({"name": name, "rect": [r.x, r.y, r.w, r.h], "outcome": "scored", "zncc": zncc, "null_max": null_max, "null_samples": null_samples, "uncovered_footage_fraction": uncovered_footage_fraction, "chamfer": chamfer, "chamfer_null_max": chamfer_null_max}),
            RegionOutcome::Refused { reason, uncovered_footage_fraction } => json!({"name": name, "rect": [r.x, r.y, r.w, r.h], "outcome": "refused", "reason": reason, "uncovered_footage_fraction": uncovered_footage_fraction}),
        })
        .collect();
    json!({ "regions": regions })
}

pub struct RootArgs {
    pub pack: String,
    pub footage: Option<String>,
    pub selection: RootEntry,
    pub anchor: [f32; 2],
    pub unit_scales: Vec<f32>,
    pub colour_order: ColourOrder,
    pub blend: Blend,
    pub size: (u32, u32),
    pub out_dir: String,
}

/// Polygons whose rasterised letters matched the entry in a spike render (identification, not measurement);
/// the other entries stay unbound (`ui.root_label_sources`). Footage scores below confirm or refute each.
pub fn identified_bindings() -> RootBindings {
    RootBindings::from_pairs(&[(RootEntry::Skill, "Skill"), (RootEntry::Item, "Item"), (RootEntry::Equip, "Equip"), (RootEntry::Persona, "Persona"), (RootEntry::Quest, "QUEST")])
}

pub fn run(a: &RootArgs) -> Result<Value, String> {
    let pack = Pack::open(std::path::Path::new(&a.pack)).map_err(|e| e.to_string())?;
    let camp = "Xrd777/UI/Camp";
    let read = |id: String| pack.read(&id).map_err(|e| format!("{id}: {e}"));
    let data = RootData {
        plg: Plg::from_json(&read(format!("{camp}/Root/Plg/PLG_UI_Camp.json"))?).map_err(|e| e.to_string())?,
        layout: UiLayout::from_json(&read(format!("{camp}/Layout/DT_UILayout_CampRoot.json"))?).map_err(|e| e.to_string())?,
        cursors: TriangularCursor::from_json(&read(format!("{camp}/Layout/DT_UITriangularCursor_CampRoot.json"))?).map_err(|e| e.to_string())?,
    };
    let footage = a.footage.as_ref().map(|p| Rgb8Image::from_png(&std::fs::read(p).map_err(|e| format!("{p}: {e}"))?).map_err(|e| e.to_string())).transpose()?;
    if let Some(f) = &footage {
        if (f.width, f.height) != a.size {
            return Err(format!("footage is {}x{}, the render {}x{}", f.width, f.height, a.size.0, a.size.1));
        }
    }
    let rend = Renderer::new(Policy::intel_igpu()).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&a.out_dir).map_err(|e| e.to_string())?;
    let k = a.size.0 as f32 / 1920.0;
    let white = std::sync::Arc::new(p3r_data::Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] });
    let mut per_scale = Vec::new();
    for unit in &a.unit_scales {
        let params = RootParams {
            anchor: a.anchor,
            plg_unit_scale: *unit,
            colour_order: a.colour_order,
            // Footage-measured Root colours (`measured.ui.colours` frame 543; Config rim `[250,29,73]`).
            label_tint: [106, 248, 253, 255],
            label_tint_selected: [254, 0, 0, 255],
            wedge_white: [255, 255, 255, 255],
            wedge_red: [250, 29, 73, 255],
        };
        let scene = p3r_ui::root_scene(&data, &params, &identified_bindings(), a.selection).map_err(|e| e.to_string())?;
        let items: Vec<UiItem> = scene
            .items
            .iter()
            .map(|i| UiItem {
                vertices: i.vertices.iter().map(|v| UiVertex { pos: [v.pos[0] * k, v.pos[1] * k], uv: v.uv, rgba: v.rgba }).collect(),
                indices: i.indices.to_vec(),
                texture: std::sync::Arc::clone(&white),
                texture_id: Some(1),
                blend: a.blend,
                stencil: p3r_render::StencilMode::None,
            })
            .collect();
        let img = rend.draw_ui(a.size.0, a.size.1, [0.04, 0.16, 0.63, 0.0], &items).map_err(|e| e.to_string())?;
        let (rgb, _) = crate::makoto::to_rgb8(&img, false);
        let covered: Vec<bool> = img.rgba.chunks_exact(4).map(|p| p[3] > 0.0).collect();
        let path = format!("{}/root-{}-unit{:.3}.png", a.out_dir, a.selection.name().to_lowercase(), unit);
        std::fs::write(&path, rgb.to_png()).map_err(|e| e.to_string())?;
        let mut entry = json!({"unit_scale": unit, "png": path, "unbound": scene.unbound.iter().map(|e| e.name()).collect::<Vec<_>>()});
        if let Some(f) = &footage {
            let rows: Vec<(String, Region, RegionOutcome)> = scene
                .items
                .iter()
                .map(|i| {
                    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                    for v in &i.vertices {
                        x0 = x0.min(v.pos[0] * k);
                        y0 = y0.min(v.pos[1] * k);
                        x1 = x1.max(v.pos[0] * k);
                        y1 = y1.max(v.pos[1] * k);
                    }
                    let (x0, y0) = (x0.floor().max(0.0) as u32, y0.floor().max(0.0) as u32);
                    let region = Region { x: x0, y: y0, w: (x1.ceil() as u32).min(a.size.0).saturating_sub(x0).max(1), h: (y1.ceil() as u32).min(a.size.1).saturating_sub(y0).max(1) };
                    (i.name.clone(), region, score_region(&rgb, &covered, f, region, &null_shifts()))
                })
                .collect();
            entry["report"] = report_json(&rows);
        }
        per_scale.push(entry);
    }
    Ok(json!({"selection": a.selection.name(), "anchor": a.anchor, "colours": "measured.ui.colours frame 543 + [250,29,73] rim", "scales": per_scale}))
}


#[cfg(test)]
mod tests {
    use super::*;

    const N: u32 = 160;

    /// A deterministic pattern with plenty of edges.
    fn pattern(seed: u32) -> Rgb8Image {
        let mut data = Vec::with_capacity((N * N * 3) as usize);
        for y in 0..N {
            for x in 0..N {
                let v = ((((x / 8).wrapping_mul(73856093) ^ (y / 8).wrapping_mul(19349663) ^ seed).wrapping_mul(2654435761u32)) >> 24) as u8;
                data.extend_from_slice(&[v, v, v]);
            }
        }
        Rgb8Image { width: N, height: N, data }
    }
    const ALL: Region = Region { x: 16, y: 16, w: 128, h: 128 };

    #[test]
    fn identical_images_score_one_and_beat_the_shifted_null() {
        let img = pattern(1);
        let covered = vec![true; (N * N) as usize];
        match score_region(&img, &covered, &img, ALL, &null_shifts()) {
            RegionOutcome::Scored { zncc, null_max, uncovered_footage_fraction, null_samples, .. } => {
                assert!(zncc > 0.999, "{zncc}");
                assert!(null_max < 0.6, "{null_max}");
                assert_eq!(uncovered_footage_fraction, 0.0);
                assert_eq!(null_samples, null_shifts().len());
            }
            other => panic!("{other:?}"),
        }
    }
    #[test]
    fn a_region_whose_footage_edges_the_scene_does_not_draw_is_refused() {
        let footage = pattern(1);
        let none = vec![false; (N * N) as usize];
        match score_region(&pattern(1), &none, &footage, ALL, &null_shifts()) {
            RegionOutcome::Refused { reason, uncovered_footage_fraction } => {
                assert!(uncovered_footage_fraction > REFUSE_ABOVE, "{uncovered_footage_fraction}");
                assert!(reason.contains("footage edges"), "{reason}");
            }
            other => panic!("{other:?}"),
        }
    }
    #[test]
    fn a_footage_region_without_edges_is_refused() {
        let flat = Rgb8Image { width: N, height: N, data: vec![90; (N * N * 3) as usize] };
        let covered = vec![true; (N * N) as usize];
        assert!(matches!(score_region(&pattern(1), &covered, &flat, ALL, &null_shifts()), RegionOutcome::Refused { .. }));
    }
    #[test]
    fn a_different_image_scores_far_below_an_identical_one() {
        let covered = vec![true; (N * N) as usize];
        match score_region(&pattern(7), &covered, &pattern(1), ALL, &null_shifts()) {
            // Both patterns share the 8 px block grid, so their gradients still correlate (about 0.57); the point is a clear gap below 1.0.
            RegionOutcome::Scored { zncc, .. } => assert!(zncc < 0.8, "{zncc}"),
            other => panic!("{other:?}"),
        }
    }
    #[test]
    fn the_report_lists_every_region_asked_for_with_its_outcome() {
        let covered = vec![true; (N * N) as usize];
        let img = pattern(1);
        let rows = vec![
            ("menu".to_string(), ALL, score_region(&img, &covered, &img, ALL, &null_shifts())),
            ("help".to_string(), ALL, RegionOutcome::Refused { reason: "no footage edges".into(), uncovered_footage_fraction: 1.0 }),
        ];
        let j = report_json(&rows);
        let names: Vec<&str> = j["regions"].as_array().unwrap().iter().map(|r| r["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["menu", "help"]);
        assert_eq!(j["regions"][0]["outcome"], "scored");
        assert_eq!(j["regions"][1]["outcome"], "refused");
        assert!(j["regions"][1]["reason"].as_str().unwrap().contains("no footage edges"));
    }
    #[test]
    fn the_chamfer_rewards_a_shape_whose_boundary_sits_on_footage_edges() {
        // Footage: a bright square on black. Render: a filled square, once on it and once 40 px away.
        let mut data = vec![0u8; (N * N * 3) as usize];
        let mut cov_on = vec![false; (N * N) as usize];
        let mut cov_off = vec![false; (N * N) as usize];
        for y in 0..N {
            for x in 0..N {
                let inside = |x0: u32| x >= x0 && x < x0 + 56 && y >= 40 && y < 96;
                if inside(50) {
                    data[((y * N + x) * 3) as usize..][..3].copy_from_slice(&[255, 255, 255]);
                    cov_on[(y * N + x) as usize] = true;
                }
                if inside(104) {
                    cov_off[(y * N + x) as usize] = true;
                }
            }
        }
        let footage = Rgb8Image { width: N, height: N, data };
        let render = pattern(2);
        let region = Region { x: 20, y: 20, w: 120, h: 100 };
        let get = |cov: &[bool]| match score_region(&render, cov, &footage, region, &null_shifts()) {
            RegionOutcome::Scored { chamfer, .. } => chamfer,
            RegionOutcome::Refused { .. } => None,
        };
        let on = get(&cov_on).unwrap();
        assert!(on > 0.9, "{on}");
        assert!(get(&cov_off).is_none_or(|off| off < on - 0.3));
    }
    #[test]
    fn shifting_an_image_moves_content_and_blanks_the_edge() {
        let img = pattern(3);
        let s = shift_image(&img, 8, 0);
        assert_eq!(&s.data[(8 * 3) as usize..(8 * 3 + 3) as usize], &img.data[0..3]);
        assert_eq!(&s.data[0..3], &[0, 0, 0]);
    }
}
