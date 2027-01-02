//! The small letters and keys of the guide row, drawn once with 16 samples to a pixel and kept.
//!
//! The screen itself has 4 samples, which leaves steps on letters 15 to 30 pixels high. A finished word is a picture that
//! lies exactly on the pixels, so it costs one quad a frame instead of thousands of triangles.
use p3r_data::Texture;
use p3r_ui::SceneItem;
use p3r_render::ui_pass::{Blend, StencilMode, UiItem, UiVertex};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// Base of the ids of the pictures; there is one for each word the menu has at the size of the output.
pub const CRISP_ID_BASE: u64 = 1 << 57;

/// Steps of a corner within a pixel.
const SUB: i64 = 256;
/// The usual 16 places, no two in one row or column, in sixteenths of a pixel.
const SAMPLES: [[i64; 2]; 16] = [
    [9, 9], [7, 5], [5, 10], [12, 7], [3, 6], [10, 13], [13, 11], [11, 3], [6, 14], [8, 1], [4, 2], [2, 12], [0, 8], [15, 4], [14, 15], [1, 0],
];

/// Which shapes are drawn here, and which of them begin a new word.
pub fn is_crisp(name: &str) -> bool {
    ["guide_glow", "guide_edge", "guide:", "guide_label", "help", "key"].iter().any(|n| name.starts_with(n))
}
fn begins(name: &str) -> bool {
    ["guide_glow", "guide_label_edge", "help_edge", "key_edge"].contains(&name)
}

type Corner = ([i64; 2], [u8; 4]);

/// `corners` in steps of `SUB`, three to a triangle, blended in order into premultiplied colour. The first word of a page
/// is wanted within one frame, so bands of it are drawn side by side.
fn draw(corners: &[Corner], w: usize, h: usize) -> Vec<u8> {
    let hands = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    draw_in(corners, w, h, if corners.len() < 600 { 1 } else { hands })
}

fn draw_in(corners: &[Corner], w: usize, h: usize, bands: usize) -> Vec<u8> {
    let step = h.div_ceil(bands).max(1);
    if step >= h {
        return band(corners, w, 0..h);
    }
    std::thread::scope(|s| {
        let parts: Vec<_> = (0..h).step_by(step).map(|y| s.spawn(move || band(corners, w, y..(y + step).min(h)))).collect();
        parts.into_iter().flat_map(|p| p.join().expect("drawing does not fail")).collect()
    })
}

/// The `rows` of the picture.
fn band(corners: &[Corner], w: usize, rows: std::ops::Range<usize>) -> Vec<u8> {
    let mut px = vec![[0f32; 4]; w * rows.len() * 16];
    for t in corners.chunks_exact(3) {
        let (a, mut b, mut c) = (t[0].0, t[1].0, t[2].0);
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area == 0 {
            continue;
        }
        if area < 0 {
            std::mem::swap(&mut b, &mut c);
        }
        // Of two triangles with a common edge only one takes a sample on it.
        let edges = [(a, b), (b, c), (c, a)].map(|(p, q)| {
            let d = [q[0] - p[0], q[1] - p[1]];
            let own = d[1] < 0 || (d[1] == 0 && d[0] > 0);
            move |x: i64, y: i64| d[0] * (y - p[1]) - d[1] * (x - p[0]) >= if own { 0 } else { 1 }
        });
        let rgba = t[0].1;
        let alpha = rgba[3] as f32 / 255.0;
        let src = [rgba[0] as f32 * alpha, rgba[1] as f32 * alpha, rgba[2] as f32 * alpha, 255.0 * alpha];
        let span = |k: usize, from: usize, to: usize| {
            let (lo, hi) = (a[k].min(b[k]).min(c[k]).max(0) / SUB, a[k].max(b[k]).max(c[k]).max(0) / SUB);
            (lo as usize).max(from)..(hi as usize + 1).min(to)
        };
        for y in span(1, rows.start, rows.end) {
            for x in span(0, 0, w) {
                for (i, s) in SAMPLES.iter().enumerate() {
                    let (sx, sy) = (x as i64 * SUB + s[0] * 16 + 8, y as i64 * SUB + s[1] * 16 + 8);
                    if edges.iter().all(|e| e(sx, sy)) {
                        let d = &mut px[((y - rows.start) * w + x) * 16 + i];
                        for k in 0..4 {
                            d[k] = src[k] + d[k] * (1.0 - alpha);
                        }
                    }
                }
            }
        }
    }
    px.chunks_exact(16).flat_map(|s| std::array::from_fn::<u8, 4, _>(|k| (s.iter().map(|v| v[k]).sum::<f32>() / 16.0).round() as u8)).collect()
}

thread_local! {
    static WORDS: RefCell<HashMap<(usize, usize, Vec<Corner>), (u64, Arc<Texture>)>> = RefCell::default();
}

/// One word whose corners are in pixels of the output, as a quad with its picture.
fn word(shapes: &[UiItem]) -> Option<UiItem> {
    let all = || shapes.iter().flat_map(|s| s.indices.iter().map(|i| &s.vertices[*i as usize]));
    let ends = |k: usize| all().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v.pos[k]), h.max(v.pos[k])));
    let ((x0, x1), (y0, y1)) = (ends(0), ends(1));
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let from = [x0.floor(), y0.floor()];
    let (w, h) = ((x1.ceil() - from[0]) as usize, (y1.ceil() - from[1]) as usize);
    let corners: Vec<Corner> = all().map(|v| ([0, 1].map(|k| ((v.pos[k] - from[k]) * SUB as f32).round() as i64), v.rgba)).collect();
    let (id, texture) = WORDS.with_borrow_mut(|words| {
        let next = CRISP_ID_BASE + words.len() as u64;
        words
            .entry((w, h, corners))
            .or_insert_with_key(|(w, h, c)| (next, Arc::new(Texture { width: *w as u32, height: *h as u32, srgb: false, rgba8: draw(c, *w, *h) })))
            .clone()
    });
    let v = |x: f32, y: f32| UiVertex { pos: [from[0] + x * w as f32, from[1] + y * h as f32], uv: [x, y], rgba: [255; 4] };
    Some(UiItem {
        vertices: vec![v(0.0, 0.0), v(1.0, 0.0), v(0.0, 1.0), v(1.0, 1.0)],
        indices: vec![0, 1, 2, 2, 1, 3],
        texture,
        texture_id: Some(id),
        blend: Blend::Premultiplied,
        stencil: StencilMode::None,
    })
}

/// Which word it is: where it is shown and the corners of its shapes, by address.
type Seen = ([u32; 4], Vec<usize>);

thread_local! {
    /// The shapes are kept with their picture, so an address is not used again for something else.
    static SEEN: RefCell<HashMap<Seen, (Vec<SceneItem>, Option<UiItem>)>> = RefCell::default();
}

/// Turns `shapes` into items with `make`, words into a picture each; everything stays in its order. The words of the
/// guide row are the very same lists in every frame (see `Art::guide_named`), so nothing of them is looked at twice.
pub fn crisp<'a>(shapes: impl Iterator<Item = &'a SceneItem>, viewport: [f32; 4], make: impl Fn(&SceneItem) -> UiItem) -> Vec<UiItem> {
    let (mut out, mut open) = (Vec::new(), Vec::new());
    let close = |open: &mut Vec<&SceneItem>, out: &mut Vec<UiItem>| {
        if open.is_empty() {
            return;
        }
        let key = (viewport.map(f32::to_bits), open.iter().map(|s| s.vertices.address()).collect());
        out.extend(SEEN.with_borrow_mut(|seen| {
            if seen.len() > 500 {
                seen.clear();
            }
            let new = || (open.iter().map(|s| (*s).clone()).collect(), word(&open.iter().map(|s| make(s)).collect::<Vec<_>>()));
            seen.entry(key).or_insert_with(new).1.clone()
        }));
        open.clear();
    };
    for s in shapes {
        if !is_crisp(&s.name) || begins(&s.name) {
            close(&mut open, &mut out);
        }
        if is_crisp(&s.name) {
            open.push(s);
        } else {
            out.push(make(s));
        }
    }
    close(&mut open, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3r_ui::SceneVertex;

    fn quad(name: &str, [x, y, w, h]: [f32; 4], rgba: [u8; 4]) -> SceneItem {
        let v = |x, y| SceneVertex { pos: [x, y], uv: [0.0; 2], rgba };
        SceneItem { name: name.into(), vertices: vec![v(x, y), v(x + w, y), v(x, y + h), v(x + w, y + h)].into(), indices: vec![0, 1, 2, 2, 1, 3].into() }
    }
    fn crisp<const N: usize>(shapes: [SceneItem; N]) -> Vec<UiItem> {
        let white = Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] });
        super::crisp(shapes.iter(), [0.0, 0.0, 1920.0, 1080.0], |s| UiItem {
            vertices: s.vertices.iter().map(|v| UiVertex { pos: v.pos, uv: v.uv, rgba: v.rgba }).collect(),
            indices: s.indices.to_vec(),
            texture: white.clone(),
            texture_id: Some(1),
            blend: Blend::Alpha,
            stencil: StencilMode::None,
        })
    }
    fn at(i: &UiItem, x: usize, y: usize) -> [u8; 4] {
        let o = (y * i.texture.width as usize + x) * 4;
        i.texture.rgba8[o..o + 4].try_into().unwrap()
    }

    #[test]
    fn a_pixel_is_as_strong_as_it_is_covered() {
        let i = crisp([quad("help:a", [10.0, 20.0, 3.25, 2.5], [255, 255, 255, 255])]);
        assert_eq!((i.len(), i[0].vertices[0].pos, i[0].vertices[3].pos), (1, [10.0, 20.0], [14.0, 23.0]));
        assert_eq!([at(&i[0], 0, 0)[3], at(&i[0], 3, 0)[3], at(&i[0], 0, 2)[3]], [255, 64, 128]);
    }

    #[test]
    fn two_triangles_of_a_faint_plane_show_no_seam_and_blend_over_what_is_below() {
        let i = crisp([quad("help_edge", [0.0, 0.0, 9.0, 7.0], [200, 0, 0, 255]), quad("help:a", [0.0, 0.0, 9.0, 7.0], [0, 100, 0, 51])]);
        assert!(i[0].texture.rgba8.chunks(4).all(|p| p == [160, 20, 0, 255]), "{:?}", at(&i[0], 3, 3));
    }

    #[test]
    fn a_word_drawn_in_bands_is_the_same_picture() {
        let corners: Vec<Corner> = (0..900i64).map(|i| ([i * 7919 % (90 * SUB), i * 104_729 % (37 * SUB)], [(i / 3 * 50 % 256) as u8, 90, 200, 120])).collect();
        let whole = draw_in(&corners, 90, 37, 1);
        assert!(whole.iter().any(|b| *b > 0));
        for bands in [2, 5, 8, 40] {
            assert!(draw_in(&corners, 90, 37, bands) == whole, "{bands} bands");
        }
    }

    #[test]
    fn the_same_lists_are_not_even_looked_at_again() {
        let shapes = [quad("help_edge", [0.0, 0.0, 9.0, 7.0], [200, 0, 0, 255]), quad("help:a", [0.0, 0.0, 5.0, 5.0], [255; 4])];
        let looked = std::cell::Cell::new(0);
        let make = |s: &SceneItem| {
            looked.set(looked.get() + 1);
            UiItem { vertices: s.vertices.iter().map(|v| UiVertex { pos: v.pos, uv: v.uv, rgba: v.rgba }).collect(), indices: s.indices.to_vec(), texture: Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] }), texture_id: Some(1), blend: Blend::Alpha, stencil: StencilMode::None }
        };
        let vp = [0.0, 0.0, 1920.0, 1080.0];
        let a = super::crisp(shapes.iter(), vp, make);
        let b = super::crisp(shapes.clone().iter(), vp, make);
        assert_eq!((looked.get(), a[0].texture_id), (2, b[0].texture_id));
        super::crisp(shapes.iter(), [0.0, 0.0, 2560.0, 1440.0], make);
        assert_eq!(looked.get(), 4, "another size of the output is another picture");
    }

    #[test]
    fn a_word_is_drawn_once_wherever_it_stands_and_the_order_is_kept() {
        let row = |x: f32| crisp([quad("help_edge", [x, 5.0, 4.5, 4.0], [1, 2, 3, 255]), quad("help:a", [x, 5.0, 2.0, 2.0], [255; 4]), quad("board", [0.0; 4], [0; 4]), quad("key_edge", [x, 5.0, 6.0, 4.0], [1, 2, 3, 255])]);
        let (a, b) = (row(30.0), row(700.0));
        let ids = |r: &[UiItem]| r.iter().map(|i| i.texture_id).collect::<Vec<_>>();
        assert_eq!((a.len(), ids(&a)), (3, ids(&b)));
        assert_eq!(a[1].texture_id, Some(1));
        assert_ne!(a[0].texture_id, a[2].texture_id);
    }
}
