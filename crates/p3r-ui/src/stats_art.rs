//! How the Stats page looks. Places, colours and times are measured on the footage of the game's Status screen
//! (`p3r-reload-menu/data/measurements/stats-layout.json`); `f` is a time in its frames, 60 a second.
use crate::art::*;
use crate::camp::{layout, CampScreenKind, CampState};
use crate::root::{SceneError, SceneItem};
use crate::stats::{model, vital, Move, StatsPage, Vital, POWER, VITALS};
use p3r_actions::camp::StatusSnapshot;
use p3r_data::Plg;

/// Who stands for each row, by the numbers of the game's pictures. The dog has the power profile.
pub const MEMBERS: [usize; 9] = [1, 2, 3, 4, 5, 6, 7, 8, 9];
/// Their colours in the party list.
const THEME: [Rgba; 9] = [
    [41, 158, 235, 255], [173, 23, 161, 255], [33, 51, 204, 255], [153, 153, 153, 255], [184, 26, 31, 255],
    [38, 199, 64, 255], [204, 189, 31, 255], [230, 107, 31, 255], [128, 125, 97, 255],
];
/// How they attack, which the card shows as an orange mark. Fuuka does not.
const MARKS: [Option<usize>; VITALS] = [
    Some(sprite::SLASHING), Some(sprite::PIERCE), Some(sprite::SLASHING), Some(sprite::STRIKE),
    Some(sprite::PIERCE), None, Some(sprite::PIERCE), Some(sprite::PIERCE),
];

const DISC: [f32; 2] = [1411.0, 118.0];
const LIST_CHECKER: Rgba = [122, 130, 154, 255];
const FLOOR: Rgba = [61, 60, 70, 255];
const CHECKER: Rgba = [30, 29, 42, 255];
const PANE: Rgba = [118, 126, 134, 156];
const WIPE: Rgba = [208, 208, 216, 255];
const WIPE_DEEP: Rgba = [175, 178, 190, 255];
const LINE_LEFT: Rgba = [255, 102, 171, 255];
const LINE_RIGHT: Rgba = [219, 10, 26, 255];
const LOAD: Rgba = [0, 240, 250, 255];
const SECOND: Rgba = [255, 235, 40, 255];
const GREY: Rgba = [170, 170, 170, 255];
const INK_GREY: Rgba = [96, 98, 110, 255];
const ALARM: Rgba = [255, 60, 70, 255];
const BADGE: Rgba = [16, 16, 16, 255];
const BADGE_RED: Rgba = [235, 0, 10, 255];
const BADGE_GREY: Rgba = [104, 104, 104, 255];

/// The glass the portrait stands behind. On a tall screen it goes on above and ends below where the portraits do.
const GLASS: [[f32; 2]; 14] = [
    [1235.0, 15.0], [1995.0, -521.0], [1966.0, 23.0], [1975.0, 174.0], [1995.0, 374.0], [1998.0, 426.0], [1855.0, 574.0],
    [1760.0, 674.0], [1676.0, 774.0], [1600.0, 874.0], [1408.0, 1080.0], [1231.0, 1270.0], [869.0, 1270.0], [848.0, 861.0],
];
const GLASS_EDGES: [(&[[f32; 2]], Rgba); 3] = [
    (&[[1995.0, -126.0], [2006.0, -126.0], [1977.0, 23.0], [1986.0, 174.0], [2006.0, 374.0], [1998.0, 426.0], [1995.0, 374.0], [1975.0, 174.0], [1966.0, 23.0]], [5, 5, 8, 145]),
    (&[[1998.0, 426.0], [2008.0, 440.0], [1881.0, 574.0], [1786.0, 674.0], [1702.0, 774.0], [1626.0, 874.0], [1262.0, 1270.0], [1231.0, 1270.0], [1408.0, 1080.0], [1600.0, 874.0], [1676.0, 774.0], [1760.0, 674.0], [1855.0, 574.0]], [5, 5, 8, 145]),
    (&[[848.0, 861.0], [857.0, 861.0], [878.0, 1270.0], [869.0, 1270.0]], [200, 205, 214, 102]),
];
/// The piece of glass in Makoto's hand, for the outline that runs to it.
const IN_HAND: [[f32; 2]; 14] = [
    [1290.0, 250.0], [1480.0, 206.0], [1640.0, 190.0], [1605.0, 230.0], [1580.0, 268.0], [1560.0, 300.0], [1540.0, 340.0],
    [1500.0, 400.0], [1440.0, 428.0], [1380.0, 440.0], [1300.0, 452.0], [1250.0, 458.0], [1180.0, 462.0], [1060.0, 430.0],
];
/// Where the whole pictures of 2048 and 1024 pixels lie, and how large one of their pixels is.
const PORTRAIT: ([f32; 2], f32, f32) = ([476.0, -774.0], 1.0, 2048.0);
const SHADOW: ([f32; 2], f32, f32) = ([562.0, -129.0], 1.48, 1024.0);

/// The sheet the card lies on: turned about the middle of the screen, and moved along itself.
#[derive(Clone, Copy)]
pub(crate) struct Sheet {
    pub by: [f32; 2],
}

pub const SHEET_ANGLE: f32 = -11.45;

impl Sheet {
    pub fn at(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let (s, c) = SHEET_ANGLE.to_radians().sin_cos();
        let (x, y) = (x + self.by[0], y + self.by[1]);
        [960.0 + x * c - y * s, 540.0 + x * s + y * c]
    }

    pub fn lay(&self, mut s: SceneItem) -> SceneItem {
        s.vertices = s.vertices.iter().map(|v| crate::root::SceneVertex { pos: self.at(v.pos), ..*v }).collect::<Vec<_>>().into();
        s
    }

    pub fn sprite(&self, id: usize, at: [f32; 2], pivot: Option<[f32; 2]>, scale: f32, tint: Rgba) -> SpriteAt {
        SpriteAt { id, pos: self.at(at), pivot, scale: [scale; 2], angle: SHEET_ANGLE, tint }
    }
}

pub(crate) fn faded(c: Rgba, by: f32) -> Rgba {
    [c[0], c[1], c[2], (c[3] as f32 * by.clamp(0.0, 1.0)).round() as u8]
}

/// How far between `wait` and `wait + frames`.
pub(crate) fn ramp(f: f32, wait: f32, frames: f32) -> f32 {
    ((f - wait) / frames).clamp(0.0, 1.0)
}

/// The curve most movements of the game have.
pub fn ease_out(t: f32) -> f32 {
    up2(t)
}

/// The curves the game names CurveUp2, CurveUp3 and CurveDown2.
pub(crate) fn up2(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(2)
}
fn up3(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}
fn down2(t: f32) -> f32 {
    t * t
}

pub(crate) fn status(state: &CampState, s: &StatusSnapshot, a: &mut Art, plg: &Plg) -> Result<(), SceneError> {
    if state.stats().shows_card() {
        card(state, s, a, plg)
    } else {
        list(state, s, a, plg)
    }
}

// ---- the list ----

/// How far above its place a row is, or `None` while it is not there.
fn row_drop(page: &StatsPage, i: usize, rows: usize, chosen: usize) -> Option<f32> {
    let f = page.age * 60.0;
    match page.moved() {
        // From above, the lowest first.
        Move::Enter => {
            let t = f - (rows - 1 - i) as f32 * 2.0;
            (t >= 0.0).then(|| -100.0 * (1.0 - t / 12.0).max(0.0).powf(3.85))
        }
        // One after another, from the top.
        Move::Open => (f < 1.0 + i as f32 * 6.0 / rows as f32).then_some(0.0),
        // Back from the foot up, the chosen one last.
        Move::Close => {
            let order = if i == chosen { rows } else { rows - 1 - i };
            (f - 36.0 >= order as f32 * 1.7).then_some(0.0)
        }
        _ => Some(0.0),
    }
}

/// How far a row has stepped out to the right.
fn row_step(page: &StatsPage, i: usize, chosen: usize) -> f32 {
    let f = page.age * 60.0;
    let out = match page.moved() {
        Move::Enter => up2(ramp(f, 28.0, 4.0)),
        Move::Face(from) if i == from => return 30.0 * (1.0 - up2(ramp(f, 0.0, 4.0))),
        Move::Face(_) => up2(ramp(f, 0.0, 4.0)),
        Move::Close => up2(ramp(f, 52.0, 4.0)),
        _ => 1.0,
    };
    if i == chosen { 30.0 * out } else { 0.0 }
}

fn list(state: &CampState, s: &StatusSnapshot, a: &mut Art, plg: &Plg) -> Result<(), SceneError> {
    let page = state.stats();
    let f = page.age * 60.0;
    let turn = if page.moved() == Move::Enter { (1.0 - up2(ramp(f, 2.0, 20.0))) * 90.0 } else { 0.0 };
    a.under.push(Piece::Plate(ring("disc", DISC, 0.0, 618.0, WHITE)));
    a.under.push(Piece::OnPlate(plg_shape(plg, "Status_SenterCircle", DISC, 1.0, 76.9 + turn, LIST_CHECKER)?));
    a.under.push(Piece::Plate(ring("circle", DISC, 650.0, 811.0, WHITE)));
    a.under.push(Piece::OnPlate(plg_shape(plg, "Status_STATUS", DISC, 1.0, -58.0 + turn, LIST_CHECKER)?));

    let chosen = state.selected();
    let rows = layout::visible_rows(CampScreenKind::Status);
    for i in 0..rows {
        let Some(drop) = row_drop(page, i, rows, chosen) else { continue };
        let [_, y, _, _] = layout::row_rect(CampScreenKind::Status, i);
        row(state, s, a, i, [row_step(page, i, chosen), y + drop], i == chosen);
    }
    if page.moved() != Move::Open {
        for (i, (k, v)) in [("System", format!("{}, {}", s.os_name, s.kernel)), ("Running for", s.uptime.clone()), ("Processor", model(&s.cpu_model))].into_iter().enumerate() {
            let y = 938.0 + 40.0 * i as f32;
            a.text("status_hw_k", k, [70.0, y, 156.0, 40.0], 25.0, [130, 196, 255, 255]);
            a.text("status_hw_v", v, [232.0, y, 620.0, 40.0], 26.0, WHITE);
        }
    }
    // The line of light that runs from the pane of the card into the piece of glass in his hand.
    if page.moved() == Move::Close && f < 42.0 {
        outline(a, f);
    }
    let arrows = if chosen == POWER { ("\u{2190} \u{2192}", "Power") } else { ("Enter", "Look closer") };
    a.guide("How is the machine doing?", &[arrows, ("R", "Refresh"), ("Esc", "Back")]);
    Ok(())
}

fn row(state: &CampState, s: &StatusSnapshot, a: &mut Art, i: usize, [x, y]: [f32; 2], chosen: bool) {
    let h = 85.0;
    let (ink, soft) = if chosen { (BLACK, INK_GREY) } else { (WHITE, [186, 192, 208, 255]) };
    let quad = |name: &str, left: f32, top: f32, foot: f32, [dx, dy]: [f32; 2], c: Rgba| poly(name, &[[x + left + dx, y + dy], [x + top + dx, y + dy], [x + foot + dx, y + h + dy], [x + left + dx, y + h + dy]], c);
    a.shapes.push(poly("row_number", &[[0.0, y], [x + 130.0, y], [x + 118.0, y + h], [0.0, y + h]], BLACK));
    if chosen {
        a.shapes.push(quad("focus_edge", 160.0, 840.0, 827.0, [8.0, -5.0], EDGE_RED));
    }
    a.shapes.push(quad(if chosen { "focus" } else { "vital" }, 300.0, 840.0, 827.0, [0.0, 0.0], if chosen { WHITE } else { BLACK }));
    a.sprites.push(SpriteAt { id: sprite::PROFILES[i] + if chosen { sprite::PROFILE_CHOSEN } else { 0 }, pos: [x + 59.0, y - 1.0], pivot: Some([0.0, 0.0]), scale: [0.42; 2], angle: 0.0, tint: WHITE });
    if i < VITALS {
        // The number the card carries large.
        a.sprites.push(SpriteAt { id: sprite::DIGIT0 + i + 1, pos: [x + 38.0, y + 43.0], pivot: None, scale: [1.05; 2], angle: -12.0, tint: [150, 154, 167, 255] });
    }
    a.sprite_at(sprite::SLASH, [x + 457.0, y + 15.0], 0.93, THEME[i]);
    let role = "status_metric_centre";
    if i == POWER {
        a.text(role, "Power", [x + 262.0, y, 176.0, h], 31.0, ink);
        a.texts.last_mut().expect("just added").selected = chosen;
        let profile = s.power.as_ref().ok().and_then(|p| p.profile.clone());
        a.text("status_pwr_centre", profile.as_deref().unwrap_or("n/a").replace('-', " "), [x + 520.0, y, 264.0, h], 32.0, ink);
        if chosen && s.power.as_ref().is_ok_and(|p| p.choices.len() > 1) {
            a.chevrons([x + 520.0, y + h / 2.0], [x + 792.0, y + h / 2.0], 0.42);
        }
        return;
    }
    let v = vital(s, i);
    a.text(role, v.name, [x + 262.0, y, 176.0, h], 31.0, ink);
    a.texts.last_mut().expect("just added").selected = chosen;
    if !v.note.is_empty() {
        a.text("status_note", v.note.clone(), [x + 500.0, y + 24.0, 180.0, 28.0], 21.0, soft);
    }
    let colour = if v.bad { ALARM } else if v.name == "Battery" { SECOND } else { LOAD };
    match v.value {
        Some(n) => {
            a.digits(n.round().max(0.0) as usize, x + 756.0, y + 10.0, 1.15, if chosen && !v.bad { BLACK } else { colour });
            a.text("status_metric_val", v.unit, [x + 761.0, y + 27.0, 64.0, 30.0], 20.0, if chosen { BLACK } else { colour });
        }
        None => a.text("status_metric_val_right", "none", [x + 660.0, y + 12.0, 150.0, 40.0], 28.0, soft),
    }
    let w = 310.0;
    let at = [x + 498.0, y + 61.0, w, 9.0];
    if chosen {
        a.shapes.push(slab("vital_shadow", [at[0] + 3.0, at[1] + 3.0, w * state.stats().fill(i, v.fill), 9.0], -3.0, BLACK));
    }
    a.shapes.push(slab("vital_track", at, -3.0, if chosen { [205, 208, 218, 255] } else { [52, 55, 70, 255] }));
    a.shapes.push(slab("vital_fill", [at[0], at[1], w * state.stats().fill(i, v.fill), 9.0], -3.0, colour));
}

fn outline(a: &mut Art, f: f32) {
    let t = up2(ramp(f, 27.0, 11.0));
    let alpha = ramp(f, 26.0, 2.0) * (1.0 - ramp(f, 37.0, 5.0));
    if alpha <= 0.0 {
        return;
    }
    let p: Vec<[f32; 2]> = GLASS.iter().zip(IN_HAND).map(|(from, to)| [0, 1].map(|k| from[k] + (to[k] - from[k]) * t)).collect();
    let sides: Vec<[[f32; 2]; 4]> = (0..p.len())
        .map(|i| {
            let (b, c) = (p[i], p[(i + 1) % p.len()]);
            let n = (c[0] - b[0]).hypot(c[1] - b[1]).max(1e-3) / 2.0;
            let o = [(c[1] - b[1]) / n, -(c[0] - b[0]) / n];
            [b, c, [c[0] + o[0], c[1] + o[1]], [b[0] + o[0], b[1] + o[1]]]
        })
        .collect();
    a.shapes.push(mesh("far:outline", sides.iter().map(|s| &s[..]), faded(WHITE, alpha)));
}

// ---- the card ----

/// The times of what is on the card, at one moment.
struct Look {
    /// 0 away below, 1 in its place.
    slid: f32,
    tint: f32,
    chrome: f32,
    text: f32,
    /// Whose words, number, badge and portrait are seen.
    said: usize,
    number: usize,
    number_x: f32,
    badge: usize,
    badge_alpha: f32,
    badge_turn: f32,
    pane: Option<usize>,
    /// Edges that run down the glass, as heights at its left end: grey to here, deeper grey to here, portrait to here.
    cover: f32,
    deep: f32,
    clear: f32,
    edges: bool,
}

const START: f32 = 150.0;

fn look(page: &StatsPage, now: usize) -> Look {
    let f = page.age * 60.0;
    let whole = START + 3300.0;
    let rest = Look {
        slid: 1.0, tint: 0.0, chrome: 1.0, text: 1.0, said: now, number: now, number_x: 0.0, badge: now, badge_alpha: 1.0, badge_turn: 0.0,
        pane: Some(now), cover: whole, deep: whole, clear: whole, edges: true,
    };
    match page.moved() {
        Move::Open => {
            // The list takes the first frames.
            let clear = |lag: f32| START + 3300.0 * down2(ramp(f, 33.0 + lag, 11.0));
            let cover = up2(ramp(f, 5.0, 20.0));
            let badge = ramp(f, 16.0, 8.0);
            Look {
                slid: up2(ramp(f, 8.0, 8.0)), chrome: ramp(f, 16.0, 6.0), text: ramp(f, 18.0, 6.0),
                badge_alpha: badge, badge_turn: -14.0 * (1.0 - badge), pane: (f > 36.5).then_some(now),
                cover: START + 2000.0 * cover, deep: clear(0.0), clear: clear(3.5), edges: cover > 0.4, ..rest
            }
        }
        Move::Change(from) => {
            let clear = |lag: f32| START + 3300.0 * down2(ramp(f, 12.8 + lag, 12.0));
            let (c, leaving) = (clear(3.5), f < 4.0);
            let out = ramp(f, 6.0, 6.0);
            let back = ramp(f, 0.0, 5.0);
            let badge = ramp(f, 5.0, 8.0);
            Look {
                text: if leaving { 1.0 - f / 4.0 } else { ramp(f, 30.5, 6.0) },
                said: if leaving { from } else { now },
                number: if f < 12.0 { from } else { now },
                number_x: if f < 12.0 { 2600.0 * out } else { -450.0 * (1.0 - up3(ramp(f, 18.0, 8.0))) },
                badge: if back < 1.0 { from } else { now },
                badge_alpha: if back < 1.0 { 1.0 - back } else { badge },
                badge_turn: if back < 1.0 { 0.0 } else { -14.0 * (1.0 - badge) },
                pane: Some(if c > START { now } else { from }),
                cover: START + 2000.0 * up2(ramp(f, 1.3, 12.0)), deep: clear(0.0), clear: c, ..rest
            }
        }
        Move::Close => {
            // Down the way it came, while the grey covers the portrait and then runs out of the pane.
            let out = ramp(f, 0.0, 14.0);
            Look {
                slid: 1.0 - down2(out), tint: out, chrome: 1.0 - ramp(f, 0.0, 6.0), text: 1.0 - ramp(f, 6.0, 8.0),
                badge_alpha: 1.0 - ramp(f, 16.0, 6.0), cover: START + 2000.0 * up2(ramp(f, 2.0, 12.0)), deep: START,
                clear: START + 3300.0 * down2(ramp(f, 18.0, 9.0)), pane: Some(now), edges: f < 24.0, ..rest
            }
        }
        _ => rest,
    }
}

/// A band across the glass between two heights at its left end; it rises to the right.
fn band(from: f32, to: f32) -> [[f32; 2]; 4] {
    const LEFT: f32 = 800.0;
    const RIGHT: f32 = 2010.0;
    let drop = (RIGHT - LEFT) * 0.435;
    [[LEFT, from], [RIGHT, from - drop], [RIGHT, to - drop], [LEFT, to]]
}

fn on_glass(name: &str, from: f32, to: f32, rgba: Rgba) -> SceneItem {
    let parts: Vec<_> = ears(&GLASS).iter().map(|t| clip(t, &band(from, to))).collect();
    mesh(name, parts.iter().map(|p| p.as_slice()), rgba)
}

/// The part of a picture behind the glass between two heights.
fn picture(which: PartyPicture, from: f32, to: f32) -> Piece {
    let (([x, y], scale, side), alpha) = match which {
        PartyPicture::Portrait(_) => (PORTRAIT, 255),
        _ => (SHADOW, 224),
    };
    let (r, b) = (x + side * scale, y + side * scale);
    let whole = [[x, y], [r, y], [r, b], [x, b]];
    let parts: Vec<_> = ears(&GLASS).iter().map(|t| clip(&clip(t, &band(from, to)), &whole)).collect();
    let mut m = mesh("far:picture", parts.iter().map(|p| p.as_slice()), [255, 255, 255, alpha]);
    m.vertices = m.vertices.iter().map(|v| crate::root::SceneVertex { uv: [(v.pos[0] - x) / scale, (v.pos[1] - y) / scale], ..*v }).collect::<Vec<_>>().into();
    Piece::Picture(which, m)
}

fn card(state: &CampState, s: &StatusSnapshot, a: &mut Art, plg: &Plg) -> Result<(), SceneError> {
    let page = state.stats();
    let now = state.selected().min(VITALS - 1);
    let l = look(page, now);
    let sheet = Sheet { by: [-348.0 * (1.0 - l.slid), 740.0 * (1.0 - l.slid)] };
    let flat = |name: &str, [x0, y0, x1, y1]: [f32; 4], c: Rgba| poly(name, &[[x0, y0], [x1, y0], [x1, y1], [x0, y1]], c);
    // A card on its way out turns into the water.
    let wet = |c: Rgba| {
        let to = [70.0, 84.0, 214.0];
        let t = l.tint * 0.7;
        [0, 1, 2, 3].map(|k| if k < 3 { (c[k] as f32 * (1.0 - t) + to[k] * t) as u8 } else { (c[3] as f32 * (1.0 - l.tint * l.tint)) as u8 })
    };

    let u = &mut a.under;
    u.push(Piece::Shape(ring("dark_disc", DISC, 0.0, 618.0, FLOOR)));
    u.push(Piece::Shape(plg_shape(plg, "Status_SenterCircle", DISC, 1.0, 76.9, CHECKER)?));
    u.push(Piece::Shape(ring("dark_circle", DISC, 650.0, 811.0, FLOOR)));
    u.push(Piece::Shape(plg_shape(plg, "Status_STATUS", DISC, 1.0, -58.0, CHECKER)?));
    let floor = [[722.0, 748.0], [576.0, 920.0], [486.0, 1080.0], [-1078.0, 4000.0], [3600.0, 4000.0], [3600.0, 152.0]];
    u.push(Piece::Shape(mesh("far:floor", ears(&floor).iter().map(|t| &t[..]), FLOOR)));

    if l.chrome > 0.0 {
        u.push(Piece::Shape(sheet.lay(flat("far:shade", [-4000.0, -4000.0, 4000.0, -414.0], faded([5, 5, 55, 140], l.chrome)))));
    }
    u.push(Piece::Shape(sheet.lay(flat("far:card", [-4000.0, -408.0, 4000.0, 153.0], wet(WHITE)))));
    if l.chrome > 0.0 {
        for (x0, x1, c0, c1) in [(-4000.0, -1100.0, LINE_LEFT, LINE_LEFT), (-1100.0, 420.0, LINE_LEFT, LINE_RIGHT), (420.0, 4000.0, LINE_RIGHT, LINE_RIGHT)] {
            let mut line = flat("far:line", [x0, -414.0, x1, -408.0], WHITE);
            line.vertices = line.vertices.iter().zip([c0, c1, c1, c0]).map(|(v, c)| crate::root::SceneVertex { rgba: faded(c, l.chrome), ..*v }).collect::<Vec<_>>().into();
            u.push(Piece::Shape(sheet.lay(line)));
        }
    }
    let black = wet(BLACK);
    let aside = Sheet { by: [sheet.by[0] + l.number_x, sheet.by[1]] };
    for bar in [
        [[-4000.0, -371.0], [-845.0, -371.0], [-900.0, -200.0], [-4000.0, -200.0]],
        [[-4000.0, -48.0], [-947.0, -48.0], [-965.0, 8.0], [-4000.0, 8.0]],
        [[0.0, -48.0], [4000.0, -48.0], [4000.0, 8.0], [0.0, 8.0]],
        [[0.0, -371.0], [4000.0, -371.0], [4000.0, -200.0], [0.0, -200.0]],
    ] {
        u.push(Piece::Shape(aside.lay(poly("far:bar", &bar, black))));
    }
    u.push(Piece::Shape(aside.lay(plg_shape(plg, &format!("Status_{}", l.number + 1), [-1099.7, -369.5], 1.0, 0.0, black)?)));

    // The glass, the member behind it and the grey that runs over both.
    if l.cover > START || page.moved() != Move::Open {
        let shut = matches!(page.moved(), Move::Change(_));
        let foot = if shut { START + 2000.0 } else { l.cover };
        if page.moved() == Move::Close {
            // Here the grey takes the pane with it.
            u.push(Piece::Shape(on_glass("far:pane", l.clear, 4000.0, PANE)));
            if l.clear <= START {
                u.push(picture(PartyPicture::Shadow(now), l.cover, 4000.0));
                u.push(picture(PartyPicture::Portrait(now), l.cover, 4000.0));
            }
            if l.cover > l.clear {
                u.push(Piece::Shape(on_glass("far:wipe", if l.clear <= START { 0.0 } else { l.clear }, l.cover, WIPE)));
            }
        } else {
            u.push(Piece::Shape(on_glass("far:pane", 0.0, foot, PANE)));
            if let Some(who) = l.pane {
                u.push(picture(PartyPicture::Shadow(who), 0.0, 4000.0));
                u.push(picture(PartyPicture::Portrait(who), 0.0, 4000.0));
            }
            let from = if l.clear <= START { 0.0 } else { l.clear };
            if l.cover > l.clear {
                u.push(Piece::Shape(on_glass("far:wipe", from, l.cover, WIPE)));
            }
            if l.deep > l.clear {
                u.push(Piece::Shape(on_glass("far:wipe_deep", from, l.deep, WIPE_DEEP)));
            }
        }
    }
    if l.edges {
        for (pts, c) in GLASS_EDGES {
            a.shapes.push(mesh("far:edge", ears(pts).iter().map(|t| &t[..]), c));
        }
    }

    if l.text > 0.0 {
        words(a, &sheet, &vital(s, l.said), l.said, l.text, page);
    }
    if l.chrome > 0.0 {
        neighbours(a, &sheet, s, now, l.chrome);
    }
    if l.badge_alpha > 0.0 {
        badge(a, &vital(s, l.badge), l.badge_alpha, l.badge_turn);
    }
    if page.moved() == Move::Close {
        outline(a, page.age * 60.0);
    } else {
        a.guide("How is the machine doing?", &[("\u{2190} \u{2192}", "Turn over"), ("R", "Refresh"), ("Esc", "List")]);
    }
    Ok(())
}

/// A line of text on the sheet. Returns where it ends.
fn say(a: &mut Art, sheet: &Sheet, text: &str, [x, base]: [f32; 2], cap: f32, rgba: Rgba) -> f32 {
    let line = GuideLine { text, left: x, base, cap, upright: false };
    a.shapes.push(sheet.lay(line.plain(&format!("card:{text}"), rgba)));
    x + GuideLine::width(text, cap)
}

/// As [`say`], in the heavy capitals.
fn shout(a: &mut Art, sheet: &Sheet, text: &str, [x, base]: [f32; 2], cap: f32, rgba: Rgba) -> f32 {
    let w = Word::width(text) * cap;
    let word = Word { text, centre: [x + w / 2.0, base - cap / 2.0], cap: [cap; 2], angle: 0.0 };
    a.shapes.push(sheet.lay(word.shape(format!("card:{text}"), rgba)));
    x + w
}

/// Places keep clear of the glass: its left edge leans, so the lower a line, the sooner it ends.
fn words(a: &mut Art, sheet: &Sheet, v: &Vital, who: usize, alpha: f32, page: &StatsPage) {
    let c = |c: Rgba| faded(c, alpha);
    let (white, black, grey, ink) = (c(WHITE), c(BLACK), c(GREY), c(INK_GREY));
    let accent = if v.bad { ALARM } else { LOAD };

    // The black bar: name, value, two lines.
    const LEFT: f32 = -564.0;
    shout(a, sheet, v.name, [LEFT, -296.0], 32.0, white);
    let slash = (LEFT + Word::width(v.name) * 32.0 + 10.0).max(-380.0);
    a.sprites.push(sheet.sprite(sprite::TALL_SLASH, [slash, -354.0], Some([0.0, 0.0]), 1.0, c(THEME[who])));
    let mut x = slash + 62.0;
    match v.value {
        Some(n) => {
            x = say(a, sheet, &format!("{:.0}", n.round().max(0.0)), [x, -294.0], 52.0, if v.bad { c(ALARM) } else { white });
            x += 6.0;
            // The heavy letters have no degree sign.
            let unit = v.unit.trim_start_matches('\u{b0}');
            if unit != v.unit {
                a.shapes.push(sheet.lay(ring("degree", [x + 6.0, -312.0], 2.5, 5.0, white)));
                x += 12.0;
            }
            x = say(a, sheet, unit, [x, -294.0], 22.0, white);
        }
        None => x = say(a, sheet, "none", [x, -296.0], 30.0, grey),
    }
    x = (x + 34.0).max(-130.0);
    for (k, p) in v.pools.iter().enumerate() {
        let fill = if k == 0 && v.pools.len() > 1 && p.fill == v.fill { page.fill(who, p.fill) } else { p.fill };
        say(a, sheet, &p.value, [x, -322.0], 23.0, white);
        let w = 150.0;
        let bar = |n: &str, w: f32, rgba: Rgba| sheet.lay(slab(n, [x, -309.0, w, 10.0], -3.0, rgba));
        a.shapes.push(bar("pool_track", w, c([70, 74, 92, 255])));
        a.shapes.push(bar("pool_fill", w * fill.clamp(0.0, 1.0), c(if k == 0 { accent } else { SECOND })));
        say(a, sheet, p.label, [x, -279.0], 14.0, grey);
        x += w + 26.0;
    }
    if let Some((k, t)) = &v.line {
        let x = say(a, sheet, k, [LEFT, -226.0], 17.0, grey);
        say(a, sheet, t, [x + 16.0, -226.0], 21.0, white);
    }

    // The white band.
    if let Some((k, t, more)) = &v.head {
        for id in [sprite::TAROT, sprite::TAROT_SPARK] {
            a.sprites.push(sheet.sprite(id, [-597.5, -124.0], None, 0.75, white));
        }
        say(a, sheet, k, [-540.0, -152.0], 17.0, ink);
        let x = say(a, sheet, t, [-540.0, -96.0], 38.0, black);
        say(a, sheet, more, [x + 24.0, -96.0], 26.0, if v.bad && who < 2 { c(ALARM) } else { ink });
    }

    // The thin black bar with the mark of the member, and the last line.
    if let Some((k, t)) = &v.strip {
        let x = say(a, sheet, k, [-470.0, -12.0], 17.0, grey);
        say(a, sheet, t, [x + 16.0, -11.0], 23.0, white);
    }
    if let Some(mark) = MARKS[who] {
        a.sprites.push(sheet.sprite(mark, [-742.0, -84.0], Some([0.0, 0.0]), 0.72, white));
    }
    let mut x = -575.0;
    for (k, t) in &v.pairs {
        let at = say(a, sheet, k, [x, 92.0], 23.0, black);
        a.shapes.push(sheet.lay(slab("pair_dot", [at + 15.0, 76.0, 8.0, 8.0], -1.5, black)));
        x = say(a, sheet, t, [at + 36.0, 92.0], 27.0, black) + 36.0;
    }
}

/// The line over the card: who comes before and after, and where one is.
fn neighbours(a: &mut Art, sheet: &Sheet, s: &StatusSnapshot, now: usize, alpha: f32) {
    let c = |c: Rgba| faded(c, alpha);
    let arrow = |a: &mut Art, x: f32, turned: f32| {
        let dir = if turned > 0.0 { -1.0 } else { 1.0 };
        for (id, dx, tint) in [(sprite::PAGE_ARROW, 0.0, [255, 30, 55, 255]), (sprite::PAGE_ARROW_EDGE, 9.0 * dir, WHITE)] {
            let mut p = sheet.sprite(id, [x + dx, -455.0], None, 0.8, c(tint));
            p.angle += turned;
            a.sprites.push(p);
        }
    };
    let places = nav_places(s, now);
    arrow(a, places.left, 0.0);
    shout(a, sheet, places.before, [places.left + 38.0, -438.0], 34.0, c(WHITE));
    for i in 0..VITALS {
        let on = i == now;
        a.sprites.push(sheet.sprite(if on { sprite::PAGE_DOT } else { sprite::DOT }, [places.dots + 30.0 * i as f32, -455.0], None, if on { 0.9 } else { 0.75 }, c(WHITE)));
    }
    shout(a, sheet, places.after, [places.word, -438.0], 34.0, c(WHITE));
    arrow(a, places.right, 180.0);
}

struct Nav {
    before: &'static str,
    after: &'static str,
    left: f32,
    dots: f32,
    word: f32,
    right: f32,
}

fn nav_places(s: &StatusSnapshot, now: usize) -> Nav {
    let name = |i: usize| vital(s, i % VITALS).name;
    let (before, after) = (name(now + VITALS - 1), name(now + 1));
    let left = -779.0;
    // The dots stay where they are, whatever the names.
    let dots = left + 38.0 + Word::width("PROCESSOR") * 34.0 + 34.0;
    let word = dots + 30.0 * (VITALS - 1) as f32 + 34.0;
    Nav { before, after, left, dots, word, right: word + Word::width(after) * 34.0 + 38.0 }
}

/// Which of the two arrows of the card a point of the canvas is on, with the name beside it.
pub fn neighbour_at(s: &StatusSnapshot, now: usize, [px, py]: [f32; 2]) -> Option<bool> {
    let (sin, cos) = SHEET_ANGLE.to_radians().sin_cos();
    let (dx, dy) = (px - 960.0, py - 540.0);
    let (x, y) = (dx * cos + dy * sin, dy * cos - dx * sin);
    let n = nav_places(s, now);
    if !(-500.0..=-414.0).contains(&y) {
        return None;
    }
    if (n.left - 30.0..n.dots - 15.0).contains(&x) {
        Some(false)
    } else {
        (n.word - 15.0..n.right + 30.0).contains(&x).then_some(true)
    }
}

/// The plate LEADER and RESERVE stand on in the game, with a word about the machine.
fn badge(a: &mut Art, v: &Vital, alpha: f32, turn: f32) {
    const AT: [f32; 2] = [1630.0, 814.0];
    let (s, co) = (-5.26 + turn).to_radians().sin_cos();
    let lay = |mut i: SceneItem| {
        i.vertices = i.vertices.iter().map(|v| crate::root::SceneVertex { pos: [AT[0] + v.pos[0] * co - v.pos[1] * s, AT[1] + v.pos[0] * s + v.pos[1] * co], ..*v }).collect::<Vec<_>>().into();
        i
    };
    let ink = faded(if v.calm { BADGE_GREY } else { BADGE_RED }, alpha);
    a.shapes.push(lay(slab("badge", [-192.0, -66.0, 384.0, 132.0], 0.0, faded(BADGE, alpha))));
    for [x, y] in [[-118.0, -50.0], [-165.0, -3.0]] {
        a.shapes.push(lay(slab("badge_square", [x, y, 47.0, 47.0], 0.0, ink)));
    }
    let room = 232.0;
    let w = Word::width(v.word);
    let cap = (room / w).min(58.0);
    a.shapes.push(lay(Word { text: v.word, centre: [-60.0 + room / 2.0, 3.0], cap: [cap, 58.0f32.min(cap * 1.35)], angle: 0.0 }.shape("badge_word", ink)));
}

