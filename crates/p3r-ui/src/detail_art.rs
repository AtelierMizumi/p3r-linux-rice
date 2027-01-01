//! How the second layer of Persona and Social Link looks: the game's status page of a Persona, and its page of one link.
//! Places, colours and times are measured on the footage (`p3r-reload-menu/data/measurements/persona-layout.json` and
//! `sociallink-layout.json`); `f` is a time in its frames, 60 a second.
use crate::art::*;
use crate::camp::{CampScreenKind, CampSnapshot, CampState};
use crate::detail::{Detail, Move, ACTS, METERS};
use crate::links::Link;
use crate::root::{SceneError, SceneItem};
use crate::stats_art::{faded, ramp, up2, Sheet};
use p3r_actions::camp::PersonaSnapshot;
use p3r_data::Plg;

/// Where the letters of each name of an arcana end in its sprite of 350, measured in the texture (from the Fool on).
const NAME_ENDS: [f32; 22] = [183.0, 295.0, 324.0, 299.0, 297.0, 349.0, 272.0, 297.0, 299.0, 284.0, 298.0, 320.0, 294.0, 239.0, 337.0, 205.0, 265.0, 192.0, 231.0, 173.0, 348.0, 219.0];
const NAME_SCALE: f32 = 0.94;
const NAME_X: f32 = -500.0;

/// The name of the program stands where the game has the name of the Persona, or further on behind a long arcana.
fn program_x(arcana: Option<usize>) -> f32 {
    let end = arcana.and_then(|n| NAME_ENDS.get(n.checked_sub(1)?)).map_or(f32::MIN, |e| NAME_X + (e - 175.0) * NAME_SCALE);
    (end + 24.0).max(-441.0)
}

const NAVY: Rgba = [0, 0, 57, 255];
const BLUE: Rgba = [0, 18, 206, 255];
const STRIPE: Rgba = [43, 46, 99, 255];
const SHEET_CYAN: Rgba = [26, 212, 255, 255];
const WORD_GREY: Rgba = [200, 200, 200, 255];
const TRACK: Rgba = [27, 48, 66, 255];
const BAR_SHADOW: Rgba = [0, 0, 110, 255];
const RULE: Rgba = [214, 0, 36, 255];
const ARROW: Rgba = [237, 26, 41, 158];
const LINK_RED: Rgba = [244, 4, 12, 255];
const PANEL_SHADOW: Rgba = [16, 58, 166, 230];
const LINK_BLUE: Rgba = [2, 2, 248, 255];
const CORNER: Rgba = [0, 5, 138, 255];
const NAME_CYAN: Rgba = [24, 226, 255, 255];
const PROFILE: Rgba = [0, 0, 70, 247];
const FALLING: Rgba = [0, 0, 205, 255];

/// How much of the list and of the second layer is seen.
pub(crate) struct Layers {
    /// 0 to 1, for the whole list.
    pub list: f32,
    pub detail: bool,
}

pub(crate) fn layers(kind: CampScreenKind, d: &Detail) -> Layers {
    let f = d.frame();
    match (d.moved(), kind) {
        (Move::Enter, _) => Layers { list: 1.0, detail: false },
        // The list of Persona fades, that of Social Link is gone in one frame.
        (Move::Open, CampScreenKind::Persona) => Layers { list: 1.0 - ramp(f, 0.0, 4.0), detail: true },
        (Move::Open, CampScreenKind::Quest) => Layers { list: 1.0 - ramp(f, 0.0, 4.0), detail: true },
        (Move::Close, CampScreenKind::Quest) => Layers { list: ramp(f, 5.0, 6.0), detail: f < 9.0 },
        (Move::Open | Move::Turn { .. }, _) => Layers { list: 0.0, detail: true },
        (Move::Close, CampScreenKind::Persona) => Layers { list: ramp(f, 12.0, 8.0), detail: f < 16.0 },
        (Move::Close, _) => Layers { list: 1.0, detail: false },
    }
}

// ---- Persona ----

/// What a window is called: its program without the address in front.
fn program(app_id: &str) -> String {
    let name = app_id.rsplit('.').find(|p| !p.trim().is_empty()).unwrap_or("window").trim();
    let mut c = name.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// Where the arrows of the sheet are, on it.
const ARROWS: [[f32; 2]; 2] = [[-864.0, -435.0], [184.0, -445.0]];
const BOX: [f32; 4] = [39.0, 622.0, 985.0, 977.0];

/// The place of one of the things to do in the box.
pub fn act_rect(i: usize) -> [f32; 4] {
    [51.0 + 457.0 * (i / 4) as f32, 638.0 + 49.2 * (i % 4) as f32, 457.0, 47.0]
}

pub(crate) fn window(state: &CampState, s: &PersonaSnapshot, a: &mut Art) {
    let Some(w) = state.chosen_window() else { return };
    let d = state.detail();
    let f = d.frame();
    let (mut banner, mut low, mut hole, mut kick) = (0.0, 0.0, 1.0, 0.0);
    match d.moved() {
        Move::Open => (banner, low, hole) = (1.0 - up2(ramp(f, 8.0, 10.0)), 1.0 - up2(ramp(f, 20.0, 10.0)), up2(ramp(f, 20.0, 12.0))),
        Move::Turn { .. } if f < 8.0 => kick = -19.5,
        Move::Close => (banner, low, hole) = (up2(ramp(f, 4.0, 10.0)), up2(ramp(f, 0.0, 8.0)), 1.0 - ramp(f, 0.0, 6.0)),
        _ => {}
    }
    let panel = match d.moved() {
        Move::Open => 1.0 - up2(ramp(f, 14.0, 8.0)),
        Move::Close => up2(ramp(f, 2.0, 9.0)),
        _ => 0.0,
    };

    // Blue over the lower half, with a square window that opens from its middle.
    let down = 620.0 * panel;
    let sheet: Vec<[f32; 2]> = [[-20.0, 717.0], [1940.0, 313.0], [1940.0, 1100.0], [-20.0, 1100.0]].map(|[x, y]| [x, y + down]).to_vec();
    let (cx, cy, r) = (1452.0, 727.0 + down, 606.0 * hole);
    let corners = [[cx, cy - r], [cx + r, cy], [cx, cy + r], [cx - r, cy]];
    // Four pieces, each beyond one side of the window.
    let mut rest = sheet;
    for i in 0..4 {
        let (p, q) = (corners[i], corners[(i + 1) % 4]);
        let half = |out: bool| {
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let (nx, ny) = if out { (dy, -dx) } else { (-dy, dx) };
            let far = 9000.0 / dx.hypot(dy).max(1e-3);
            [[p[0] - dx * far, p[1] - dy * far], [q[0] + dx * far, q[1] + dy * far], [q[0] + dx * far + nx * far, q[1] + dy * far + ny * far], [p[0] - dx * far + nx * far, p[1] - dy * far + ny * far]]
        };
        if r < 1.0 {
            break;
        }
        let piece = clip(&rest, &half(true));
        if piece.len() > 2 {
            a.under.push(Piece::Shape(poly("blue_sheet", &piece, BLUE)));
        }
        rest = clip(&rest, &half(false));
    }
    if r < 1.0 {
        a.under.push(Piece::Shape(poly("blue_sheet", &rest, BLUE)));
    } else if r > 30.0 {
        let at = |r: f32| [[cx, cy - r], [cx + r, cy], [cx, cy + r], [cx - r, cy]];
        let (o, i) = (at(r - 14.0), at(r - 19.0));
        let sides: Vec<[[f32; 2]; 4]> = (0..4).map(|k| [o[k], o[(k + 1) % 4], i[(k + 1) % 4], i[k]]).collect();
        a.under.push(Piece::Shape(mesh("far:window_line", sides.iter().map(|s| &s[..]), BLUE)));
    }

    // The sheet of the names: navy corner, red rule, white, blue.
    let sheet = Sheet { by: [0.0, 0.0] };
    let (bx, by) = (-620.0 * banner, -860.0 * banner);
    let mark = a.mark();
    for (top, foot, c) in [(-4000.0, -567.0, NAVY), (-567.0, -560.0, RULE), (-560.0, -337.0, WHITE), (-337.0, -252.5, BLUE)] {
        a.under.push(Piece::Shape(sheet.lay(poly("far:banner", &[[-4000.0, top], [4000.0, top], [4000.0, foot], [-4000.0, foot]], c))));
    }
    let under = |a: &mut Art, id: usize, at: [f32; 2], pivot: Option<[f32; 2]>, scale: f32, c: Rgba| a.under.push(Piece::Sprite(sheet.sprite(id, at, pivot, scale, c)));
    under(a, sprite::ARCANA, [-635.0 + kick, -540.0], Some([0.0, 0.0]), 1.0, WORD_GREY);
    if let Some(n) = d.arcana {
        under(a, sprite::ARCANA_NAME0 + n - 1, [NAME_X + kick, -478.0], None, NAME_SCALE, WORD_GREY);
    }
    let say = |a: &mut Art, role: &'static str, text: String, [x, y]: [f32; 2], w: f32, px: f32, c: Rgba| {
        let [x, y] = sheet.at([x, y]);
        a.text(role, text, [x, y, w, px * 1.25], px, c);
    };
    let floor = s.workspaces.iter().find(|f| Some(f.id) == w.workspace_id);
    let place = floor.map_or("On no workspace".into(), |f| f.name.clone().unwrap_or_else(|| format!("Workspace {}", f.idx)));
    say(a, "tilt_floor_centre", place, [-800.0 + kick, -618.0], 400.0, 37.0, SHEET_CYAN);
    say(a, "tilt_program", program(&w.app_id), [program_x(d.arcana) + kick, -486.0], 400.0, 42.0, BLACK);
    say(a, "tilt_title", w.title.clone(), [-626.0 + kick, -412.0], 760.0, 40.0, BLACK);
    for (k, at) in ARROWS.iter().enumerate() {
        let turn = if k == 0 { 1.0 } else { -1.0 };
        for (id, dx, dy, c) in [(sprite::SHEET_ARROW, 0.0, 0.0, ARROW), (sprite::SHEET_ARROW_EDGE, -7.0, -3.0, WHITE)] {
            let mut p = sheet.sprite(id, [at[0] + dx * turn, at[1] + dy * turn], None, 1.0, c);
            p.angle += if k == 0 { 0.0 } else { 180.0 };
            a.under.push(Piece::Sprite(p));
        }
    }
    // Where the game shows what a Persona stands up to: the windows it shares its workspace with.
    let mut here: Vec<_> = s.windows.iter().filter(|o| o.workspace_id == w.workspace_id).collect();
    here.sort_by_key(|o| (o.place.is_none(), o.place, o.id));
    let first = here.iter().position(|o| o.id == w.id).unwrap_or(0).saturating_sub(7).min(here.len().saturating_sub(8));
    for (i, o) in here.iter().skip(first).take(8).enumerate() {
        let c = [207.0 + 92.0 * i as f32 + kick, 388.0 - 18.5 * i as f32 - kick * 0.2];
        let this = o.id == w.id;
        if this {
            for (grow, c2) in [(12.0, WHITE), (9.0, NAVY), (6.5, WHITE)] {
                a.shapes.push(oval("orb_ring", c, [44.0 + grow, 31.0 + grow], c2));
            }
        }
        a.shapes.push(oval("orb", c, [44.0, 31.0], BLACK));
        a.app_icon(&o.app_id, &program(&o.app_id), c, CARD_CYAN);
        a.sprite(sprite::DOT, [c[0] - 6.0, c[1] + 54.0], if this { 0.75 } else { 0.5 }, WHITE);
    }
    a.carry(mark, [bx, by], 1.0);

    // What can be done with it.
    let mark = a.mark();
    let [l, t, r, b] = BOX;
    a.shapes.push(pill("act_box", [l, t, r - l, b - t], 6.0, NAVY));
    for (i, (name, _)) in ACTS.iter().enumerate() {
        let [x, y, w, h] = act_rect(i);
        let on = i == d.act();
        if on {
            a.shapes.push(pill("focus_edge", [x + 4.0, y - 4.0, w, h], 5.0, EDGE_RED));
            a.shapes.push(pill("focus", [x, y, w, h], 5.0, WHITE));
        } else if (i / 4 + i % 4) % 2 == 0 {
            a.shapes.push(pill("act_stripe", [x, y, w, h], 5.0, STRIPE));
        }
        a.text("act", if on && d.asks() { "Enter again closes it" } else { *name }, [x + 46.0, y, w - 60.0, h], 33.0, if on { BLACK } else { WHITE });
    }
    // Where the game tells of the skill that comes next.
    a.shapes.push(Word { text: "ENTER", centre: [l + 105.0, 906.0], cap: [46.0, 46.0], angle: -13.0 }.shape("act_enter", BLUE));
    a.shapes.push(slab("act_hint", [l + 196.0, 877.0, 740.0, 56.0], -12.0, BLUE));
    a.text("act_hint", ACTS[d.act()].1, [l + 222.0, 877.0, 700.0, 56.0], 29.0, SHEET_CYAN);

    // What its program uses, each line with a real end.
    let meters = d.meters();
    let names: [&str; METERS] = ["Memory", "Processor", "Swap", "Files", "Age"];
    const LEFT: f32 = 150.0;
    for (k, x0, x1, a0, a1) in [(0, 60.0, 290.0, 0.0, 1.0), (1, 290.0, 630.0, 1.0, 1.0), (2, 630.0, 900.0, 1.0, 0.0)] {
        let mut p = poly("stat_panel", &[[x0, 196.0], [x1, 196.0], [x1, 484.0], [x0, 484.0]], [0, 6, 190, 255]);
        p.vertices = p.vertices.iter().zip([a0, a1, a1, a0]).map(|(v, t)| crate::root::SceneVertex { rgba: faded(v.rgba, t), ..*v }).collect::<Vec<_>>().into();
        p.name = format!("stat_panel_{k}");
        a.shapes.push(sheet.lay(p));
    }
    for (i, m) in meters.iter().enumerate() {
        let (x, y) = (-18.4 * i as f32, 50.4 * i as f32);
        let base = 253.0 + y;
        for (dx, dy) in [(-3.0, 0.0), (3.0, 0.0), (0.0, -3.0), (0.0, 3.0), (-2.0, 2.0), (2.0, -2.0)] {
            a.shapes.push(sheet.lay(GuideLine { text: names[i], left: LEFT + x + dx, base: base + dy, cap: 25.0, upright: false }.plain("meter_edge", NAVY)));
        }
        a.shapes.push(sheet.lay(GuideLine { text: names[i], left: LEFT + x, base, cap: 25.0, upright: false }.plain("meter_name", SHEET_CYAN)));
        let value = if d.unknown { "n/a" } else if d.waits() { "..." } else { m.value.as_str() };
        let left = 430.0 + x - GuideLine::width(value, 29.0);
        a.shapes.push(sheet.lay(GuideLine { text: value, left, base: base + 1.0, cap: 29.0, upright: false }.plain("meter_value", WHITE)));
        let bar = |n: &str, [dx, dy]: [f32; 2], w: f32, c: Rgba| sheet.lay(slab(n, [452.0 + x + dx, 236.0 + y + dy, w, 17.5], -4.5, c));
        a.shapes.push(bar("meter_shadow", [13.0, 9.0], 406.0, BAR_SHADOW));
        a.shapes.push(bar("meter_track", [0.0, 0.0], 406.0, TRACK));
        a.shapes.push(bar("meter_fill", [0.0, 0.0], 406.0 * m.fill.clamp(0.0, 1.0), SHEET_CYAN));
    }
    let note = match d.program() {
        _ if d.unknown => "An X11 window does not say which program it belongs to.".to_string(),
        Some(p) if p.processes > 1 => format!("Includes {} child process{}", p.processes - 1, if p.processes == 2 { "" } else { "es" }),
        _ => String::new(),
    };
    if !note.is_empty() {
        a.shapes.push(sheet.lay(GuideLine { text: &note, left: 62.0, base: 498.0, cap: 17.0, upright: false }.plain("meter_note", [170, 200, 255, 255])));
    }
    a.carry(mark, [kick, 470.0 * low], 1.0);
    // The keys of the list have their place until it is half gone.
    if d.is_open() && layers(CampScreenKind::Persona, d).list < 0.5 {
        a.keys(&[("\u{2190} \u{2192}", "Turn over"), ("Enter", if d.asks() { "Close it" } else { "Do it" }), ("Esc", "List")]);
    }
}

fn oval(name: &str, [x, y]: [f32; 2], [rx, ry]: [f32; 2], c: Rgba) -> SceneItem {
    let (s, co) = (-43f32).to_radians().sin_cos();
    let pts: Vec<[f32; 2]> = (0..48)
        .map(|i| {
            let (v, u) = (i as f32 / 48.0 * std::f32::consts::TAU).sin_cos();
            let (u, v) = (u * rx, v * ry);
            [x + u * co - v * s, y + u * s + v * co]
        })
        .collect();
    poly(name, &pts, c)
}

// ---- Social Link ----

/// Where the whole picture of 2048 pixels lies.
const BUST: [f32; 2] = [16.0, -967.0];
const LINK_ARROWS: [[f32; 2]; 2] = [[61.0, 128.0], [857.0, 128.0]];

fn bust(which: PartyPicture, [dx, dy]: [f32; 2], alpha: f32) -> Piece {
    const SIDE: f32 = 2048.0;
    let (x, y) = (BUST[0] + dx, BUST[1] + dy);
    let c = match which {
        PartyPicture::BustShadow(_) => [56, 86, 138, 133],
        _ => WHITE,
    };
    let mut m = poly("far:bust", &[[x, y], [x + SIDE, y], [x + SIDE, y + SIDE], [x, y + SIDE]], faded(c, alpha));
    m.vertices = m.vertices.iter().map(|v| crate::root::SceneVertex { uv: [v.pos[0] - x, v.pos[1] - y], ..*v }).collect::<Vec<_>>().into();
    Piece::Picture(which, m)
}

/// Blue cards tumble down behind him, as when a link is opened in the game.
fn falling(a: &mut Art, t: f32) {
    let random = |i: usize, lap: f32, k: usize| {
        let v = ((i * 31 + k * 7) as f32 * 12.9898 + lap * 78.233).sin() * 43758.547;
        v - v.floor()
    };
    for i in 0..8 {
        let age = t * 60.0 - 140.0 * random(i, 0.0, 0);
        if age < 0.0 {
            continue;
        }
        const LAP: f32 = 260.0;
        let lap = (age / LAP).floor();
        let pick = |k: usize, a: f32, b: f32| a + (b - a) * random(i, lap, k);
        let (life, t) = (pick(1, 150.0, 200.0), age - lap * LAP);
        if t > life {
            continue;
        }
        let scale = pick(2, 0.6, 1.0) / 2.0;
        let drift = pick(3, 0.01, 0.05) * if i % 2 == 0 { 0.5 } else { -0.5 };
        let (x, y) = (pick(4, 100.0, 1750.0) + drift * t * t, -140.0 + 1360.0 * t / life);
        let (w, h) = (165.0 * scale, 215.0 * scale * (pick(5, 3.0, 4.0) * t).to_radians().cos());
        let (s, c) = (pick(6, 3.0, 4.0) * t).to_radians().sin_cos();
        let at = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|[u, v]: [f32; 2]| [x + u * w * c - v * h * s, y + u * w * s + v * h * c]);
        a.under.push(Piece::Shape(poly("far:falling_card", &at, FALLING)));
    }
}

pub(crate) fn link(state: &CampState, a: &mut Art, plg: &Plg) -> Result<(), SceneError> {
    let Some(l) = state.link(state.selected()) else { return Ok(()) };
    let d = state.detail();
    let f = d.frame();
    let (mut slid, mut shown, mut before) = (1.0, 1.0, None);
    match d.moved() {
        Move::Open => (slid, shown) = (up2(ramp(f, 0.0, 6.0)), ramp(f, 0.0, 7.0)),
        Move::Turn { from, .. } if f < 5.0 => (shown, before) = (ramp(f, 0.0, 5.0), state.link(from).map(|l| l.arcana)),
        _ => {}
    }
    if let Some(t) = d.open_for {
        falling(a, t);
    }
    a.under.push(Piece::Plate(poly("wedge", &[[1756.0, 0.0], [1920.0, 0.0], [1920.0, 1080.0], [215.0, 1080.0]], WHITE)));
    let who = l.arcana;
    if let Some(old) = before.filter(|b| *b != who) {
        a.under.push(bust(PartyPicture::BustShadow(old), [-26.0, 16.0], 1.0 - shown));
        a.under.push(bust(PartyPicture::Bust(old), [0.0, 0.0], 1.0 - shown));
    } else if before.is_some() {
        shown = 1.0;
    }
    a.under.push(bust(PartyPicture::BustShadow(who), [-26.0, 16.0], shown));
    a.under.push(bust(PartyPicture::Bust(who), [0.0, 0.0], shown));
    // The pictures end with the screen of the game; a taller one goes on in the blue of the corner.
    a.under.push(Piece::Shape(poly("far:foot", &[[-3000.0, 1080.0], [5000.0, 1080.0], [5000.0, 5000.0], [-3000.0, 5000.0]], CORNER)));
    a.under.push(Piece::Shape(poly("corner", &[[1920.0, 912.0], [1920.0, 1080.0], [1676.0, 1080.0]], CORNER)));

    let mark = a.mark();
    a.shapes.push(plg_shape(plg, "COMMU", [365.0, 97.0], 0.73, 0.0, WHITE)?);
    a.shapes.push(poly("panel_shadow", &[[0.0, 153.0], [863.0, 153.0], [805.0, 420.0], [0.0, 420.0]], PANEL_SHADOW));
    a.shapes.push(poly("panel", &[[0.0, 125.0], [852.0, 125.0], [797.0, 397.0], [0.0, 397.0]], WHITE));
    a.shapes.push(poly("panel_black", &[[0.0, 144.0], [841.0, 144.0], [819.0, 250.0], [0.0, 250.0]], BLACK));
    a.shapes.push(poly("arcana_flag", &[[59.0, 249.0], [248.0, 249.0], [79.0, 293.0]], BLACK));
    // They sway in the time the game gives them.
    let sway = 4.0 + 4.0 * (d.open_for.unwrap_or(0.0) * 60.0 / 44.0 * std::f32::consts::TAU).sin();
    for (k, at) in LINK_ARROWS.iter().enumerate() {
        let side = if k == 0 { -1.0 } else { 1.0 };
        for (id, dx, scale, c) in [(sprite::LINK_ARROW, 0.0, 0.78, LINK_RED), (sprite::LINK_ARROW_EDGE, 5.0, 0.63, WHITE)] {
            let angle = if k == 0 { 0.0 } else { 180.0 };
            a.sprites.push(SpriteAt { id, pos: [at[0] + side * (sway - dx), at[1]], pivot: None, scale: [scale; 2], angle, tint: c });
        }
    }
    a.text("link_kind_centre", l.kind.clone(), [110.0, 172.0, 562.0, 50.0], 36.0, WHITE);
    a.sprites.push(SpriteAt { id: sprite::LINK_ARCANA, pos: [138.0, 263.0], pivot: None, scale: [1.0; 2], angle: -13.0, tint: WHITE });
    a.sprite_at(sprite::ARCANA_NAME0 + who, [189.0, 256.0], 0.84, BLACK);
    match l.rank {
        Some((n, what)) => {
            a.shapes.push(Word { text: what, centre: [545.0, 302.0], cap: [25.0, 25.0], angle: 0.0 }.shape("rank_label", BLACK));
            for (id, c) in [(sprite::RANK_EDGE1, WHITE), (sprite::RANK1, BLACK)] {
                a.sprite_at(id + n - 1, [589.0, 202.0], 1.0, c);
            }
            for i in 0..10 {
                a.sprite_at(sprite::STAR, [254.0 + 34.0 * i as f32, 349.0], 1.0, if i < n { BLACK } else { [202, 202, 202, 255] });
            }
        }
        None => {
            let w = Word::width(l.word);
            let cap = (300.0 / w).min(104.0);
            a.shapes.push(Word { text: l.word, centre: [640.0, 324.0], cap: [cap, cap], angle: 0.0 }.shape("link_word", if l.on { BLACK } else { [150, 150, 150, 255] }));
        }
    }
    // What is going on with it, or else what can be done.
    let (now, failed) = state.card_line(state.selected()).unwrap_or_else(|| (l.does.clone(), false));
    let asks = state.typing().then(|| "Its password, at least 8 characters:".to_string());
    for (i, line) in asks.into_iter().chain(wrap(&now, 31.0, 600.0, 4)).enumerate() {
        a.text("link_story", line, [87.0, 441.0 + 43.0 * i as f32, 640.0, 43.0], 31.0, if failed { [255, 190, 196, 255] } else { WHITE });
    }
    if !l.facts.is_empty() {
        a.sprite_at(sprite::LINK_LIST, [84.0, 665.0], 1.0, WHITE);
    }
    for (i, (k, v)) in l.facts.iter().take(5).enumerate() {
        let y = 699.0 + 54.0 * i as f32;
        a.shapes.push(pill("fact", [85.0, y, 430.0, 50.0], 4.0, CARD_NAVY));
        a.text("fact_name", *k, [103.0, y, 150.0, 50.0], 28.0, [150, 190, 255, 255]);
        a.text("fact_right", v.clone(), [236.0, y, 262.0, 50.0], 29.0, [48, 218, 255, 255]);
    }
    a.carry(mark, [-900.0 * (1.0 - slid), 0.0], 1.0);

    profile(a, &l, shown.max(if before.is_some() { 1.0 } else { 0.0 }));
    // No question here: as in the game, the box of the one shown has its place.
    // White clothes and the edge of the box lie under the keys.
    a.shapes.push(poly("keys_back", &[[1228.0, 1002.0], [1920.0, 1002.0], [1920.0, 1080.0], [1211.0, 1080.0]], NAVY));
    a.keys(&state.link_keys());
    Ok(())
}

fn profile(a: &mut Art, l: &Link, alpha: f32) {
    let mark = a.mark();
    a.shapes.push(poly("profile", &[[1030.0, 787.0], [1758.0, 787.0], [1705.0, 1031.0], [981.0, 1031.0]], PROFILE));
    a.shapes.push(poly("profile_accent", &[[993.0, 790.0], [1350.0, 743.0], [1267.0, 863.0]], LINK_BLUE));
    a.text("profile_name", l.name.clone(), [1046.0, 752.0, 660.0, 80.0], 56.0, NAME_CYAN);
    for (i, line) in wrap(&l.about, 31.0, 600.0, 4).into_iter().enumerate() {
        a.text("profile_line", line, [1081.0, 846.0 + 43.0 * i as f32, 620.0, 43.0], 31.0, WHITE);
    }
    a.carry(mark, [0.0, 0.0], alpha);
}

/// Which way the arrow under a point of the canvas turns the page.
pub fn turn_at(state: &CampState, [x, y]: [f32; 2]) -> Option<bool> {
    let persona = matches!(state.snapshot(), CampSnapshot::Persona(_));
    let places = if persona { ARROWS.map(|p| Sheet { by: [0.0; 2] }.at(p)) } else { LINK_ARROWS };
    places.iter().position(|p| (p[0] - x).abs() < 60.0 && (p[1] - y).abs() < 52.0).map(|k| k == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_never_stands_on_the_name_of_the_arcana() {
        assert_eq!((program_x(None), program_x(Some(1)), program_x(Some(0))), (-441.0, -441.0, -441.0));
        for n in 1..=22 {
            let end = NAME_X + (NAME_ENDS[n - 1] - 175.0) * NAME_SCALE;
            let x = program_x(Some(n));
            assert!(x >= end + 24.0 && x < -300.0, "arcana {n}: {x}");
        }
    }
}
