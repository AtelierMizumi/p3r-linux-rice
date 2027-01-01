//! How the second layer of Equip and Item looks: the game's white page of who wears what, and what it shows while an item is
//! being given to somebody. Places and colours are from `p3r-reload-menu/data/measurements/equip-layout.json` and
//! `item-layout.json`, times from the footage; `f` counts its frames, 60 a second.
use crate::art::*;
use crate::camp::{CampSnapshot, CampState};
use crate::detail::{Detail, Move};
use crate::item_icon::{self, of_bluetooth, of_clip, of_file, of_sound};
use crate::stats_art::{faded, ramp, up2};
use crate::thing::Thing;
use p3r_actions::camp::AudioSink;
use p3r_actions::peek::size_words;

const PILL_NAVY: Rgba = [10, 29, 93, 255];
const PILL_WORD: Rgba = [122, 196, 255, 255];
const PAPER_WORD: Rgba = [179, 179, 179, 255];
const INK: Rgba = [4, 10, 40, 255];

fn up3(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

// ---- Equip ----

/// How far the white page has gone over the navy one, and how much is seen of the list and of the page.
pub(crate) fn sweep(d: &Detail) -> [f32; 3] {
    let f = d.frame();
    match d.moved() {
        Move::Enter => [0.0, 1.0, 0.0],
        Move::Open => [up2(ramp(f, 1.0, 14.0)), 1.0 - ramp(f, 0.0, 5.0), 1.0],
        Move::Turn { .. } => [1.0, 0.0, 1.0],
        Move::Close => [1.0 - up2(ramp(f, 0.0, 14.0)), ramp(f, 5.0, 6.0), 1.0 - ramp(f, 0.0, 5.0)],
    }
}

/// The white page: its slanted edge runs over the navy one to the lower left, as on the way from a person to their things.
pub(crate) fn paper(t: f32, a: &mut Art) {
    if t <= 0.0 {
        return;
    }
    let all = [[450.0, 0.0], [1185.0, 0.0], [1890.0, 705.0], [1890.0, 1080.0], [0.0, 1080.0], [0.0, 450.0]];
    let edge = 1185.0 - 2265.0 * t;
    // Everything right of the line on which x - y is `edge`.
    let side = [[edge - 4000.0, -4000.0], [edge + 9000.0, -4000.0], [edge + 9000.0, 4000.0], [edge + 4000.0, 4000.0]];
    let part = clip(&all, &side);
    if part.len() > 2 {
        a.under.push(Piece::Plate(poly("paper", &part, WHITE)));
    }
    a.under.push(Piece::Plg { name: "Equip", pos: [691.0, 937.0], scale: 1.0, angle: 0.0, tint: faded(PAPER_WORD, ramp(t, 0.72, 0.28)) });
}

const SHOWN: usize = 10;

/// The place of one of the names on the left, counted from the first that is shown.
pub fn beside_rect(slot: usize) -> [f32; 4] {
    [0.0, 84.0 + 90.0 * slot as f32, 628.0, 82.0]
}

/// Which of the devices is under `p` on the open page.
pub fn beside_at(state: &CampState, [x, y]: [f32; 2]) -> Option<usize> {
    let (all, at) = state.beside();
    let first = first_shown(at, all.len());
    (0..all.len().min(SHOWN)).find(|i| { let r = beside_rect(*i); x < r[2] && y >= r[1] && y < r[1] + r[3] }).map(|i| first + i)
}

fn first_shown(at: usize, n: usize) -> usize {
    at.saturating_sub(SHOWN - 2).min(n.saturating_sub(SHOWN))
}

struct Fact {
    label: &'static str,
    icon: usize,
    value: String,
    /// In percent, where it has a line.
    level: Option<u8>,
}

fn fact(label: &'static str, icon: usize, value: impl Into<String>) -> Fact {
    Fact { label, icon, value: value.into(), level: None }
}

/// The name, the picture and the mark of one that is in use.
fn face(state: &CampState, t: &Thing) -> Option<(String, usize, bool)> {
    let CampSnapshot::Equip(s) = state.snapshot() else { return None };
    match t {
        Thing::Sound(id) => {
            let (k, mic) = sound(state, *id)?;
            Some((k.name.clone(), of_sound(k, mic).icon, k.is_default))
        }
        Thing::Screen(name) => state.display()?.screens.iter().find(|s| s.name == *name).map(|s| (s.label.clone(), item_icon::SCREEN, false)),
        Thing::Device(mac) => s.bluetooth.iter().find(|d| d.mac == *mac).map(|d| (d.name.clone(), of_bluetooth(d).icon, d.connected)),
        _ => None,
    }
}

fn sound(state: &CampState, id: u32) -> Option<(&AudioSink, bool)> {
    let CampSnapshot::Equip(s) = state.snapshot() else { return None };
    s.sinks.iter().map(|k| (k, false)).chain(s.mics.iter().map(|k| (k, true))).find(|(k, _)| k.id == id)
}

fn facts(state: &CampState, t: &Thing) -> (Vec<Fact>, String) {
    let said = |s: String| if s.is_empty() { "Not told".to_string() } else { s };
    let CampSnapshot::Equip(s) = state.snapshot() else { return Default::default() };
    match t {
        Thing::Sound(id) => {
            let Some((k, mic)) = sound(state, *id) else { return Default::default() };
            let kind = of_sound(k, mic);
            let format = [k.more.channel_words(), k.more.rate_words()].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(", ");
            let level = k.volume_pct.map_or("Not told".into(), |p| if k.muted { format!("Muted, {p}%") } else { format!("{p}%") });
            let note = match (mic, k.is_default) {
                (false, true) => "Sound comes out here now.",
                (false, false) => "Enter sends the sound here.",
                (true, true) => "Programs hear you through this one.",
                (true, false) => "Enter makes this the microphone. A muted one stays muted.",
            };
            let v = vec![
                fact("Kind", kind.icon, kind.word),
                fact("Connection", item_icon::LINKED, said(k.more.via.into())),
                Fact { level: k.volume_pct.filter(|_| !k.muted), ..fact("Volume", item_icon::SOUND, level) },
                fact("Format", item_icon::SIZE, said(format)),
                fact("State", item_icon::RATE, said(k.more.state.into())),
            ];
            (v, note.into())
        }
        Thing::Screen(name) => {
            let Some(c) = state.display().and_then(|d| d.screens.iter().find(|s| s.name == *name)) else { return Default::default() };
            let night = s.display.as_ref().is_ok_and(|d| d.night.on);
            let v = vec![
                fact("Resolution", item_icon::SIZE, c.mode.map_or("Not told".into(), |m| format!("{} x {}", m.width, m.height))),
                fact("Refresh rate", item_icon::RATE, c.mode.map_or("Not told".into(), |m| m.rate_label())),
                fact("Scaling", item_icon::SCALE, format!("{}x", c.scale as f32 / 100.0)),
                Fact { level: c.percent(), ..fact("Brightness", item_icon::LIGHT, c.percent().map_or("Fixed".into(), |p| format!("{p}%"))) },
                fact("Night light", item_icon::MOON, if night { "On" } else { "Off" }),
            ];
            let note = if c.percent().is_some() { "Left and Right dim this screen alone." } else { "It takes no brightness commands." };
            (v, format!("On {}. {note}", c.name))
        }
        Thing::Device(mac) => {
            let Some(d) = s.bluetooth.iter().find(|d| d.mac == *mac) else { return Default::default() };
            let doing = state.busy().is_some();
            let kind = of_bluetooth(d);
            let v = vec![
                fact("Kind", kind.icon, kind.word),
                fact("Connection", item_icon::LINKED, if d.connected { "Connected" } else { "Not connected" }),
                Fact { level: d.battery, ..fact("Battery", item_icon::POWER, d.battery.map_or("Not told".into(), |p| format!("{p}%"))) },
                fact("Yours", item_icon::OURS, if d.paired { "Paired" } else { "New" }),
            ];
            let note = match (d.connected, d.paired) {
                _ if doing => "Working on it. You can go on using the menu.",
                (true, _) => "Enter disconnects it.",
                (_, true) => "Enter connects it; it must be on and near.",
                _ => "Enter pairs and connects it.",
            };
            (v, note.into())
        }
        _ => Default::default(),
    }
}

pub(crate) fn worn_page(state: &CampState, a: &mut Art) {
    let (all, at) = state.beside();
    let Some(now) = all.get(at) else { return };
    let d = state.detail();
    let (f, opening) = (d.frame(), d.moved() == Move::Open);
    let first = first_shown(at, all.len());
    for (slot, t) in all.iter().enumerate().skip(first).take(SHOWN).map(|(i, t)| (i - first, t)) {
        let Some((name, icon, used)) = face(state, t) else { continue };
        let [_, y, w, h] = beside_rect(slot);
        // The rows fall in from above, the first one ahead.
        let y = if opening { y - (y + 110.0) * (1.0 - up3(ramp(f, 1.0 + slot as f32, 11.0))) } else { y };
        let sel = first + slot == at;
        if sel {
            // The red edge is the last thing to come.
            let red = if opening { ramp(f, 42.0, 4.0) } else { 1.0 };
            a.shapes.push(poly("focus_edge", &[[213.0, y - 4.0], [w + 7.0, y - 4.0], [w - 10.0, y + h], [w - 30.0, y + h], [w - 20.0, y + 3.0], [213.0, y + 3.0]], faded(EDGE_RED, red)));
        }
        a.shapes.push(poly(if sel { "focus" } else { "beside" }, &[[0.0, y], [w, y], [w - 17.0, y + h], [0.0, y + h]], if sel { WHITE } else { BLACK }));
        let wedge = WEDGES[(first + slot) % WEDGES.len()];
        a.shapes.push(poly("beside_wedge", &[[168.0, y], [214.0, y], [330.0, y + h], [136.0, y + h]], if sel { faded(wedge, 0.55) } else { wedge }));
        a.item_icon(icon, [104.0, y + h / 2.0], 1.05);
        if used {
            a.sprite(sprite::WORN, [104.0, y + h / 2.0], 1.05, WHITE);
        }
        a.text("beside_centre", name, [240.0, y, 356.0, h], 31.0, if sel { BLACK } else { WHITE });
        a.texts.last_mut().expect("just added").selected = sel;
    }
    if all.len() > SHOWN {
        a.scrollbar([648.0, 180.0, 12.0, 700.0], 0.0, first, SHOWN, all.len());
    }
    a.sprite(sprite::CROSSHAIR, [675.0, 112.0], 0.85, faded(BLACK, if opening { ramp(f, 14.0, 4.0) } else { 1.0 }));

    let (facts, note) = facts(state, now);
    // The five places come in one after the other, from the left.
    let come = |i: usize| match d.moved() {
        Move::Open => up3(ramp(f, 10.0 + 2.0 * i as f32, 10.0)),
        Move::Turn { .. } => up3(ramp(f, i as f32, 8.0)),
        _ => 1.0,
    };
    let n = facts.len();
    for (i, x) in facts.into_iter().enumerate() {
        let y = 146.0 + 88.0 * i as f32;
        let mark = a.mark();
        a.shapes.push(pill("fact", [697.5, y, 257.0, 28.0], 14.0, PILL_NAVY));
        a.text("fact_centre", x.label, [697.5, y, 257.0, 28.0], 21.0, PILL_WORD);
        a.item_icon(x.icon, [799.0, y + 58.0], 0.83);
        a.text("fact_value", x.value, [867.0, y + 33.0, 430.0, 48.0], 31.0, BLACK);
        if let Some(p) = x.level {
            a.shapes.push(slab("level_track", [984.0, y + 56.0, 200.0, 8.0], -2.5, [190, 198, 214, 255]));
            a.shapes.push(slab("level", [984.0, y + 56.0, 200.0 * (p as f32 / 100.0).min(1.0) * come(i), 8.0], -2.5, EDGE_RED));
        }
        a.carry(mark, [-100.0 * (1.0 - come(i)), 0.0], come(i));
    }
    let mark = a.mark();
    a.info(&note, [697.0, 160.0 + 88.0 * n as f32], 310.0, 3, INK);
    a.carry(mark, [-100.0 * (1.0 - come(n)), 0.0], come(n));

    // Until then the words of the list are there.
    if opening && f < 3.0 {
        return;
    }
    let does = match now {
        Thing::Device(mac) => match state.bluetooth_rows().iter().find(|d| d.mac == *mac) {
            Some(d) if d.connected => "Disconnect",
            Some(d) if d.paired => "Connect",
            _ => "Pair",
        },
        _ => "Choose",
    };
    match now {
        Thing::Sound(_) => a.guide("Which device do you want to use?", &[("\u{2190} \u{2192}", "Volume"), ("Space", "Mute"), ("Enter", does), ("Esc", "Back")]),
        Thing::Screen(_) => a.guide("What is this screen like?", &[("\u{2190} \u{2192}", "Brightness"), ("Esc", "Back")]),
        _ => a.guide("Which device do you want to use?", &[("Enter", does), ("Esc", "Back")]),
    }
}

/// Inner and outer distance of the sides of the triangle from its middle, frame by frame, in two pulses.
const FLASH: [(f32, f32, f32); 13] = [
    (0.0, 90.0, 240.0), (2.0, 91.0, 302.0), (3.0, 97.0, 348.0), (4.0, 110.0, 405.0), (5.0, 151.0, 493.0), (6.0, 176.0, 526.0), (8.0, 211.0, 567.0),
    (9.0, 260.0, 604.0), (10.0, 322.0, 629.0), (11.0, 392.0, 664.0), (12.0, 489.0, 687.0), (13.0, 605.0, 718.0), (14.0, 741.0, 762.0),
];
const AFTER: [(f32, f32, f32); 5] = [(15.0, 792.0, 868.0), (17.0, 813.0, 868.0), (19.0, 835.0, 868.0), (20.0, 849.0, 868.0), (25.0, 866.0, 868.0)];
/// It starts this many frames after the new values are there.
const FLASH_WAIT: f32 = 3.0;
pub const FLASH_SECONDS: f32 = 0.6;

/// The hollow triangle that flashes over everything when something has been equipped.
pub(crate) fn flash(age: f32, a: &mut Art) {
    let f = age * 60.0 - FLASH_WAIT;
    let Some((inner, outer)) = [&FLASH[..], &AFTER[..]].into_iter().flat_map(|t| t.windows(2)).find(|w| f >= w[0].0 && f < w[1].0).map(|w| {
        let t = (f - w[0].0) / (w[1].0 - w[0].0);
        (w[0].1 + (w[1].1 - w[0].1) * t, w[0].2 + (w[1].2 - w[0].2) * t)
    }) else {
        return;
    };
    // The ways its sides look, 120 degrees apart; a corner is twice as far from the middle as the side it faces.
    const LOOKS: [[f32; 2]; 3] = [[-0.671, -0.742], [-0.307, 0.952], [0.978, -0.210]];
    let corner = |r: f32, k: usize| [538.0 - 2.0 * r * LOOKS[k][0], 433.0 - 2.0 * r * LOOKS[k][1]];
    let sides: Vec<[[f32; 2]; 4]> = (0..3).map(|k| (k, (k + 1) % 3)).map(|(k, l)| [corner(outer, k), corner(outer, l), corner(inner, l), corner(inner, k)]).collect();
    a.shapes.push(mesh("far:flash", sides.iter().map(|s| &s[..]), [255, 255, 255, 112]));
}

// ---- Item ----

/// How far the page is open, 0 to 1, and how much is seen of the folders on the left.
pub(crate) fn opened(d: &Detail) -> [f32; 2] {
    let f = d.frame();
    match d.moved() {
        Move::Enter => [0.0, 1.0],
        Move::Open => [up2(ramp(f, 0.0, 8.0)), 1.0 - ramp(f, 0.0, 4.0)],
        Move::Turn { .. } => [1.0, 0.0],
        Move::Close => [1.0 - up2(ramp(f, 0.0, 8.0)), ramp(f, 4.0, 6.0)],
    }
}

/// The place of one of the things to do with a clip or a file.
pub fn item_act_rect(i: usize) -> [f32; 4] {
    [0.0, LEFT_Y + LEFT_STEP * i as f32, 830.0, LEFT_H]
}

/// Where the picture may be, on its black plate.
pub const FRAME: [f32; 4] = [44.0, 516.0, 716.0, 470.0];

/// The corners of a colour that was copied as `#rgb` or `#rrggbb`; one with its own transparency is shown without it.
fn colour(t: &str) -> Option<Rgba> {
    let h = t.trim().strip_prefix('#')?;
    let two = |i: usize| u8::from_str_radix(h.get(2 * i..2 * i + 2)?, 16).ok();
    let one = |i: usize| u8::from_str_radix(h.get(i..i + 1)?, 16).ok().map(|v| v * 17);
    match h.len() {
        3 | 4 => Some([one(0)?, one(1)?, one(2)?, 255]),
        6 | 8 => Some([two(0)?, two(1)?, two(2)?, 255]),
        _ => None,
    }
}

/// What the lower right says: kind, size and place.
fn about(state: &CampState, t: &Thing) -> String {
    let look = state.detail().look.as_ref();
    let mut v = Vec::new();
    match t {
        Thing::Clip(c) => v.push(of_clip(c).word.to_string()),
        Thing::File(p) => v.push(of_file(p.rsplit('/').next().unwrap_or(p)).word.to_string()),
        _ => {}
    }
    if let Some((w, h)) = look.and_then(|l| l.pixels) {
        v.push(format!("{w} x {h}"));
    }
    if let Some(n) = look.and_then(|l| l.size) {
        v.push(size_words(n));
    }
    let mut s = v.join(", ");
    if let Some(l) = look.filter(|l| !l.changed.is_empty()) {
        s += &format!(". Changed {}", l.changed.to_lowercase());
    }
    if let Thing::File(p) = t {
        let folder = p.rsplit_once('/').map_or("/", |(f, _)| if f.is_empty() { "/" } else { f });
        let parts: Vec<&str> = folder.split('/').collect();
        let short = if parts.len() > 3 && parts[1] == "home" { format!("~/{}", parts[3..].join("/")) } else if parts.len() == 3 && parts[1] == "home" { "~".into() } else { folder.to_string() };
        s += &format!(". In {short}");
    }
    s
}

pub(crate) fn item_page(state: &CampState, a: &mut Art) {
    let Some(thing) = state.thing_at(state.selected()) else { return };
    let d = state.detail();
    let (f, opening) = (d.frame(), d.moved() == Move::Open);
    for (i, act) in state.item_acts().into_iter().enumerate() {
        let y = item_act_rect(i)[1];
        let sel = i == d.act();
        let mark = a.mark();
        if sel {
            a.shapes.push(poly("focus_edge", &[[0.0, y - 8.0], [849.0, y - 8.0], [840.0, y + 30.0], [0.0, y + 30.0]], EDGE_RED));
        }
        let (name, hint) = act.words();
        a.left_row(format!("act_{i}"), y, WEDGES[i % WEDGES.len()], name, sel, "camp_act");
        a.text("camp_act_hint", hint, [540.0, y, 270.0, LEFT_H], 25.0, if sel { BLACK } else { CYAN });
        if opening {
            let t = up3(ramp(f, 3.0 + 2.0 * i as f32, 12.0));
            a.carry(mark, [-100.0 * (1.0 - t), 0.0], t);
        }
    }

    // What is in it, on a black plate that opens to the right.
    let t = if opening { up3(ramp(f, 4.0, 14.0)) } else { 1.0 };
    let (y0, y1) = (496.0, 1006.0);
    let right = |y: f32| (840.0 - 13.0 / 82.0 * (y - y0)) * t;
    a.shapes.push(poly("look", &[[0.0, y0], [right(y0), y0], [right(y1), y1], [0.0, y1]], BLACK));
    a.shapes.push(poly("look_line", &[[0.0, y0], [right(y0), y0], [right(y0 + 6.0), y0 + 6.0], [0.0, y0 + 6.0]], CYAN));
    // The picture is put away at once when the page closes.
    if t < 1.0 || !d.is_open() {
        return;
    }
    let come = ramp(d.read_age * 60.0, 0.0, 8.0);
    let [x, y, w, h] = FRAME;
    let swatch = match &thing {
        Thing::Clip(c) => colour(&c.preview),
        _ => None,
    };
    let words = |a: &mut Art, text: &str| a.text("look_centre", text, [x, y, w, h], 29.0, CYAN);
    match (&d.look, d.picture) {
        _ if swatch.is_some() => a.shapes.push(poly("swatch", &[[x, y], [x + w, y], [x + w - 60.0, y + h], [x, y + h]], swatch.expect("just asked"))),
        (_, Some([pw, ph])) => a.picture = Some(PictureAt { rect: [x + (w - pw) / 2.0, y + (h - ph) / 2.0, pw, ph], lean: 0.0, light: [come; 3], day: [come; 3] }),
        // Most are there before anybody would read this.
        (None, _) if d.age > 0.5 => words(a, "Looking\u{2026}"),
        (None, _) => {}
        (Some(l), _) if !l.lines.is_empty() => {
            // Indents are kept: in a program they say something.
            let px = 28.0;
            let all = l.lines.iter().flat_map(|line| {
                let gap = line.len() - line.trim_start().len();
                let inset = (gap as f32 * 9.0).min(240.0);
                wrap(line.trim(), px, w - 50.0 - inset, 12).into_iter().map(move |t| (t, inset))
            });
            for (i, (line, inset)) in all.take(12).enumerate() {
                if !line.is_empty() {
                    a.text("look_line", line, [x + inset, y + 38.0 * i as f32, w - inset, 38.0], px, faded(WHITE, come));
                }
            }
        }
        (Some(l), _) => words(a, if l.note.is_empty() { "No preview" } else { l.note }),
    }
}

pub(crate) fn item_words(state: &CampState) -> String {
    state.thing_at(state.selected()).map(|t| about(state, &t)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copied_colour_is_read_in_every_way_it_is_written() {
        assert_eq!(colour("#2df0ff"), Some([45, 240, 255, 255]));
        assert_eq!(colour(" #f80 "), Some([255, 136, 0, 255]));
        assert_eq!(colour("#11223344"), Some([17, 34, 51, 255]));
        assert_eq!((colour("#12"), colour("#zzzzzz"), colour("#ééé"), colour("2df0ff")), (None, None, None, None));
    }

    #[test]
    fn the_flash_only_grows_and_ends() {
        let wide = |f: f32| {
            let mut a = Art::default();
            flash((f + FLASH_WAIT + 0.01) / 60.0, &mut a);
            a.shapes.first().map(|s| s.vertices.iter().fold(0.0f32, |m, v| m.max(v.pos[0])))
        };
        assert!(wide(-2.0).is_none() && wide(26.0).is_none());
        let steps: Vec<f32> = [0.0, 3.0, 6.0, 10.0, 13.0, 15.0].iter().map(|f| wide(*f).unwrap()).collect();
        assert!(steps.windows(2).all(|w| w[1] > w[0]), "{steps:?}");
    }

    #[test]
    fn the_chosen_name_is_always_among_those_shown() {
        for n in 1..25 {
            for at in 0..n {
                let first = first_shown(at, n);
                assert!(at >= first && at < first + SHOWN && first + SHOWN.min(n) <= n, "{at} of {n}");
            }
        }
    }
}
