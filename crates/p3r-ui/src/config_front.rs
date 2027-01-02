//! What Config opens with: the game's own page of it, the names of the pages with what is set on them. Places are from
//! `p3r-reload-menu/data/measurements/system-layout.json`, which were taken from the footage.
use crate::art::*;
use crate::config::{layout, settle, ConfigState};
use p3r_actions::desk::{Desk, Group, Id};

/// The navy board and the white band under it.
const BOARD: [[f32; 2]; 9] = [[0.0, 0.0], [1060.0, 0.0], [1262.0, 202.0], [1284.0, 240.0], [1292.0, 300.0], [1290.0, 400.0], [847.0, 843.0], [53.0, 843.0], [0.0, 790.0]];
const BOARD_NAVY: Rgba = [20, 27, 64, 255];
const ROW_CYAN: Rgba = [31, 235, 237, 255];
const BAND_Y: f32 = 843.0;
/// The red under the white of the chosen row.
const RED: Rgba = [246, 14, 90, 255];
const VALUE_X: f32 = 736.0;

fn info(g: Group) -> &'static str {
    match g {
        Group::Desktop => "Change how the menu moves and what is behind it",
        Group::Sound => "Change how loud the menu and messages are",
        Group::Screens => "Change the night light and the brightness keys",
        Group::Pointer => "Change how the touchpad and the mouse behave",
        Group::Keyboard => "Change the layout and how keys repeat",
        Group::Away => "Change what happens while you are away",
    }
}

/// What is set on a page, in a few words.
fn said(desk: &Desk, g: Group) -> String {
    let on = |id| desk.get(id) != 0;
    match g {
        Group::Desktop => desk.shown(Id::Motion),
        Group::Sound => desk.shown(Id::MenuSound),
        Group::Screens if on(Id::NightOn) => format!("Night light {}", desk.shown(Id::Warmth)),
        Group::Screens => "Night light off".into(),
        Group::Pointer => if on(Id::Tap) { "Tap to click" } else { "No tap to click" }.into(),
        Group::Keyboard => desk.shown(Id::Layout),
        Group::Away => match (desk.get(Id::ScreensOff), desk.get(Id::Lock)) {
            (0, 0) => "Stays on".into(),
            (0, _) => format!("Locks: {}", desk.shown(Id::Lock)),
            _ => format!("Off: {}", desk.shown(Id::ScreensOff)),
        },
    }
}

/// The light of the player in his hand.
pub(crate) fn player(a: &mut Art, open: f32) {
    a.shapes.push(glow("far:player", [1510.0 + 380.0 * open, 792.0], [250.0, 190.0], [16, 205, 240, 190]));
}

/// `open` is how far the chosen page has come over this, 0 to 1. It covers all but the band, which sinks.
pub(crate) fn front(a: &mut Art, state: &ConfigState, open: f32) {
    let mark = a.mark();
    a.under.push(Piece::Plate(slab("band", [0.0, BAND_Y, 1920.0, 1080.0 - BAND_Y], 0.0, WHITE)));
    a.under.push(Piece::Plg { name: "CONFIG", pos: [-1.0, 845.0], scale: 1.0, angle: 0.0, tint: TITLE_GREY });
    a.carry(mark, [0.0, 250.0 * open], 1.0);
    a.under.push(Piece::Shape(poly("front_board", &BOARD, BOARD_NAVY)));

    a.sprite_at(sprite::INFO, [148.0, 66.0], 1.0, ROW_CYAN);
    a.text("front_info", info(state.selected_group()), [240.0, 62.0, 800.0, 40.0], 30.0, ROW_CYAN);
    let chosen = layout::front_rect(Group::ALL.iter().position(|g| *g == state.selected_group()).unwrap_or(0));
    let from = state.front_from.unwrap_or(chosen[1]);
    let y = from + (chosen[1] - from) * settle(state.age, 0.1);
    let [_, _, w, h] = chosen;
    a.shapes.push(pill("focus_edge", [-16.0, y - 8.5, w + 20.0, h], 10.0, RED));
    a.shapes.push(pill("focus", [-20.0, y, w + 20.0, h], 10.0, WHITE));
    for (i, g) in Group::ALL.iter().enumerate() {
        let r = layout::front_rect(i);
        let here = *g == state.selected_group();
        a.text("front_row_right", g.label(), [60.0, r[1], 510.0, r[3]], 34.0, if here { BLACK } else { ROW_CYAN });
        a.texts.last_mut().expect("just added").selected = here;
        a.text("front_value", said(state.desk(), *g), [VALUE_X, r[1], 290.0, r[3]], 27.0, if here { WHITE } else { [142, 168, 214, 255] });
    }
}
