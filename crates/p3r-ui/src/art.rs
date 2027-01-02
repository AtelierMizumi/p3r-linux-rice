//! Flat pieces shared by the Camp sub-screens: slanted planes, game sprites, the guide line and the key prompts.
//! Everything is on the 1920x1080 canvas. Positions and colours are measured on the 1280x720 footage
//! (`p3r-reload-menu/data/measurements/*-layout.json`) unless a comment says otherwise.

use crate::letters::{Letter, GUIDE_HALO, GUIDE_LETTERS, LETTERS};
use crate::root::{mul, unpack, ColourOrder, SceneError, SceneItem, SceneVertex};
use crate::shared::Shared;
use crate::skill::TextRun;
use p3r_data::Plg;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub type Rgba = [u8; 4];
pub const WHITE: Rgba = [255; 4];
pub const BLACK: Rgba = [0, 0, 0, 255];
/// Unselected list text.
pub const CYAN: Rgba = [0, 252, 255, 255];
/// Upper edge of the one selected row.
pub const EDGE_RED: Rgba = [235, 0, 0, 255];
/// Giant cropped titles on the white planes.
pub const TITLE_GREY: Rgba = [179, 179, 179, 255];
pub const CARD_NAVY: Rgba = [12, 12, 85, 255];
pub const CARD_CYAN: Rgba = [105, 255, 255, 255];
/// Makoto's shadow where it falls on a white plane.
pub const SHADOW_GREY: Rgba = [154, 163, 182, 255];
const GUIDE_DARK: Rgba = [16, 18, 28, 235];
/// Edge of the key prompts. The game has a paler [74, 88, 112], on which the names cannot be read over its white planes.
const KEY_EDGE: Rgba = [22, 30, 62, 255];
/// Their face (`T_UI_Keyhelp_Camp_00`, footage frame 400).
const KEY_NAVY: Rgba = [6, 8, 84, 255];

/// Something drawn behind Makoto.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    /// An opaque plane that catches Makoto's shadow.
    Plate(SceneItem),
    Shape(SceneItem),
    /// Drawn only where a plate can be seen.
    OnPlate(SceneItem),
    Sprite(SpriteAt),
    /// A polygon of `PLG_UI_Camp`.
    Plg { name: &'static str, pos: [f32; 2], scale: f32, angle: f32, tint: Rgba },
    /// A part of a picture, its corners with their places on it in pixels. Nothing is drawn while it is not loaded.
    Picture(PartyPicture, SceneItem),
}

/// The large pictures of people. Those of the Stats card go by the number of the member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartyPicture {
    Portrait(usize),
    Shadow(usize),
    /// Of a social link, by its arcana from 0, and the shade it throws.
    Bust(usize),
    BustShadow(usize),
}

/// A sprite of `SPR_UI_Camp` by index.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteAt {
    pub id: usize,
    pub pos: [f32; 2],
    /// The point of the sprite that lies on `pos` and that it turns about, in sprite pixels from its top left corner.
    /// `None` is the middle.
    pub pivot: Option<[f32; 2]>,
    pub scale: [f32; 2],
    pub angle: f32,
    pub tint: Rgba,
}

/// Every sprite a sub-screen draws. The daemon packs exactly these into one small texture.
pub mod sprite {
    pub const DIGIT0: usize = 970;
    /// Profiles of the party for a row of the list, black and then white, in the order of `stats_art::MEMBERS`.
    pub const PROFILES: [usize; 9] = [200, 201, 202, 203, 204, 209, 207, 205, 206];
    pub const PROFILE_CHOSEN: usize = 20;
    pub const LINE: usize = 261;
    pub const LINK_ARROW: usize = 294;
    pub const LINK_ARROW_EDGE: usize = 295;
    /// "ARCANA" on the sheet of a Persona and on the page of a link.
    pub const ARCANA: usize = 321;
    pub const LINK_ARCANA: usize = 820;
    /// The names of the arcana, 0..=21, from the Fool on.
    pub const ARCANA_NAME0: usize = 755;
    pub const SHEET_ARROW: usize = 351;
    pub const SHEET_ARROW_EDGE: usize = 352;
    pub const RANK_EDGE1: usize = 791;
    pub const STAR: usize = 822;
    pub const LINK_LIST: usize = 824;
    /// The card of the protagonist and the spark on it.
    pub const TAROT: usize = 355;
    pub const TAROT_SPARK: usize = 356;
    pub const PAGE_ARROW: usize = 604;
    pub const PAGE_ARROW_EDGE: usize = 605;
    pub const PAGE_DOT: usize = 606;
    pub const TALL_SLASH: usize = 608;
    /// The marks of the ways to attack: pierce, strike, slash.
    pub const PIERCE: usize = 668;
    pub const STRIKE: usize = 669;
    pub const SLASHING: usize = 670;
    /// The light streaks of the Evoker on Skill: across, to the upper right, and the long one to the lower left.
    pub const STREAK_ACROSS: usize = 171;
    pub const STREAK_UP: usize = 172;
    pub const STREAK_LONG: usize = 173;
    pub const INFO: usize = 193;
    pub const SLASH: usize = 243;
    pub const NEW: usize = 291;
    pub const DOT: usize = 296;
    pub const DOT_RING: usize = 297;
    pub const CARD: usize = 750;
    /// Whole and a little larger: the edge of the other.
    pub const CARD_EDGE: usize = 751;
    pub const RANK: usize = 780;
    /// Rank digits 1..=10.
    pub const RANK1: usize = 781;
    pub const LIST: usize = 807;
    pub const SOCIAL_LINK: usize = 808;
    pub const COL_NO: usize = 866;
    pub const COL_QUEST: usize = 867;
    pub const COL_NAME: usize = 868;
    pub const COL_STATUS: usize = 870;
    pub const BOX: usize = 923;
    /// The words of the game for a task, drawn: in progress, done, and the two headings.
    pub const IN_PROGRESS: usize = 913;
    pub const DONE: usize = 915;
    pub const TASK: usize = 939;
    pub const DETAILS: usize = 945;
    pub const PROFILE_HEAD: usize = 986;
    pub const DASHES: usize = 942;
    pub const BUTTERFLY: usize = 959;
    pub const BUTTERFLY_CYAN: usize = 962;
    /// Small month numbers 1..=12.
    pub const MONTH1: usize = 1191;
    pub const MOON_FULL: usize = 1205;
    pub const MOON_NEW: usize = 1206;
    pub const MOON_LAST: usize = 1207;
    pub const MOON_FIRST: usize = 1208;
    /// Day numbers 1..=31.
    pub const DAY1: usize = 1211;
    /// The arcana in Roman numerals, 0..=20. The one after them is XX once more.
    pub const ARCANA0: usize = 725;
    pub const TRIANGLE: usize = 1243;
    pub const NOTE_DOT: usize = 1245;
    pub const TODAY: usize = 1246;
    pub const SUNDAY: usize = 1253;
    pub const CALENDAR: usize = 1279;
    /// The pictures of items have an atlas of their own (`item_icon::USED`): they are counted from here on.
    pub const ITEM_ICON: usize = 10_000;
    /// The round mark with an E on what is worn, for the same place as the picture.
    pub const WORN: usize = 1117;
    pub const CROSSHAIR: usize = 1069;

    pub fn all() -> Vec<usize> {
        let mut v = vec![
            STREAK_ACROSS, STREAK_UP, STREAK_LONG, INFO, SLASH, NEW, DOT, DOT_RING, CARD, CARD_EDGE, RANK, LIST, SOCIAL_LINK, COL_NO,
            COL_QUEST, COL_NAME, COL_STATUS, BOX, MOON_FULL, MOON_NEW, MOON_LAST, MOON_FIRST, TRIANGLE, NOTE_DOT, TODAY, CALENDAR,
        ];
        v.extend([WORN, CROSSHAIR, LINE, TAROT, TAROT_SPARK, PAGE_ARROW, PAGE_ARROW_EDGE, PAGE_DOT, TALL_SLASH, PIERCE, STRIKE, SLASHING]);
        v.extend([LINK_ARROW, LINK_ARROW_EDGE, ARCANA, LINK_ARCANA, SHEET_ARROW, SHEET_ARROW_EDGE, STAR, LINK_LIST]);
        v.extend([IN_PROGRESS, DONE, TASK, DETAILS, PROFILE_HEAD, DASHES, BUTTERFLY, BUTTERFLY_CYAN]);
        v.extend(ARCANA_NAME0..ARCANA_NAME0 + 22);
        v.extend(RANK_EDGE1..RANK_EDGE1 + 10);
        v.extend(PROFILES.iter().flat_map(|p| [*p, *p + PROFILE_CHOSEN]));
        v.extend(DIGIT0..DIGIT0 + 10);
        v.extend(RANK1..RANK1 + 10);
        v.extend(ARCANA0..ARCANA0 + 21);
        v.extend(MONTH1..MONTH1 + 12);
        v.extend(DAY1..DAY1 + 31);
        v.extend(SUNDAY..SUNDAY + 7);
        v
    }
}

/// What one screen is made of, back to front: `under`, Makoto, `shapes`, `sprites`, `texts`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Art {
    pub under: Vec<Piece>,
    /// Before Makoto, below everything else.
    pub front: Vec<SpriteAt>,
    pub shapes: Vec<SceneItem>,
    pub sprites: Vec<SpriteAt>,
    pub icons: Vec<IconAt>,
    pub texts: Vec<TextRun>,
    /// The classroom of the game's brightness setting, over the shapes.
    pub picture: Option<PictureAt>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PictureAt {
    pub rect: [f32; 4],
    /// How far the upper edge is moved to the right.
    pub lean: f32,
    /// What each of its colours is multiplied by, as the screen counts them.
    pub light: [f32; 3],
    /// The same for its left half, where it has two.
    pub day: [f32; 3],
}

/// The picture of an application on top of the shapes; its first letter where there is none.
#[derive(Debug, Clone, PartialEq)]
pub struct IconAt {
    /// Desktop file id, or the name its window gives.
    pub key: String,
    pub letter: TextRun,
    pub centre: [f32; 2],
}

/// Side of an application's picture on the canvas.
pub const ICON_SIDE: f32 = 44.0;

/// A convex polygon.
pub fn poly(name: impl Into<String>, pts: &[[f32; 2]], rgba: Rgba) -> SceneItem {
    SceneItem {
        name: name.into(),
        vertices: pts.iter().map(|p| SceneVertex { pos: *p, uv: [0.0, 0.0], rgba }).collect(),
        indices: (1..pts.len().saturating_sub(1) as u32).flat_map(|i| [0, i, i + 1]).collect(),
    }
}

/// A box whose sides lean: the lower edge is shifted by `lean`.
pub fn slab(name: impl Into<String>, [x, y, w, h]: [f32; 4], lean: f32, rgba: Rgba) -> SceneItem {
    poly(name, &[[x, y], [x + w, y], [x + w + lean, y + h], [x + lean, y + h]], rgba)
}

/// A box with round corners.
pub fn pill(name: impl Into<String>, [x, y, w, h]: [f32; 4], r: f32, rgba: Rgba) -> SceneItem {
    let r = r.min(h / 2.0).min(w / 2.0);
    let corners = [(x + w - r, y + r, -90.0f32), (x + w - r, y + h - r, 0.0), (x + r, y + h - r, 90.0), (x + r, y + r, 180.0)];
    let pts: Vec<[f32; 2]> = corners
        .iter()
        .flat_map(|(cx, cy, a0)| {
            (0..=6).map(move |k| {
                let a = (a0 + 15.0 * k as f32).to_radians();
                [cx + r * a.cos(), cy + r * a.sin()]
            })
        })
        .collect();
    poly(name, &pts, rgba)
}

/// A flat ring from radius `r0` to `r1`.
pub fn ring(name: impl Into<String>, c: [f32; 2], r0: f32, r1: f32, rgba: Rgba) -> SceneItem {
    const N: u32 = 180;
    let at = |k: u32, r: f32| {
        let a = (k as f32 / N as f32) * std::f32::consts::TAU;
        SceneVertex { pos: [c[0] + r * a.cos(), c[1] + r * a.sin()], uv: [0.0, 0.0], rgba }
    };
    SceneItem {
        name: name.into(),
        vertices: (0..=N).flat_map(|k| [at(k, r0), at(k, r1)]).collect(),
        indices: (0..N).flat_map(|k| [2 * k, 2 * k + 1, 2 * k + 2, 2 * k + 2, 2 * k + 1, 2 * k + 3]).collect(),
    }
}

/// A soft round light: `rgba` in the middle, nothing at the edge.
pub fn glow(name: impl Into<String>, c: [f32; 2], r: [f32; 2], rgba: Rgba) -> SceneItem {
    const N: u32 = 48;
    const RINGS: u32 = 8;
    let mut vertices = Vec::new();
    for k in 0..=RINGS {
        let t = k as f32 / RINGS as f32;
        let fade = (1.0 - t * t).powi(2);
        let rgba = [rgba[0], rgba[1], rgba[2], (rgba[3] as f32 * fade).round() as u8];
        vertices.extend((0..=N).map(|i| {
            let (s, co) = (i as f32 / N as f32 * std::f32::consts::TAU).sin_cos();
            SceneVertex { pos: [c[0] + r[0] * t * co, c[1] + r[1] * t * s], uv: [0.0, 0.0], rgba }
        }));
    }
    let row = N + 1;
    let quad = |k: u32, i: u32| [k * row + i, (k + 1) * row + i, k * row + i + 1, k * row + i + 1, (k + 1) * row + i, (k + 1) * row + i + 1];
    SceneItem { name: name.into(), vertices: vertices.into(), indices: (0..RINGS).flat_map(|k| (0..N).flat_map(move |i| quad(k, i))).collect() }
}

/// A polygon of `PLG_UI_Camp`, turned by `angle` degrees about its own origin.
pub fn plg_shape(plg: &Plg, name: &str, pos: [f32; 2], scale: f32, angle: f32, tint: Rgba) -> Result<SceneItem, SceneError> {
    let p = plg.polygon(name).ok_or_else(|| SceneError::MissingPolygon(name.to_string()))?;
    let (s, c) = angle.to_radians().sin_cos();
    Ok(SceneItem {
        name: format!("camp_plg:{name}"),
        vertices: p
            .vertices
            .iter()
            .zip(&p.colors_packed)
            .map(|(v, col)| {
                let (x, y) = (v[0] * scale, v[1] * scale);
                SceneVertex { pos: [pos[0] + x * c - y * s, pos[1] + x * s + y * c], uv: [0.0, 0.0], rgba: mul(unpack(*col, ColourOrder::Rgba), tint) }
            })
            .collect(),
        indices: p.indices.clone().into(),
    })
}

/// Rough width of a line of text. Only for layout decisions (wrapping, spacing of the key prompts): drawing measures.
pub fn text_width(s: &str, px: f32) -> f32 {
    s.chars()
        .map(|c| match c {
            'i' | 'l' | 'I' | 'j' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' => 0.27,
            ' ' | 't' | 'f' | 'r' | '(' | ')' | '[' | ']' | '-' | '/' => 0.36,
            'm' | 'w' | 'M' | 'W' | '@' | '%' => 0.86,
            c if c.is_ascii_uppercase() => 0.64,
            c if c.is_ascii() => 0.52,
            c if (c as u32) < 0x1100 => 0.56,
            _ => 1.0,
        })
        .sum::<f32>()
        * px
}

/// Breaks `s` into at most `lines` lines of `width`; the last one carries all the rest (drawing cuts it).
pub fn wrap(s: &str, px: f32, width: f32, lines: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![String::new()];
    for word in s.split_whitespace() {
        let mut word = word.to_string();
        loop {
            let last = out.len() == lines;
            let cur = out.last_mut().expect("never empty");
            let joined = if cur.is_empty() { word.clone() } else { format!("{cur} {word}") };
            if last || text_width(&joined, px) <= width {
                *cur = joined;
                break;
            }
            if !cur.is_empty() {
                out.push(String::new());
                continue;
            }
            // One word wider than the line (a path, a link): cut it.
            let mut head = String::new();
            for c in word.chars() {
                if text_width(&head, px) + text_width(&c.to_string(), px) > width {
                    break;
                }
                head.push(c);
            }
            if head.is_empty() {
                head.extend(word.chars().next());
            }
            word = word[head.len()..].to_string();
            *cur = head;
            if word.is_empty() {
                break;
            }
            out.push(String::new());
        }
    }
    out
}

/// A word in the heavy slanted capitals of the menus, set about its own middle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Word<'a> {
    pub text: &'a str,
    pub centre: [f32; 2],
    /// Height of a capital, and the size its width is taken from: they differ where a word is squeezed.
    pub cap: [f32; 2],
    pub angle: f32,
}

/// Height of a capital in `LETTERS`.
const CAP: f32 = 8000.0;

type Cut = (Shared<SceneVertex>, Shared<u32>);

impl Word<'_> {
    /// Width at a cap height of 1.
    pub fn width(text: &str) -> f32 {
        letters_of(text).map(|l| l.1 as f32).sum::<f32>() / CAP
    }

    /// Whether `p` lies in the box around the word, and how far from its middle line (0 to 1).
    pub fn hit(&self, p: [f32; 2]) -> Option<f32> {
        let (s, c) = self.angle.to_radians().sin_cos();
        let (dx, dy) = (p[0] - self.centre[0], p[1] - self.centre[1]);
        let across = (dx * c + dy * s).abs() / (Word::width(self.text) * self.cap[0] / 2.0);
        let down = (dy * c - dx * s).abs() / (self.cap[1] / 2.0);
        (across <= 1.0 && down <= 1.0).then_some(down)
    }

    fn triangles(&self) -> Vec<[[f32; 2]; 3]> {
        let (s, c) = self.angle.to_radians().sin_cos();
        let mut pen = -Word::width(self.text) / 2.0;
        let mut out = Vec::new();
        for (_, advance, pts, idx) in letters_of(self.text) {
            let at = |i: u16| {
                let [x, y] = pts[i as usize];
                let (x, y) = ((pen + x as f32 / CAP) * self.cap[0], (0.5 - y as f32 / CAP) * self.cap[1]);
                [self.centre[0] + x * c - y * s, self.centre[1] + x * s + y * c]
            };
            out.extend(idx.chunks_exact(3).map(|t| [at(t[0]), at(t[1]), at(t[2])]));
            pen += *advance as f32 / CAP;
        }
        out
    }

    pub fn shape(&self, name: impl Into<String>, rgba: Rgba) -> SceneItem {
        self.kept(name, &[], rgba, || {
            let (s, c) = self.angle.to_radians().sin_cos();
            let mut pen = -Word::width(self.text) / 2.0;
            let (mut vertices, mut indices) = (Vec::new(), Vec::new());
            for (_, advance, pts, idx) in letters_of(self.text) {
                let first = vertices.len() as u32;
                vertices.extend(pts.iter().map(|&[x, y]| {
                    let (x, y) = ((pen + x as f32 / CAP) * self.cap[0], (0.5 - y as f32 / CAP) * self.cap[1]);
                    SceneVertex { pos: [self.centre[0] + x * c - y * s, self.centre[1] + x * s + y * c], uv: [0.0, 0.0], rgba }
                }));
                indices.extend(idx.iter().map(|i| first + u32::from(*i)));
                pen += *advance as f32 / CAP;
            }
            (vertices.into(), indices.into())
        })
    }

    /// What `make` gives, made once for the same word in the same place: a menu that stands still shows it in every frame.
    fn kept(&self, name: impl Into<String>, plane: &[[f32; 2]], rgba: Rgba, make: impl FnOnce() -> Cut) -> SceneItem {
        type Key = (String, Vec<u32>, Rgba);
        thread_local!(static KEPT: RefCell<HashMap<Key, Cut>> = RefCell::default());
        let place = self.centre.iter().chain(&self.cap).chain([&self.angle]).chain(plane.iter().flatten()).map(|v| v.to_bits()).collect();
        let (vertices, indices) = KEPT.with_borrow_mut(|kept| {
            // While the words come in, every frame has its own.
            if kept.len() > 60 {
                kept.clear();
            }
            kept.entry((self.text.to_string(), place, rgba)).or_insert_with(make).clone()
        });
        SceneItem { name: name.into(), vertices, indices }
    }

    /// The word seen through moving water: soft edges `blur` wide, lines that waver, and patches where the light takes it
    /// away. Built of small triangles, several faint copies on top of each other.
    pub fn under_water(&self, name: impl Into<String>, rgba: Rgba, seconds: f32, blur: f32) -> SceneItem {
        const COPIES: usize = 6;
        let each = 1.0 - (1.0 - rgba[3] as f32 / 255.0).powf(1.0 / COPIES as f32);
        let mesh = self.fine_mesh();
        let (sin, cos) = self.angle.to_radians().sin_cos();
        // The water moves a corner the same way in every triangle and every copy: worked out once.
        let wet: Vec<([f32; 2], u8)> = mesh.0.iter().map(|&[px, py]| {
            let (x, y) = (self.centre[0] + px * cos - py * sin, self.centre[1] + px * sin + py * cos);
            let sway = 2.5 * (y / 17.0 + seconds * 2.1).sin();
            // Slow blobs some 90 wide; where they peak the word is gone.
            let light = (x / 31.0 + seconds * 0.7).sin() + (y / 23.0 - seconds * 0.5).sin() + ((x + y) / 47.0 + seconds * 0.9).sin();
            let there = 1.0 - ((light - 1.45) / 0.5).clamp(0.0, 1.0);
            ([x + sway, y], (255.0 * each * there).round() as u8)
        }).collect();
        let mut vertices = Vec::with_capacity(wet.len() * COPIES);
        let mut indices = Vec::with_capacity(mesh.1.len() * COPIES);
        for k in 0..COPIES {
            let (s, c) = (k as f32 / COPIES as f32 * std::f32::consts::TAU).sin_cos();
            let first = vertices.len() as u32;
            vertices.extend(wet.iter().map(|(p, alpha)| SceneVertex { pos: [p[0] + blur * c, p[1] + blur * s], uv: [0.0, 0.0], rgba: [rgba[0], rgba[1], rgba[2], *alpha] }));
            indices.extend(mesh.1.iter().map(|i| first + i));
        }
        SceneItem { name: name.into(), vertices: vertices.into(), indices: indices.into() }
    }

    /// The word in small triangles about its own middle, not turned, each corner once. Cut on first use and kept: it is
    /// the same in every frame, and cutting it was most of what a frame of the System page cost.
    fn fine_mesh(&self) -> Rc<FineMesh> {
        thread_local!(static CUT: RefCell<HashMap<(String, [u32; 2]), Rc<FineMesh>>> = RefCell::default());
        let key = (self.text.to_string(), self.cap.map(f32::to_bits));
        CUT.with_borrow_mut(|cut| {
            cut.entry(key).or_insert_with(|| {
                let mut small = Vec::new();
                for t in (Word { centre: [0.0; 2], angle: 0.0, ..*self }).triangles() {
                    split(t, 18.0, &mut small);
                }
                let mut seen: HashMap<[u32; 2], u32> = HashMap::new();
                let mut corners = Vec::new();
                let indices = small.iter().flatten().map(|p| {
                    *seen.entry(p.map(f32::to_bits)).or_insert_with(|| {
                        corners.push(*p);
                        corners.len() as u32 - 1
                    })
                }).collect();
                Rc::new((corners, indices))
            }).clone()
        })
    }

    /// The part of the word that lies on a convex plane.
    pub fn shape_on(&self, name: impl Into<String>, plane: &[[f32; 2]], rgba: Rgba) -> SceneItem {
        self.kept(name, plane, rgba, || {
            let parts: Vec<_> = self.triangles().iter().map(|t| clip(t, plane)).collect();
            let m = mesh("", parts.iter().map(|p| p.as_slice()), rgba);
            (m.vertices, m.indices)
        })
    }
}

/// Corners, and three of them for each triangle.
type FineMesh = (Vec<[f32; 2]>, Vec<u32>);

/// Halves the longest side until none is longer than `most`.
fn split(t: [[f32; 2]; 3], most: f32, out: &mut Vec<[[f32; 2]; 3]>) {
    let side = |i: usize| (t[i][0] - t[(i + 1) % 3][0]).hypot(t[i][1] - t[(i + 1) % 3][1]);
    let i = (0..3).max_by(|a, b| side(*a).total_cmp(&side(*b))).unwrap_or(0);
    if side(i) <= most {
        out.push(t);
        return;
    }
    let (a, b, c) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
    let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    split([a, m, c], most, out);
    split([m, b, c], most, out);
}

fn letters_of(text: &str) -> impl Iterator<Item = &'static Letter> + '_ {
    text.chars().filter_map(|c| LETTERS.iter().find(|l| l.0 == c.to_ascii_uppercase()))
}

/// One line in the slanted letters of the guide, standing on `base` from `left`. The game sets the question at the lower
/// right and the names of the keys in such letters; its lists and names are in Amrys.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuideLine<'a> {
    pub text: &'a str,
    pub left: f32,
    pub base: f32,
    /// Height of a capital.
    pub cap: f32,
    /// Without the lean, as on the keys and in the small "Guide".
    pub upright: bool,
}

/// Tangent of the lean of `GUIDE_LETTERS`.
const GUIDE_LEAN: f32 = 0.1655;
const UPRIGHT_GAP: f32 = 0.6;

impl GuideLine<'_> {
    pub fn width(text: &str, cap: f32) -> f32 {
        guide_letters(text).map(|l| l.1 as f32).sum::<f32>() / CAP * cap
    }

    /// Small upright words are set wider apart.
    fn upright_width(text: &str, cap: f32) -> f32 {
        Self::width(text, cap) + UPRIGHT_GAP * text.chars().count() as f32
    }

    /// Small upright words are bolder in the game: drawn twice, a little apart.
    fn strokes(&self) -> &'static [[f32; 2]] {
        if self.upright { &[[-0.4, 0.0], [0.4, 0.0]] } else { &[[0.0, 0.0]] }
    }

    /// The bare line in one colour.
    pub fn plain(&self, name: &str, rgba: Rgba) -> SceneItem {
        self.shape(&GUIDE_LETTERS, name.into(), &[[0.0, 0.0]], rgba)
    }

    /// The line drawn once for each of `offsets`, as one shape.
    fn shape(&self, table: &'static [Letter], name: String, offsets: &[[f32; 2]], rgba: Rgba) -> SceneItem {
        let k = self.cap / CAP;
        let lean = if self.upright { GUIDE_LEAN } else { 0.0 };
        let (mut vertices, mut indices) = (Vec::new(), Vec::new());
        for [dx, dy] in offsets {
            let mut pen = self.left + dx;
            for (_, advance, pts, idx) in letters_in(table, self.text) {
                let first = vertices.len() as u32;
                vertices.extend(pts.iter().map(|[x, y]| {
                    let (x, y) = (*x as f32, *y as f32);
                    SceneVertex { pos: [pen + (x - y * lean) * k, self.base + dy - y * k], uv: [0.0, 0.0], rgba }
                }));
                indices.extend(idx.iter().map(|i| first + *i as u32));
                pen += *advance as f32 * k + if self.upright { UPRIGHT_GAP } else { 0.0 };
            }
        }
        SceneItem { name, vertices: vertices.into(), indices: indices.into() }
    }
}

fn guide_letters(text: &str) -> impl Iterator<Item = &'static Letter> + '_ {
    letters_in(&GUIDE_LETTERS, text)
}

fn letters_in<'a>(table: &'static [Letter], text: &'a str) -> impl Iterator<Item = &'static Letter> + 'a {
    text.chars().filter_map(move |c| table.iter().find(|l| l.0 == c))
}

/// Six steps around a letter, `r` away.
fn around(r: f32) -> [[f32; 2]; 6] {
    std::array::from_fn(|i| {
        let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
        [c * r, s * r]
    })
}

pub(crate) fn mesh<'a>(name: impl Into<String>, polys: impl Iterator<Item = &'a [[f32; 2]]>, rgba: Rgba) -> SceneItem {
    let (mut vertices, mut indices) = (Vec::new(), Vec::new());
    for p in polys.filter(|p| p.len() > 2) {
        let first = vertices.len() as u32;
        vertices.extend(p.iter().map(|q| SceneVertex { pos: *q, uv: [0.0, 0.0], rgba }));
        indices.extend((1..p.len() as u32 - 1).flat_map(|i| [first, first + i, first + i + 1]));
    }
    SceneItem { name: name.into(), vertices: vertices.into(), indices: indices.into() }
}

/// The triangles of a plane that may bend inwards, by cutting off its ears.
pub(crate) fn ears(pts: &[[f32; 2]]) -> Vec<[[f32; 2]; 3]> {
    let cross = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let turn = (0..pts.len()).map(|i| pts[i][0] * pts[(i + 1) % pts.len()][1] - pts[(i + 1) % pts.len()][0] * pts[i][1]).sum::<f32>().signum();
    let mut left = pts.to_vec();
    let mut out = Vec::new();
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&i| {
            let [a, b, c] = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
            cross(a, b, c) * turn > 0.0
                && left.iter().filter(|p| ![a, b, c].contains(p)).all(|&p| ![cross(a, b, p), cross(b, c, p), cross(c, a, p)].iter().all(|v| v * turn >= 0.0))
        });
        // Corners in one line have no ear: any of them may go.
        let i = ear.unwrap_or(0);
        if ear.is_some() {
            out.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        }
        left.remove(i);
    }
    if let [a, b, c] = left[..] {
        out.push([a, b, c]);
    }
    out
}

/// `poly` cut to the convex `plane` (Sutherland and Hodgman).
pub(crate) fn clip(poly: &[[f32; 2]], plane: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let side = |a: [f32; 2], b: [f32; 2], p: [f32; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    let n = plane.len();
    let turn = (1..n - 1).map(|i| side(plane[0], plane[i], plane[i + 1])).sum::<f32>().signum();
    let mut out = poly.to_vec();
    for i in 0..n {
        let (a, b) = (plane[i], plane[(i + 1) % n]);
        let from = std::mem::take(&mut out);
        for (k, &p) in from.iter().enumerate() {
            let q = from[(k + 1) % from.len()];
            let (dp, dq) = (side(a, b, p) * turn, side(a, b, q) * turn);
            if dp >= 0.0 {
                out.push(p);
            }
            if (dp >= 0.0) != (dq >= 0.0) {
                let t = dp / (dp - dq);
                out.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
            }
        }
    }
    out
}

impl Art {
    pub fn text(&mut self, role: &'static str, text: impl Into<String>, [x, y, w, h]: [f32; 4], px: f32, color: Rgba) {
        self.texts.push(TextRun { role, text: text.into(), x, y, max_width: w, h, px, color, selected: false });
    }

    /// White letters with an edge, readable on water and on the white planes alike. `glow` lets the edge fade out, as
    /// around the question; the names of the keys have a plain one.
    pub fn guide_line(&mut self, role: &str, line: GuideLine, edge: Rgba, width: f32, glow: bool) {
        if glow {
            self.shapes.push(line.shape(&GUIDE_HALO, format!("{role}_glow"), &around(width * 1.5), [edge[0], edge[1], edge[2], 42]));
        }
        // The six copies lie on each other, so a faint colour is dense at the letter and thin outside.
        // Dense enough for the white planes: there the edge alone carries the letters.
        let edge = if glow { [edge[0], edge[1], edge[2], 190] } else { edge };
        self.shapes.push(line.shape(&GUIDE_HALO, format!("{role}_edge"), &around(width), edge));
        self.shapes.push(line.shape(&GUIDE_LETTERS, format!("{role}:{}", line.text), line.strokes(), WHITE));
    }

    /// How much there is of each kind, for [`Self::carry`].
    pub(crate) fn mark(&self) -> [usize; 6] {
        [self.under.len(), self.front.len(), self.shapes.len(), self.sprites.len(), self.icons.len(), self.texts.len()]
    }

    /// Moves what was added since `mark` and lets it fade.
    pub(crate) fn carry(&mut self, mark: [usize; 6], [dx, dy]: [f32; 2], alpha: f32) {
        if dx == 0.0 && dy == 0.0 && alpha >= 1.0 {
            return;
        }
        let [under, front, shapes, sprites, icons, texts] = mark;
        let thin = |c: Rgba| [c[0], c[1], c[2], (c[3] as f32 * alpha.clamp(0.0, 1.0)).round() as u8];
        let shape = |s: &mut SceneItem| s.vertices = s.vertices.iter().map(|v| SceneVertex { pos: [v.pos[0] + dx, v.pos[1] + dy], rgba: thin(v.rgba), ..*v }).collect::<Vec<_>>().into();
        let sprite = |s: &mut SpriteAt| (s.pos, s.tint) = ([s.pos[0] + dx, s.pos[1] + dy], thin(s.tint));
        for p in &mut self.under[under..] {
            match p {
                Piece::Plate(s) | Piece::Shape(s) | Piece::OnPlate(s) | Piece::Picture(_, s) => shape(s),
                Piece::Sprite(s) => sprite(s),
                Piece::Plg { pos, tint, .. } => (*pos, *tint) = ([pos[0] + dx, pos[1] + dy], thin(*tint)),
            }
        }
        self.front[front..].iter_mut().chain(&mut self.sprites[sprites..]).for_each(sprite);
        // The guide row is made of pictures that are drawn once and kept. They cannot fade either.
        let guide = |s: &SceneItem| ["guide", "help", "key"].iter().any(|n| s.name.starts_with(n));
        let page = self.shapes.split_off(shapes);
        self.shapes.extend(page.into_iter().filter(|s| alpha >= 0.5 || !guide(s)).map(|mut s| {
            if !guide(&s) {
                shape(&mut s);
            }
            s
        }));
        let text = |t: &mut TextRun| (t.x, t.y, t.color) = (t.x + dx, t.y + dy, thin(t.color));
        for i in &mut self.icons[icons..] {
            i.centre = [i.centre[0] + dx, i.centre[1] + dy];
            text(&mut i.letter);
        }
        // The pictures of programs cannot fade: they go half way.
        if alpha < 0.5 {
            self.icons.truncate(icons);
        }
        self.texts[texts..].iter_mut().for_each(text);
    }

    pub fn sprite(&mut self, id: usize, centre: [f32; 2], scale: f32, tint: Rgba) {
        self.sprites.push(SpriteAt { id, pos: centre, pivot: None, scale: [scale; 2], angle: 0.0, tint });
    }

    pub fn sprite_at(&mut self, id: usize, top_left: [f32; 2], scale: f32, tint: Rgba) {
        self.sprites.push(SpriteAt { id, pos: top_left, pivot: Some([0.0, 0.0]), scale: [scale; 2], angle: 0.0, tint });
    }

    /// A number in the slanted digits of the party list; `right` is where it ends.
    pub fn digits(&mut self, n: usize, right: f32, top: f32, scale: f32, tint: Rgba) {
        let s = n.to_string();
        let step = 23.0 * scale;
        for (i, c) in s.bytes().enumerate() {
            let x = right - step * (s.len() - i) as f32;
            self.sprite_at(sprite::DIGIT0 + (c - b'0') as usize, [x, top], scale, tint);
        }
    }

    /// The one white bar of a screen, with its red upper edge.
    pub fn focus(&mut self, [x, y, w, h]: [f32; 4], lean: f32) {
        self.shapes.push(slab("focus_edge", [x + 5.0, y - 7.0, w, h * 0.7], lean * 0.7, EDGE_RED));
        self.shapes.push(slab("focus", [x, y, w, h], lean, WHITE));
    }

    /// A picture of the game's items on its slanted plate. The plate is drawn too, for packs without the pictures.
    pub fn item_icon(&mut self, icon: usize, [x, y]: [f32; 2], scale: f32) {
        let (w, h, lean) = (76.0 * scale, 21.0 * scale, 8.0 * scale);
        self.shapes.push(poly("icon", &[[x - w + 2.0 * lean, y - h], [x + w, y - h], [x + w - 2.0 * lean, y + h], [x - w, y + h]], [8, 14, 88, 255]));
        if icon == crate::item_icon::MOON {
            self.sprite(sprite::ITEM_ICON + crate::item_icon::PLATE, [x, y], scale, WHITE);
        }
        self.sprite(sprite::ITEM_ICON + icon, [x, y], scale, WHITE);
    }

    /// Red arrows on both sides of the tabs.
    pub fn chevrons(&mut self, left: [f32; 2], right: [f32; 2], scale: f32) {
        for (at, dir) in [(left, 1.0), (right, -1.0)] {
            let mut part = |pts: &[[f32; 2]], c: Rgba| {
                let pts: Vec<[f32; 2]> = pts.iter().map(|p| [at[0] + (p[0] - 26.0) * scale * dir, at[1] + (p[1] - 36.0) * scale]).collect();
                self.shapes.push(poly("chevron", &pts, c));
            };
            part(&[[-10.0, 36.0], [46.0, -8.0], [46.0, 80.0]], [255, 70, 88, 130]);
            for up in [1.0f32, -1.0] {
                let y = |v: f32| 36.0 + (v - 36.0) * up;
                part(&[[0.0, 36.0], [52.0, y(-1.0)], [52.0, y(15.0)], [20.0, 36.0]], [225, 20, 36, 255]);
                part(&[[5.5, 36.0], [48.5, y(5.0)], [48.5, y(13.0)], [14.5, 36.0]], WHITE);
            }
        }
    }

    /// A slanted scrollbar: black track, white thumb.
    pub fn scrollbar(&mut self, [x, y, w, h]: [f32; 4], lean: f32, first: usize, shown: usize, total: usize) {
        if total <= shown {
            return;
        }
        let at = |t: f32| x + lean * t;
        let part = |name: &str, t0: f32, t1: f32, pad: f32, c: Rgba| {
            poly(name, &[[at(t0) - pad, y + h * t0 - pad], [at(t0) + w + pad, y + h * t0 - pad], [at(t1) + w + pad, y + h * t1 + pad], [at(t1) - pad, y + h * t1 + pad]], c)
        };
        let len = (shown as f32 / total as f32).max(0.12);
        let t = first as f32 / (total - shown) as f32 * (1.0 - len);
        self.shapes.push(part("scroll_track", 0.0, 1.0, 3.0, BLACK));
        self.shapes.push(part("scroll_thumb", t, t + len, 0.0, WHITE));
    }

    pub fn app_icon(&mut self, key: &str, name: &str, centre: [f32; 2], color: Rgba) {
        self.text("icon_centre", name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default(), [centre[0] - 50.0, centre[1] - 18.0, 100.0, 36.0], 27.0, color);
        let letter = self.texts.pop().expect("just added");
        self.icons.push(IconAt { key: key.into(), letter, centre });
    }

    /// The `Info` tag and the full text of what is selected, wrapped.
    pub fn info(&mut self, text: &str, [x, y]: [f32; 2], width: f32, lines: usize, color: Rgba) {
        if text.is_empty() {
            return;
        }
        self.sprite_at(sprite::INFO, [x, y + 5.0], 0.95, color);
        for (i, line) in wrap(text, 29.0, width, lines).into_iter().enumerate() {
            self.text("camp_info", line, [x + 100.0, y + 41.0 * i as f32, width + 40.0, 40.0], 29.0, color);
        }
    }

    /// The question at the lower right, its line, and the keys that answer it.
    pub fn guide(&mut self, question: &str, keys: &[(&str, &str)]) {
        self.guide_named("Guide", question, keys);
    }

    /// As [`Art::guide`]; the two main menus say "Command" where the others say "Guide". Places are from footage frames
    /// 400 and 560: both rows end at 1866, capitals are 30 and 25 high, the small word 12.
    pub fn guide_named(&mut self, label: &str, question: &str, keys: &[(&str, &str)]) {
        // Thirty thousand corners that are the same in every frame: made once for each set of words and pointed at after.
        thread_local!(static MADE: RefCell<HashMap<Vec<String>, Vec<SceneItem>>> = RefCell::default());
        let words = [label, question].into_iter().chain(keys.iter().flat_map(|k| [k.0, k.1])).map(String::from).collect();
        let row = MADE.with_borrow_mut(|made| {
            made.entry(words)
                .or_insert_with(|| {
                    let mut a = Art::default();
                    a.draw_guide(label, question, keys);
                    a.shapes
                })
                .clone()
        });
        self.shapes.extend(row);
    }

    /// The names of the keys alone.
    pub fn keys(&mut self, keys: &[(&str, &str)]) {
        self.guide_named("", "", keys);
    }

    fn draw_guide(&mut self, label: &str, question: &str, keys: &[(&str, &str)]) {
        const RIGHT: f32 = 1866.0;
        if !question.is_empty() {
            // Every word and key begins on a whole pixel: the same word is then the same picture on every page, and sharp.
            let left = (RIGHT - GuideLine::width(question, 30.0)).round();
            self.guide_line("guide", GuideLine { text: question, left, base: 973.0, cap: 30.0, upright: false }, GUIDE_DARK, 2.6, true);
            let line = left + GuideLine::upright_width(label, 12.0) + 3.0;
            self.shapes.push(slab("guide_line", [line, 984.0, 1920.0 - line, 6.0], 0.0, [GUIDE_DARK[0], GUIDE_DARK[1], GUIDE_DARK[2], 120]));
            self.shapes.push(slab("guide_line", [line, 986.0, 1920.0 - line, 2.0], 0.0, WHITE));
            self.guide_line("guide_label", GuideLine { text: label, left, base: 991.0, cap: 12.0, upright: true }, GUIDE_DARK, 1.5, false);
        }
        let mut x = RIGHT;
        for (key, name) in keys.iter().rev() {
            x = (x - GuideLine::width(name, 24.0)).round();
            self.guide_line("help", GuideLine { text: name, left: x, base: 1045.0, cap: 24.0, upright: false }, KEY_EDGE, 2.4, false);
            let tw = GuideLine::upright_width(key, 15.0);
            let kw = (tw + 22.0).max(34.0).ceil();
            x -= kw + 8.0;
            self.shapes.push(pill("key_edge", [x - 3.0, 1013.0, kw + 6.0, 40.0], 20.0, KEY_EDGE));
            self.shapes.push(pill("key_ring", [x, 1016.0, kw, 34.0], 17.0, WHITE));
            self.shapes.push(pill("key", [x + 3.0, 1019.0, kw - 6.0, 28.0], 14.0, KEY_NAVY));
            let k = GuideLine { text: key, left: x + (kw - tw) / 2.0, base: 1040.0, cap: 15.0, upright: true };
            self.shapes.push(k.shape(&GUIDE_LETTERS, format!("key_name:{key}"), k.strokes(), WHITE));
            x -= 20.0;
        }
    }

    /// A black slanted bar of the left-hand list, like a row of the party list: coloured wedge, name, slash.
    pub fn left_row(&mut self, name: String, y: f32, wedge: Rgba, label: &str, selected: bool, role: &'static str) {
        let h = LEFT_H;
        if selected {
            self.shapes.push(poly("left_shadow", &[[0.0, y - 5.0], [848.0, y - 5.0], [835.0, y + h - 3.0], [0.0, y + h - 3.0]], TITLE_GREY));
        }
        self.shapes.push(poly(name, &[[0.0, y], [840.0, y], [827.0, y + h], [0.0, y + h]], if selected { WHITE } else { BLACK }));
        self.shapes.push(poly("left_wedge", &[[30.0, y], [104.0, y], [218.0, y + h], [144.0, y + h]], wedge));
        self.sprite_at(sprite::SLASH, [457.0, y + 14.0], 0.93, wedge);
        self.text(role, label, [232.0, y, 226.0, h], 33.0, if selected { BLACK } else { WHITE });
        self.texts.last_mut().expect("just added").selected = selected;
    }
}

/// Height and spacing of `left_row`.
pub const LEFT_Y: f32 = 114.0;
pub const LEFT_H: f32 = 82.0;
pub const LEFT_STEP: f32 = 90.0;
/// Colours of the wedges, the party members' own.
pub const WEDGES: [Rgba; 5] = [[41, 158, 235, 255], [191, 36, 178, 255], [45, 70, 225, 255], [204, 184, 31, 255], [230, 107, 31, 255]];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plane_that_bends_inwards_is_covered_once() {
        let arrow = [[0.0, 0.0], [10.0, 0.0], [4.0, 4.0], [0.0, 10.0]];
        for pts in [arrow.to_vec(), arrow.iter().rev().copied().collect()] {
            let t = ears(&pts);
            let area: f32 = t.iter().map(|[a, b, c]| ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.0).sum();
            assert_eq!((t.len(), area), (2, 40.0));
        }
    }

    fn bounds(s: &SceneItem) -> [f32; 4] {
        s.vertices.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, v| [b[0].min(v.pos[0]), b[1].min(v.pos[1]), b[2].max(v.pos[0]), b[3].max(v.pos[1])])
    }

    #[test]
    fn the_question_is_as_wide_as_in_the_game() {
        // Footage frame 400: 490 px for capitals of 30.
        let w = GuideLine::width("Which skill do you want to use?", 30.0);
        assert!((w - 490.0).abs() < 8.0, "{w}");
    }

    #[test]
    fn every_character_of_the_guide_has_a_shape() {
        for c in "\u{2190} \u{2192} Which app? 100% (AC) \u{b7} 'x' \\ -/+".chars().filter(|c| *c != ' ') {
            assert_eq!(guide_letters(&c.to_string()).count(), 1, "{c:?}");
        }
    }

    #[test]
    fn the_question_stands_on_its_line_over_the_keys_and_all_end_together() {
        let mut a = Art::default();
        a.guide_named("Command", "Use a Skill", &[("Enter", "Open"), ("Esc", "Close")]);
        let at = |n: &str| bounds(a.shapes.iter().find(|s| s.name == n).unwrap_or_else(|| panic!("no {n}")));
        let (q, label, line, close, open) = (at("guide:Use a Skill"), at("guide_label:Command"), at("guide_line"), at("help:Close"), at("help:Open"));
        assert!(q[3] < label[1] && label[3] < close[1], "question, small word, keys from top to bottom");
        assert!((q[0] - label[0]).abs() < 4.0 && line[0] > label[2] && line[2] >= 1920.0);
        assert!((q[2] - 1866.0).abs() < 8.0 && (close[2] - 1866.0).abs() < 8.0);
        assert!(at("key_name:Enter")[2] < open[0] && open[2] < at("key_name:Esc")[0]);
        assert!(a.texts.is_empty(), "nothing of it is in the font of the lists");
    }

    fn area(s: &SceneItem) -> f32 {
        s.indices
            .chunks_exact(3)
            .map(|t| {
                let [a, b, c] = [0, 1, 2].map(|i| s.vertices[t[i] as usize].pos);
                ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.0
            })
            .sum()
    }

    #[test]
    fn a_word_is_as_wide_and_high_as_it_says_and_stands_on_its_middle() {
        let w = Word { text: "SHUT DOWN", centre: [500.0, 300.0], cap: [80.0, 80.0], angle: 0.0 };
        let s = w.shape("w", WHITE);
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for v in &s.vertices {
            for k in 0..2 {
                lo[k] = lo[k].min(v.pos[k]);
                hi[k] = hi[k].max(v.pos[k]);
            }
        }
        assert!((hi[1] - lo[1] - 80.0).abs() < 4.0, "{lo:?} {hi:?}");
        assert!((hi[0] - lo[0] - Word::width("SHUT DOWN") * 80.0).abs() < 20.0);
        assert!(((lo[0] + hi[0]) / 2.0 - 500.0).abs() < 12.0 && ((lo[1] + hi[1]) / 2.0 - 300.0).abs() < 2.0);
        assert!(w.hit([500.0, 300.0]).is_some() && w.hit([500.0, 345.0]).is_none());
        let turned = Word { angle: 90.0, ..w };
        assert!(turned.hit([500.0, 440.0]).is_some() && turned.hit([600.0, 300.0]).is_none());
    }

    #[test]
    fn a_word_cut_by_a_plane_loses_nothing_and_stays_on_it() {
        let w = Word { text: "LOG OUT", centre: [0.0, 0.0], cap: [90.0, 90.0], angle: -6.0 };
        let whole = area(&w.shape("w", WHITE));
        let halves = [[[-900.0, -900.0], [10.0, -900.0], [10.0, 900.0], [-900.0, 900.0]], [[10.0, -900.0], [10.0, 900.0], [900.0, 900.0], [900.0, -900.0]]];
        let parts = halves.map(|h| w.shape_on("h", &h, WHITE));
        assert!((area(&parts[0]) + area(&parts[1]) - whole).abs() < whole * 1e-3);
        assert!(parts[0].vertices.iter().all(|v| v.pos[0] <= 10.01) && parts[1].vertices.iter().all(|v| v.pos[0] >= 9.99));
    }
}

#[cfg(test)]
mod water_tests {
    use super::*;

    #[test]
    fn a_word_under_water_moves_without_being_cut_again() {
        let word = |x: f32, angle| Word { text: "SKILL", centre: [x, 400.0], cap: [46.0, 46.0], angle };
        let (a, b) = (word(700.0, 18.0).under_water("a", WHITE, 1.0, 2.0), word(730.0, 12.0).under_water("b", WHITE, 1.5, 2.0));
        assert_eq!(a.indices, b.indices);
        assert!(a.vertices.len() * 2 < a.indices.len(), "corners are shared: {} for {}", a.vertices.len(), a.indices.len());
        assert!(a.indices.iter().all(|i| (*i as usize) < a.vertices.len()));
        // It still covers the word it stands for, give or take the blur and the sway.
        let span = |s: &SceneItem, i: usize| s.vertices.iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v.pos[i]), h.max(v.pos[i])));
        let plain = word(700.0, 18.0).shape("p", WHITE);
        for i in [0, 1] {
            let (w, p) = (span(&a, i), span(&plain, i));
            assert!((w.0 - p.0).abs() < 5.0 && (w.1 - p.1).abs() < 5.0, "{w:?} {p:?}");
        }
    }

    #[test]
    fn a_page_that_fades_leaves_the_pictures_of_its_keys_alone() {
        // Each word of the guide row is drawn once and kept: a fading one would be a new picture in every frame.
        let faded = |alpha: f32| {
            let mut a = Art::default();
            let mark = a.mark();
            a.guide("Which one?", &[("Enter", "Go there")]);
            a.shapes.push(slab("row", [0.0, 0.0, 9.0, 9.0], 0.0, [255; 4]));
            a.carry(mark, [0.0, 0.0], alpha);
            a.shapes
        };
        let (whole, most, little) = (faded(1.0), faded(0.7), faded(0.3));
        assert!(whole.len() > 2 && most.len() == whole.len());
        for (a, b) in whole.iter().zip(&most).take(whole.len() - 1) {
            assert_eq!(a.vertices.address(), b.vertices.address(), "{}", a.name);
        }
        assert_eq!((most.last().unwrap().vertices[0].rgba[3], little.len(), little[0].name.as_str()), (179, 1, "row"));
    }
}
