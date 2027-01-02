//! Text for the UI pass: grapheme-safe truncation and marquee (pure), then game fonts through cosmic-text and a
//! glyph atlas (below).
use unicode_segmentation::UnicodeSegmentation;

/// Extended grapheme clusters of `s`.
pub fn graphemes(s: &str) -> Vec<&str> {
    s.graphemes(true).collect()
}

/// `out[i]` is the width of the first `i` graphemes of `text` (so `out.len() == n + 1`), measured by `measure`.
/// Measuring prefixes, not summing glyphs, keeps kerning and shaping across the cut honest.
pub fn prefix_widths(text: &str, measure: impl Fn(&str) -> f32) -> Vec<f32> {
    let mut out = vec![0.0];
    let mut end = 0;
    for g in text.graphemes(true) {
        end += g.len();
        out.push(measure(&text[..end]));
    }
    out
}

/// How many whole graphemes to keep so that, with an ellipsis after them, the text is at most `max_width` wide.
/// All of them when the whole text fits without an ellipsis. `prefix` is from `prefix_widths`.
pub fn fit(prefix: &[f32], max_width: f32, ellipsis_width: f32) -> usize {
    let n = prefix.len().saturating_sub(1);
    if prefix.last().copied().unwrap_or(0.0) <= max_width {
        return n;
    }
    (0..n).rev().find(|&k| prefix[k] + ellipsis_width <= max_width).unwrap_or(0)
}

/// Binary-search counterpart to [`fit`] for `n` graphemes whose full width is `full_width`. Calls
/// `prefix_width(k)` only `O(log n)` times (never for `k == 0`).
pub fn fit_search(
    n: usize,
    full_width: f32,
    max_width: f32,
    ellipsis_width: f32,
    mut prefix_width: impl FnMut(usize) -> f32,
) -> usize {
    if full_width <= max_width {
        return n;
    }
    if n == 0 || ellipsis_width > max_width {
        return 0;
    }
    let mut lo = 0usize;
    let mut hi = n;
    while lo + 1 < hi {
        let mid = lo + (hi - lo) / 2;
        if prefix_width(mid) + ellipsis_width <= max_width {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Marquee speed and rests. Placeholders: the game's own timing is unknown (`render.chosen_constants.m4`).
pub const MARQUEE_PX_PER_S: f32 = 40.0;
pub const MARQUEE_REST_S: f32 = 1.0;

/// Horizontal shift (0 to `overflow`) of a label wider than its box by `overflow` pixels, at `t` seconds: rest,
/// slide to the end, rest, slide back, repeat. Zero when nothing overflows.
pub fn marquee_offset(overflow: f32, t: f32) -> f32 {
    if overflow <= 0.0 {
        return 0.0;
    }
    let slide = overflow / MARQUEE_PX_PER_S;
    let period = 2.0 * (MARQUEE_REST_S + slide);
    let u = t.rem_euclid(period);
    if u < MARQUEE_REST_S {
        0.0
    } else if u < MARQUEE_REST_S + slide {
        (u - MARQUEE_REST_S) * MARQUEE_PX_PER_S
    } else if u < 2.0 * MARQUEE_REST_S + slide {
        overflow
    } else {
        overflow - (u - 2.0 * MARQUEE_REST_S - slide) * MARQUEE_PX_PER_S
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Fonts, shaping and the glyph atlas.

use crate::ui_pass::{Blend, UiItem, UiVertex};
use cosmic_text::{fontdb, Attrs, Buffer, CacheKey, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent};
use p3r_data::Texture;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
pub enum TextError {
    #[error("no game font could be loaded")]
    NoGameFont,
    #[error("the glyph atlas ({0}x{0}) is full")]
    AtlasFull(u32),
}

/// Where a label stands in its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Centre,
    Right,
}

/// One label to draw. Positions are in output pixels, `y` is the top of the line box.
#[derive(Debug, Clone, PartialEq)]
pub struct TextSpec {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub max_width: f32,
    pub px: f32,
    pub color: [u8; 4],
    /// `Some(t)`: a label wider than its box scrolls (marquee) at time `t` seconds. `None`: it is cut with an
    /// ellipsis.
    pub marquee_t: Option<f32>,
    /// Used when the label is narrower than `max_width`.
    pub align: Align,
    /// In the second game font, pressed together as the game does on its Config page.
    pub narrow: bool,
    /// Turned about its upper left corner, in degrees.
    pub angle: f32,
}

/// How wide the letters of a `narrow` label are drawn: measured on footage frame 7950.
const NARROW: f32 = 0.91;

/// What building the text did that the caller may want to report.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TextReport {
    /// Characters drawn from a font that is not a game font (the game fonts lack the glyph).
    pub fallback_chars: Vec<char>,
    pub truncated: usize,
    pub scrolling: usize,
}

/// Ids of atlas textures start here so they never meet other callers' ids.
const ATLAS_ID_BASE: u64 = 1 << 40;
const ATLAS_SIZE: u32 = 1024;

struct Atlas {
    rgba: Vec<u8>,
    map: HashMap<CacheKey, Option<([u32; 4], [i32; 2])>>,
    x: u32,
    y: u32,
    row_h: u32,
    resets: u32,
    /// Bumped whenever pixels were added, so a GPU copy keyed by it is never stale.
    version: u64,
}

impl Atlas {
    fn new() -> Atlas {
        Atlas { rgba: vec![0; (ATLAS_SIZE * ATLAS_SIZE * 4) as usize], map: HashMap::new(), x: 1, y: 1, row_h: 0, resets: 0, version: 0 }
    }

    /// Forgets every glyph. The version still moves forward, so a GPU copy keyed by it is never reused.
    fn reset(&mut self) {
        self.rgba.iter_mut().for_each(|b| *b = 0);
        self.map.clear();
        self.x = 1;
        self.y = 1;
        self.row_h = 0;
        self.resets += 1;
        self.version += 1;
    }

    fn alloc(&mut self, w: u32, h: u32) -> Result<(u32, u32), TextError> {
        if self.x + w + 1 > ATLAS_SIZE {
            self.x = 1;
            self.y += self.row_h + 1;
            self.row_h = 0;
        }
        if self.y + h + 1 > ATLAS_SIZE {
            return Err(TextError::AtlasFull(ATLAS_SIZE));
        }
        let at = (self.x, self.y);
        self.x += w + 1;
        self.row_h = self.row_h.max(h);
        Ok(at)
    }
}

#[derive(Clone)]
struct GameFace {
    id: fontdb::ID,
    family: String,
    weight: fontdb::Weight,
    stretch: fontdb::Stretch,
    style: fontdb::Style,
}

pub struct FontSet {
    fs: FontSystem,
    swash: SwashCache,
    game_ids: HashSet<fontdb::ID>,
    faces: Vec<GameFace>,
    coverage: HashMap<(usize, char), bool>,
    primary: String,
    atlas: Atlas,
    last_id: Option<u64>,
    cached_atlas: Option<(u64, Arc<Texture>)>,
    /// Shaped lines by (text, px bits): shaping dominates the cost of a frame, and labels rarely change.
    shaped: HashMap<(String, u32, bool), std::rc::Rc<Shaped>>,
    /// What to draw for (text, px bits, max width bits): the text itself or its cut form with an ellipsis.
    fitted: HashMap<(String, u32, u32, bool), Fitted>,
}

struct Placed {
    key: CacheKey,
    x: i32,
    y: i32,
    line_y: f32,
}

struct Shaped {
    width: f32,
    glyphs: Vec<Placed>,
    fallback: Vec<char>,
}

#[derive(Clone)]
struct Fitted {
    text: String,
    cut: bool,
    full_width: f32,
}

impl FontSet {
    /// `game` are the bytes of the game's font files, first is the primary family. System fonts are loaded too and
    /// serve only characters the game fonts lack (reported in `TextReport::fallback_chars`).
    pub fn load(game: Vec<Vec<u8>>) -> Result<FontSet, TextError> {
        let mut db = fontdb::Database::new();
        let mut game_ids = HashSet::new();
        let mut faces = Vec::new();
        for bytes in game {
            let ids = db.load_font_source(fontdb::Source::Binary(std::sync::Arc::new(bytes)));
            for id in ids {
                if let Some(f) = db.face(id) {
                    if let Some((family, _)) = f.families.first() {
                        faces.push(GameFace { id, family: family.clone(), weight: f.weight, stretch: f.stretch, style: f.style });
                        game_ids.insert(id);
                    }
                }
            }
        }
        let primary = faces.first().map(|f| f.family.clone()).ok_or(TextError::NoGameFont)?;
        db.load_system_fonts();
        let locale = "en-US".to_string();
        Ok(FontSet { fs: FontSystem::new_with_locale_and_db(locale, db), swash: SwashCache::new(), game_ids, primary, faces, coverage: HashMap::new(), atlas: Atlas::new(), last_id: None, cached_atlas: None, shaped: HashMap::new(), fitted: HashMap::new() })
    }

    pub fn primary_family(&self) -> &str {
        &self.primary
    }

    /// Whether game font `k` has a glyph for every character of `g`.
    fn covers(&mut self, k: usize, g: &str) -> bool {
        g.chars().all(|c| {
            if c.is_control() || c == '\u{200d}' || ('\u{fe00}'..='\u{fe0f}').contains(&c) {
                return true;
            }
            if let Some(v) = self.coverage.get(&(k, c)) {
                return *v;
            }
            let id = self.faces[k].id;
            let has = self.fs.db().with_face_data(id, |d, i| ttf_parser::Face::parse(d, i).ok().and_then(|f| f.glyph_index(c)).is_some()).unwrap_or(false);
            self.coverage.insert((k, c), has);
            has
        })
    }

    /// Shapes `text`, giving each grapheme to the first game font that has all its characters (cosmic-text only
    /// matches a font whose weight, stretch and style equal the request). A grapheme no game font covers keeps the
    /// primary family and is left to system fallback.
    fn shape(&mut self, text: &str, px: f32, narrow: bool) -> Buffer {
        let first = usize::from(narrow && self.faces.len() > 1);
        let mut owner: Vec<Option<usize>> = Vec::new();
        for g in text.graphemes(true) {
            let k = std::iter::once(first).chain(0..self.faces.len()).find(|k| self.covers(*k, g));
            owner.push(k);
        }
        let faces = self.faces.clone();
        let attrs = |k: Option<usize>| {
            let f = &faces[k.unwrap_or(first)];
            Attrs::new().family(Family::Name(&f.family)).weight(f.weight).stretch(f.stretch).style(f.style)
        };
        let mut spans: Vec<(&str, Attrs)> = Vec::new();
        let (mut start, mut end) = (0usize, 0usize);
        let mut cur: Option<Option<usize>> = None;
        for (g, k) in text.graphemes(true).zip(&owner) {
            if cur.is_some() && cur != Some(*k) {
                spans.push((&text[start..end], attrs(cur.unwrap())));
                start = end;
            }
            cur = Some(*k);
            end += g.len();
        }
        if let Some(k) = cur {
            spans.push((&text[start..end], attrs(k)));
        }
        let mut b = Buffer::new(&mut self.fs, Metrics::new(px, px * 1.25));
        b.set_size(None, None);
        b.set_rich_text(spans, &attrs(None), Shaping::Advanced, None);
        b.shape_until_scroll(&mut self.fs, false);
        b
    }

    /// Width of `text` at `px` pixels.
    pub fn measure(&mut self, text: &str, px: f32) -> f32 {
        self.shaped(text, px, false).width
    }

    fn shaped(&mut self, text: &str, px: f32, narrow: bool) -> std::rc::Rc<Shaped> {
        let key = (text.to_string(), px.to_bits(), narrow);
        if let Some(s) = self.shaped.get(&key) {
            return s.clone();
        }
        if self.shaped.len() > 2000 {
            self.shaped.clear();
            self.fitted.clear();
        }
        let buf = self.shape(text, px, narrow);
        let mut glyphs = Vec::new();
        let mut fallback = Vec::new();
        let mut width = 0.0f32;
        for run in buf.layout_runs() {
            width = width.max(run.line_w);
            for g in run.glyphs {
                if !self.game_ids.contains(&g.font_id) {
                    if let Some(c) = text[g.start..g.end].chars().next().filter(|c| !c.is_whitespace()) {
                        if !fallback.contains(&c) {
                            fallback.push(c);
                        }
                    }
                }
                let p = g.physical((0.0, 0.0), 1.0);
                glyphs.push(Placed { key: p.cache_key, x: p.x, y: p.y, line_y: run.line_y });
            }
        }
        let s = std::rc::Rc::new(Shaped { width, glyphs, fallback });
        self.shaped.insert(key, s.clone());
        s
    }

    /// The text to draw for a box `max_width` wide: itself when it fits (or scrolls), else cut on a grapheme boundary
    /// with an ellipsis.
    fn fit_text(&mut self, text: &str, px: f32, max_width: f32, scroll: bool, narrow: bool) -> Fitted {
        let key = (text.to_string(), px.to_bits(), max_width.to_bits(), narrow);
        let full_width = self.shaped(text, px, narrow).width;
        if full_width <= max_width || scroll {
            return Fitted { text: text.to_string(), cut: false, full_width };
        }
        if let Some(f) = self.fitted.get(&key) {
            return f.clone();
        }
        let ew = self.shaped("…", px, narrow).width;
        let gs = graphemes(text);
        let mut ends = Vec::with_capacity(gs.len() + 1);
        ends.push(0);
        let mut end = 0;
        for g in &gs {
            end += g.len();
            ends.push(end);
        }
        let k = fit_search(gs.len(), full_width, max_width, ew, |i| {
            self.shaped(&text[..ends[i]], px, narrow).width
        });
        let kept = ends[k];
        let f = Fitted { text: format!("{}…", &text[..kept]), cut: true, full_width };
        self.fitted.insert(key, f.clone());
        f
    }

    /// Cache id of the atlas texture after the last `build`, so the owner can free the superseded one.
    pub fn atlas_texture_id(&self) -> u64 {
        ATLAS_ID_BASE + self.atlas.version
    }

    /// Builds one `UiItem` holding every glyph of `specs` (one atlas texture, one draw) and a report. Glyph
    /// quads that leave their label's box are clipped to it; nothing is drawn outside `max_width`.
    pub fn build(&mut self, specs: &[TextSpec]) -> Result<(Option<UiItem>, TextReport), TextError> {
        match self.build_once(specs) {
            // The cache key includes the size, so every resize adds a whole new set of glyphs: start over once. If one
            // frame alone does not fit, the error stands (it names the atlas size).
            Err(TextError::AtlasFull(_)) => {
                self.atlas.reset();
                self.build_once(specs)
            }
            r => r,
        }
    }

    /// How many times the atlas filled up and was cleared.
    pub fn atlas_resets(&self) -> u32 {
        self.atlas.resets
    }

    fn build_once(&mut self, specs: &[TextSpec]) -> Result<(Option<UiItem>, TextReport), TextError> {
        let mut report = TextReport::default();
        let mut vertices: Vec<UiVertex> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let inv = 1.0 / ATLAS_SIZE as f32;
        for spec in specs {
            if spec.text.is_empty() || spec.max_width <= 0.0 {
                continue;
            }
            let k = if spec.narrow { NARROW } else { 1.0 };
            let first = vertices.len();
            let mut fitted = self.fit_text(&spec.text, spec.px, spec.max_width / k, spec.marquee_t.is_some(), spec.narrow);
            fitted.full_width *= k;
            let shift = if fitted.full_width > spec.max_width && spec.marquee_t.is_some() {
                report.scrolling += 1;
                -marquee_offset(fitted.full_width - spec.max_width, spec.marquee_t.unwrap_or(0.0))
            } else {
                if fitted.cut {
                    report.truncated += 1;
                }
                0.0
            };
            let sh = self.shaped(&fitted.text, spec.px, spec.narrow);
            let slack = (spec.max_width - sh.width * k).max(0.0);
            let shift = shift
                + match spec.align {
                    Align::Left => 0.0,
                    Align::Centre => (slack / 2.0).round(),
                    Align::Right => slack.round(),
                };
            for c in &sh.fallback {
                if !report.fallback_chars.contains(c) {
                    report.fallback_chars.push(*c);
                }
            }
            for g in &sh.glyphs {
                let Some((rect, off)) = self.glyph(g.key)? else { continue };
                let gx = spec.x + shift + (g.x + off[0]) as f32 * k;
                let gy = spec.y + g.line_y + (g.y - off[1]) as f32;
                let (w, h) = (rect[2] as f32 * k, rect[3] as f32);
                // Clip to [spec.x, spec.x + max_width].
                let (left, right) = (spec.x, spec.x + spec.max_width);
                let (x0, x1) = (gx.max(left), (gx + w).min(right));
                if x1 <= x0 {
                    continue;
                }
                let (u0, u1) = ((rect[0] as f32 + (x0 - gx) / k) * inv, (rect[0] as f32 + (x1 - gx) / k) * inv);
                let (v0, v1) = (rect[1] as f32 * inv, (rect[1] + rect[3]) as f32 * inv);
                let base = vertices.len() as u32;
                let v = |x, y, u, t| UiVertex { pos: [x, y], uv: [u, t], rgba: spec.color };
                vertices.extend([v(x0, gy, u0, v0), v(x1, gy, u1, v0), v(x0, gy + h, u0, v1), v(x1, gy + h, u1, v1)]);
                indices.extend([base, base + 1, base + 2, base + 2, base + 1, base + 3]);
            }
            if spec.angle != 0.0 {
                let (sin, cos) = spec.angle.to_radians().sin_cos();
                for v in &mut vertices[first..] {
                    let (x, y) = (v.pos[0] - spec.x, v.pos[1] - spec.y);
                    v.pos = [spec.x + x * cos - y * sin, spec.y + x * sin + y * cos];
                }
            }
        }
        if indices.is_empty() {
            return Ok((None, report));
        }
        let id = self.atlas_texture_id();
        self.last_id = Some(id);
        let texture = match self.cached_atlas.as_ref() {
            Some((ver, tex)) if *ver == id => Arc::clone(tex),
            _ => {
                let tex = Arc::new(Texture {
                    width: ATLAS_SIZE,
                    height: ATLAS_SIZE,
                    srgb: false,
                    rgba8: self.atlas.rgba.clone(),
                });
                self.cached_atlas = Some((id, Arc::clone(&tex)));
                tex
            }
        };
        Ok((Some(UiItem { vertices, indices, texture, texture_id: Some(id), blend: Blend::Alpha, stencil: crate::StencilMode::None }), report))
    }

    /// Atlas rectangle `[x, y, w, h]` and `[left, top]` bearing of a glyph; `None` for glyphs with no pixels.
    fn glyph(&mut self, key: CacheKey) -> Result<Option<([u32; 4], [i32; 2])>, TextError> {
        if let Some(e) = self.atlas.map.get(&key) {
            return Ok(*e);
        }
        let Some(img) = self.swash.get_image_uncached(&mut self.fs, key) else {
            self.atlas.map.insert(key, None);
            return Ok(None);
        };
        let (w, h) = (img.placement.width, img.placement.height);
        if w == 0 || h == 0 {
            self.atlas.map.insert(key, None);
            return Ok(None);
        }
        let (ax, ay) = self.atlas.alloc(w, h)?;
        for row in 0..h {
            for col in 0..w {
                let dst = (((ay + row) * ATLAS_SIZE + ax + col) * 4) as usize;
                let i = (row * w + col) as usize;
                let px = match img.content {
                    SwashContent::Mask => [255, 255, 255, img.data[i]],
                    SwashContent::Color => [img.data[i * 4], img.data[i * 4 + 1], img.data[i * 4 + 2], img.data[i * 4 + 3]],
                    // Subpixel masks are not requested; treat the green channel as coverage if one shows up.
                    SwashContent::SubpixelMask => [255, 255, 255, img.data[i * 4 + 1]],
                };
                self.atlas.rgba[dst..dst + 4].copy_from_slice(&px);
            }
        }
        self.atlas.version += 1;
        let e = Some(([ax, ay, w, h], [img.placement.left, img.placement.top]));
        self.atlas.map.insert(key, e);
        Ok(e)
    }
}
