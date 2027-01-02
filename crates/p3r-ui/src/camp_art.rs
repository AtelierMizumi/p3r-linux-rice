//! How the seven Camp sub-screens look. State and keys are in `camp.rs`.

use crate::art::*;
use crate::detail::Move;
use crate::detail_art::layers;
use crate::item_icon;
use crate::links::arcana_of;
use crate::stats_art::{ramp, up2};
use crate::quest_art;
use crate::thing_art;
use crate::camp::{files_of, layout, CampCommand, CampScreenKind, CampSnapshot, CampState, DisplayRow};
use crate::root::SceneError;
use crate::links::{warp_line, MORE, WARP};
use p3r_actions::camp::{days_in_month, AudioSink, BluetoothDevice, moon_phase_for, shift_days, CalendarDate, CalendarSnapshot, NiriWindow, PersonaSnapshot, QuestSnapshot, WarpState};
use p3r_actions::displays::Mode;
use p3r_actions::peek::size_words;
use p3r_data::Plg;

const MUTED: Rgba = [150, 154, 167, 255];
const INK: Rgba = [4, 10, 40, 255];

/// One entry of a list screen.
#[derive(Clone)]
struct Row {
    left: String,
    /// Short value at the right end.
    right: String,
    /// Boxed state on Quest, number on Social Link, arcana plate on Persona.
    tag: String,
    /// Current, connected, playing: drawn in the stronger colour.
    active: bool,
    /// What the lower part of the screen says while the row is selected.
    info: String,
    /// One of the game's pictures of items, on Item and Equip.
    icon: usize,
}

fn row(left: impl Into<String>, right: impl Into<String>, tag: impl Into<String>, active: bool, info: impl Into<String>) -> Row {
    Row { left: left.into(), right: right.into(), tag: tag.into(), active, info: info.into(), icon: item_icon::PLATE }
}

impl Row {
    fn icon(self, icon: usize) -> Self {
        Self { icon, ..self }
    }
}

/// `twin` says that another one bears the same name: only then is the address worth showing to everybody who looks on.
fn bluetooth_row(b: &BluetoothDevice, twin: bool, busy: Option<&CampCommand>) -> Row {
    let doing = match busy {
        Some(CampCommand::SetBluetooth { mac, connect }) if *mac == b.mac => Some(if *connect { "Connecting…" } else { "Disconnecting…" }),
        Some(CampCommand::PairBluetooth(mac)) if *mac == b.mac => Some("Pairing…"),
        _ => None,
    };
    let (value, info) = if b.connected {
        (b.battery.map_or("Connected".to_string(), |p| format!("Battery {p}%")), "In use. Enter disconnects it.")
    } else if b.paired {
        ("Not connected".to_string(), "One of your devices. Enter connects it; it must be on and near.")
    } else {
        ("New".to_string(), "Not one of your devices yet. Enter pairs and connects it.")
    };
    let info = if doing.is_some() { "You can go on using the menu." } else { info };
    let info = if twin { format!("{info} {}", b.mac) } else { info.to_string() };
    row(&b.name, doing.map_or(value, str::to_string), if b.connected { "E" } else { "" }, b.connected, info)
}

/// 1.25 is written so, 1.5 without a useless nought.
fn scale_label(hundredths: u32) -> String {
    format!("{}x", hundredths as f32 / 100.0)
}

fn display_row(state: &CampState, s: &p3r_actions::camp::EquipSnapshot, which: DisplayRow) -> Row {
    let screen = state.chosen_screen();
    let name = screen.map_or("", |s| s.label.as_str());
    let wish = state.wished();
    let level = |p: Option<u8>| p.map_or_else(|| "Fixed".to_string(), |p| format!("{p}%"));
    // What was chosen but not applied stands in the colour of what is not in use.
    let choice = |label: &str, now: Option<String>, wished: Option<String>, what: &str| {
        let changed = now != wished;
        let info = match (state.trial(), changed) {
            (Some(n), _) => format!("Is the picture good? Enter keeps it. Without an answer the old one comes back in {n} s."),
            (None, true) => format!("Enter tries it on {name}. Now it is {}.", now.unwrap_or_default()),
            (None, false) => format!("{what} of {name}. Left and Right choose, Enter tries it."),
        };
        row(label, wished.unwrap_or_default(), "", !changed, info)
    };
    match which {
        DisplayRow::Overall => {
            let many = s.display.as_ref().is_ok_and(|d| d.screens.iter().filter(|s| s.level.is_some()).count() > 1);
            let (value, info) = match &s.display {
                Ok(d) if many => (level(d.brightness_pct), "Left and Right dim all screens by the same share, so they stay as far apart as you set them.".to_string()),
                Ok(d) => (level(d.brightness_pct), "Left and Right change it by 5%.".to_string()),
                Err(e) => ("n/a".to_string(), e.clone()),
            };
            row(if state.display_rows().contains(&DisplayRow::Screen) { "All screens" } else { "Brightness" }, value, "", true, info)
        }
        DisplayRow::Screen => row("Screen", name, "", true, "The next lines are about this screen. Left and Right go to another one."),
        DisplayRow::Brightness => {
            let pct = screen.and_then(|s| s.percent());
            row("Brightness", level(pct), "", true, if pct.is_some() { format!("Of {name} alone. Left and Right change it by 5%.") } else { format!("{name} takes no brightness commands. It needs ddcutil, and DDC/CI switched on in the monitor's own menu.") })
        }
        DisplayRow::Rate => choice("Refresh rate", screen.and_then(|s| s.mode).map(|m| m.rate_label()), wish.and_then(|w| w.0).map(|m| m.rate_label()), "The refresh rate"),
        DisplayRow::Size => {
            let label = |m: Mode| format!("{}x{}", m.width, m.height);
            choice("Resolution", screen.and_then(|s| s.mode).map(label), wish.and_then(|w| w.0).map(label), "The resolution")
        }
        DisplayRow::Scale => choice("Scaling", screen.map(|s| scale_label(s.scale)), wish.map(|w| scale_label(w.1)), "The size of text and windows"),
        DisplayRow::Night => {
            let n = s.display.as_ref().map(|d| d.night).unwrap_or_default();
            row("Night light", if n.on { "On" } else { "Off" }, "", n.on, format!("Warm light, {}, at {} K. Config, Screens has the hours and the warmth.", n.hours(), n.kelvin))
        }
    }
}

fn rows_of(state: &CampState) -> (Vec<Row>, &'static str) {
    match (state.snapshot(), state.tab()) {
        (CampSnapshot::Item(_), _) if state.loading() => (Vec::new(), "Looking…"),
        (CampSnapshot::Item(s), 0) => (
            s.clipboard.iter().enumerate().map(|(i, c)| row(item_icon::clip_line(c), "", (i + 1).to_string(), i == 0, item_icon::clip_line(c)).icon(item_icon::of_clip(c).icon)).collect(),
            "Nothing has been copied yet",
        ),
        (CampSnapshot::Item(s), t) => (
            files_of(s, t)
                .iter()
                .map(|f| {
                    let size = f.size.map(size_words).unwrap_or_default();
                    row(&f.name, if t == 1 { f.folder.clone() } else { size }, "", false, &f.path).icon(item_icon::of_file(&f.name).icon)
                })
                .collect(),
            if t == 1 { "No recent files" } else { "No files here" },
        ),
        (CampSnapshot::Equip(s), 0) => {
            let (value, on) = match &s.audio {
                Ok(a) if a.muted => ("Muted".to_string(), false),
                Ok(a) => (format!("{}%", a.volume_pct), true),
                Err(_) => ("n/a".to_string(), false),
            };
            let note = match &s.audio {
                Ok(_) => "The output in use. Left and Right change it by 5%, Space mutes it.".to_string(),
                Err(e) => e.clone(),
            };
            let mut v = vec![row("Master volume", value, "", on, note).icon(item_icon::SOUND)];
            let level = |k: &AudioSink| match (k.volume_pct, k.muted) {
                (_, true) => "Muted".to_string(),
                (Some(p), _) => format!("{p}%"),
                _ => String::new(),
            };
            let tag = |k: &AudioSink| if k.is_default { "E" } else { "" };
            v.extend(s.sinks.iter().map(|k| row(&k.name, level(k), tag(k), k.is_default, if k.is_default { "Sound comes out here now. Left and Right change it, Space mutes it." } else { "Enter sends the sound here. Left and Right change its own volume." }).icon(item_icon::of_sound(k, false).icon)));
            v.extend(s.mics.iter().map(|k| row(&k.name, level(k), tag(k), k.is_default, if k.is_default { "Programs hear you through this one. Left and Right change it, Space mutes it." } else { "Enter makes this the microphone. A muted one stays muted." }).icon(item_icon::of_sound(k, true).icon)));
            (v, "No sound devices")
        }
        (CampSnapshot::Equip(s), 1) => (state.display_rows().into_iter().map(|r| {
            let icon = match r {
                DisplayRow::Overall | DisplayRow::Brightness => item_icon::LIGHT,
                DisplayRow::Screen => item_icon::SCREEN,
                DisplayRow::Rate => item_icon::RATE,
                DisplayRow::Size => item_icon::SIZE,
                DisplayRow::Scale => item_icon::SCALE,
                DisplayRow::Night => item_icon::MOON,
            };
            display_row(state, s, r).icon(icon)
        }).collect(), "No screens"),
        (CampSnapshot::Equip(_), _) => {
            let mut v: Vec<Row> = state.bluetooth_rows().iter().map(|b| bluetooth_row(b, state.bluetooth_rows().iter().filter(|o| o.name == b.name).count() > 1, state.busy()).icon(item_icon::of_bluetooth(b).icon)).collect();
            let looking = state.busy() == Some(&CampCommand::SearchBluetooth);
            v.push(row("Look for new devices", if looking { "Searching…" } else { "" }, "", false, "Put the device in pairing mode, then press Enter. It takes 8 seconds.").icon(item_icon::SEARCH));
            (v, "")
        }
        (CampSnapshot::Persona(s), 0) => (
            s.windows.iter().map(|w| row(&w.title, "", &w.app_id, w.is_focused, &w.title)).collect(),
            "No windows are open",
        ),
        (CampSnapshot::Persona(s), _) => {
            let mut v = vec![row("Show all workspaces", "", "Overview", false, "Every workspace side by side.")];
            v.extend(s.workspaces.iter().map(|w| {
                let n = if w.window_count == 1 { "1 window".to_string() } else { format!("{} windows", w.window_count) };
                row(w.name.as_ref().map_or(n.clone(), |name| format!("{name}, {n}")), "", format!("No {}", w.idx), w.is_focused, w.output.as_deref().map(|o| format!("On screen {o}")).unwrap_or_default())
            }));
            (v, "No workspaces")
        }
        (CampSnapshot::Quest(s), 0) => (
            s.tasks.iter().map(|t| row(&t.title, "", if t.done { "Done" } else { "Open" }, !t.done, &t.detail)).collect(),
            "No tasks",
        ),
        (CampSnapshot::Quest(s), 1) => (
            s.services.iter().map(|u| row(u.unit.trim_end_matches(".service"), "", quest_art::state_word(u), u.state == "failed", format!("{} {}", with_stop(&u.description), if p3r_actions::service::carries_session(&u.unit) { "Your session runs on it, so it cannot be restarted here." } else { "Enter restarts it." }))).collect(),
            "No services",
        ),
        (CampSnapshot::Quest(s), _) => (
            [vec![
                row("Installed packages", s.package_count.map(|n| n.to_string()).unwrap_or_else(|| "n/a".into()), "", true, "Counted by pacman."),
                row("Last full upgrade", s.last_upgrade.clone().unwrap_or_else(|| "n/a".into()), "", true, match s.upgraded.len() {
                    0 => "From the pacman log.".into(),
                    1 => "It brought one package. It is below.".into(),
                    n => format!("It brought {n} packages. They are below."),
                }),
            ], s.upgraded.iter().map(|u| row(&u.name, &u.to, "", false, format!("It was {} before.", u.from))).collect()].concat(),
            "",
        ),
        (CampSnapshot::Commu(s), 0) => {
            let on = s.wifi_enabled == Some(true);
            let line = |i: usize, name: &str, uuid: Option<&str>, usual: String| state.card_event(name, uuid, state.selected() == i).unwrap_or(usual);
            let mut v = vec![row("Wi-Fi", line(0, "Wi-Fi", None, if on { "Radio is on" } else { "Radio is off" }.into()), if on { "ON" } else { "OFF" }, on, "")];
            if let Some(w) = &s.warp {
                let on = w.state == WarpState::On;
                v.push(row(WARP, line(1, WARP, None, warp_line(w)), if on { "ON" } else { "OFF" }, on, ""));
            }
            let first = v.len();
            v.extend(s.connections.iter().enumerate().map(|(i, c)| row(&c.name, line(first + i, &c.name, Some(&c.uuid), connection_type(&c.conn_type)), if c.active { "ON" } else { "" }, c.active, "")));
            let first = v.len();
            v.extend(s.bluetooth.iter().enumerate().map(|(i, b)| row(&b.name, line(first + i, &b.name, None, "Bluetooth".into()), if b.connected { "ON" } else { "" }, b.connected, "")));
            v.push(row(MORE, "All network settings", "", false, ""));
            (v, "")
        }
        (CampSnapshot::Commu(s), _) => (
            s.wifi_aps
                .iter()
                .enumerate()
                .map(|(i, a)| row(&a.ssid, state.card_event(&a.ssid, a.saved.as_deref(), state.selected() == i).unwrap_or_else(|| state.wifi_line(a)), (a.signal as usize).div_ceil(10).clamp(1, 10).to_string(), a.in_use, ""))
                .collect(),
            "No networks found",
        ),
        _ => (Vec::new(), ""),
    }
}

fn with_stop(s: &str) -> String {
    if s.is_empty() || s.ends_with('.') { s.to_string() } else { format!("{s}.") }
}

pub(crate) fn connection_type(t: &str) -> String {
    match t {
        "802-11-wireless" | "wifi" => "Wi-Fi".into(),
        "802-3-ethernet" | "ethernet" => "Cable".into(),
        "wireguard" | "vpn" | "tun" => "VPN".into(),
        t => t.into(),
    }
}

/// Dark strip with every tab in it, the current one in a white pill, red arrows at the ends.
fn tab_strip(a: &mut Art, state: &CampState) {
    let kind = state.kind();
    let tabs = state.tabs();
    let (first, last) = (layout::tab_rect(kind, 0), layout::tab_rect(kind, tabs.len() - 1));
    let (x0, x1, h) = (first[0], last[0] + last[2], first[3]);
    a.shapes.push(pill("tab_strip", [x0 - 8.0, first[1] - 3.0, x1 - x0 + 16.0, h + 6.0], 34.0, [7, 6, 65, 235]));
    for (i, label) in tabs.iter().enumerate() {
        let r = layout::tab_rect(kind, i);
        let sel = i == state.tab();
        if sel {
            a.shapes.push(pill("tab_pill", r, 31.0, WHITE));
        }
        a.text("camp_tab_centre", *label, r, 29.0, if sel { INK } else { WHITE });
        a.texts.last_mut().expect("just added").selected = sel;
    }
    let y = first[1] + h / 2.0;
    a.chevrons([x0 - 46.0, y], [x1 + 46.0, y], 0.72);
}

fn left_text(a: &mut Art, text: String, r: [f32; 4], px: f32, color: Rgba, selected: bool) {
    a.text("camp_row_left", text, r, px, color);
    a.texts.last_mut().expect("just added").selected = selected;
}

fn empty(a: &mut Art, msg: &str, [x, y, w, h]: [f32; 4]) {
    a.text("camp_empty", msg, [x + 20.0, y, w - 20.0, h], 32.0, CYAN);
}

struct Listing {
    rows: Vec<Row>,
    first: usize,
    shown: usize,
    selected: usize,
    empty: &'static str,
}

impl Listing {
    fn of(state: &CampState) -> Self {
        let (rows, empty) = rows_of(state);
        let first = state.scroll().min(rows.len());
        let shown = (rows.len() - first).min(layout::visible_rows(state.kind()));
        Self { rows, first, shown, selected: state.selected(), empty }
    }

    fn visible(&self) -> impl Iterator<Item = (usize, bool, &Row)> {
        (0..self.shown).map(|s| (s, self.first + s == self.selected, &self.rows[self.first + s]))
    }

    fn info(&self) -> &str {
        self.rows.get(self.selected).map(|r| r.info.as_str()).unwrap_or("")
    }
}

fn item(state: &CampState, a: &mut Art) {
    let l = Listing::of(state);
    a.under.push(Piece::Plate(poly("header", &[[0.0, 0.0], [1920.0, 0.0], [1920.0, 203.0], [0.0, 203.0]], WHITE)));
    a.under.push(Piece::Plg { name: "Item", pos: [339.0, 91.0], scale: 1.0, angle: 0.97, tint: TITLE_GREY });

    // Behind the page of one item the list stays, dimmer, as while an item is given to somebody.
    let [open, folders] = thing_art::opened(state.detail());
    if open > 0.0 {
        let mark = a.mark();
        thing_art::item_page(state, a);
        a.carry(mark, [0.0, 0.0], if state.detail().is_open() { 1.0 } else { open });
    }
    let mark = a.mark();
    for (i, label) in state.tabs().iter().enumerate().filter(|_| folders > 0.0) {
        let sel = i == state.tab();
        let y = layout::tab_rect(CampScreenKind::Item, i)[1];
        a.left_row(format!("tab_{i}"), y, WEDGES[i % WEDGES.len()], label, sel, "camp_tab");
        let n = match state.snapshot() {
            CampSnapshot::Item(s) if i == 0 => s.clipboard.len(),
            CampSnapshot::Item(s) => files_of(s, i).len(),
            _ => 0,
        };
        left_count(a, n, y, sel, if i == 0 { "CLIPS" } else { "FILES" });
    }
    a.carry(mark, [0.0, 0.0], folders);
    a.chevrons([1048.0, 122.0], [1868.0, 122.0], 0.8);
    a.text("page_centre", state.tabs()[state.tab()], [1150.0, 84.0, 616.0, 50.0], 34.0, BLACK);
    let n = state.tabs().len();
    for i in 0..n {
        let x = 1458.0 + 35.0 * (i as f32 - (n as f32 - 1.0) / 2.0);
        a.sprite(sprite::DOT, [x, 160.0], 1.0, BLACK);
        if i == state.tab() {
            a.sprite(sprite::DOT_RING, [x, 160.0], 1.0, [158, 158, 158, 255]);
        }
    }

    if l.rows.is_empty() {
        empty(a, l.empty, layout::row_rect(CampScreenKind::Item, 0));
    }
    for (slot, sel, r) in l.visible() {
        let b = layout::row_rect(CampScreenKind::Item, slot);
        let mark = a.mark();
        if sel && open > 0.5 {
            a.shapes.push(slab("chosen_edge", [b[0] - 9.0, b[1] - 9.0, 1960.0 - b[0], 20.0], 0.0, [61, 138, 194, 158]));
            a.shapes.push(slab("chosen", [b[0] - 14.0, b[1] - 5.0, 1960.0 - b[0], b[3] + 11.0], 0.0, [28, 59, 107, 199]));
        } else if sel {
            a.focus([b[0] - 14.0, b[1] - 5.0, 1960.0 - b[0], b[3] + 11.0], 0.0);
        }
        let x = 1112.0 - 9.0 * slot as f32;
        a.item_icon(r.icon, [x + 56.0, b[1] + 28.0], 0.78);
        let folder = !r.right.is_empty();
        if r.active {
            a.sprite_at(sprite::NEW, [1024.0, b[1] - 8.0], 1.0, WHITE);
        }
        let w = if folder { 390.0 } else { 1836.0 - x - 133.0 };
        left_text(a, r.left.clone(), [x + 133.0, b[1], w, b[3]], 33.0, if sel && open > 0.5 { [199, 240, 255, 230] } else if sel { BLACK } else { CYAN }, sel);
        if folder {
            a.shapes.push(pill("folder", [x + 540.0, b[1] + 9.0, 240.0, 40.0], 14.0, BLACK));
            a.text("camp_row_value_centre", &r.right, [x + 552.0, b[1] + 9.0, 216.0, 40.0], 24.0, WHITE);
        }
        if !sel {
            a.carry(mark, [0.0, 0.0], 1.0 - 0.48 * open);
        }
    }
    a.scrollbar([1888.0, 300.0, 14.0, 330.0], -40.0, l.first, l.shown, l.rows.len());
    if state.detail().is_open() {
        a.info(&thing_art::item_words(state), [1150.0, 752.0], 540.0, 4, CYAN);
        a.guide("What do you want to do with it?", &[("\u{2190} \u{2192}", "Next"), ("Enter", "Do it"), ("Esc", "Back")]);
        return;
    }
    a.info(l.info(), [1150.0, 752.0], 540.0, 4, CYAN);
    let keys: &[(&str, &str)] = if state.tab() == 0 { &[("Tab", "Page"), ("Space", "Look closer"), ("Enter", "Copy again"), ("Esc", "Back")] } else { &[("Tab", "Page"), ("Space", "Look closer"), ("Enter", "Open"), ("Esc", "Back")] };
    a.guide(if state.tab() == 0 { "What do you want to paste?" } else { "Which file do you want to open?" }, keys);
}

/// The number at the right end of a left-hand row, set like HP in the party list.
pub(crate) fn left_count(a: &mut Art, n: usize, y: f32, selected: bool, unit: &'static str) {
    let c = if selected { BLACK } else { CYAN };
    a.text("left_unit", unit, [560.0, y + 32.0, 110.0, 30.0], 21.0, c);
    a.digits(n, 790.0, y + 13.0, 1.15, c);
    a.shapes.push(slab("left_line", [566.0, y + 62.0, 228.0, 6.0], -2.0, CYAN));
}

fn equip(state: &CampState, a: &mut Art) {
    let [paper, list, page] = thing_art::sweep(state.detail());
    equip_board(a);
    thing_art::paper(paper, a);
    if list > 0.0 {
        let mark = a.mark();
        equip_list(state, a);
        a.carry(mark, [0.0, 0.0], list);
    }
    if page > 0.0 {
        let mark = a.mark();
        thing_art::worn_page(state, a);
        a.carry(mark, [0.0, 0.0], page);
    }
    thing_art::flash(state.equipped_age, a);
}

fn equip_board(a: &mut Art) {
    a.under.push(Piece::Plate(poly("flap", &[[1505.0, 0.0], [1858.0, 0.0], [1840.0, 232.0], [1735.0, 170.0], [1590.0, 70.0]], WHITE)));
    a.under.push(Piece::Plate(poly("strip", &[[850.0, 0.0], [1185.0, 0.0], [1890.0, 705.0], [1890.0, 1040.0]], WHITE)));
    // His head and ribbon throw their shadow on the board too (footage 4d6x1CIgLSc, frames 9000 and 9060).
    a.under.push(Piece::Plate(poly("board", &[[450.0, 0.0], [850.0, 0.0], [1890.0, 1040.0], [1890.0, 1080.0], [0.0, 1080.0], [0.0, 450.0]], [12, 31, 91, 255])));
    a.under.push(Piece::Plg { name: "Equip", pos: [691.0, 937.0], scale: 1.0, angle: 0.0, tint: [0, 0, 0, 77] });
}

fn equip_list(state: &CampState, a: &mut Art) {
    let l = Listing::of(state);
    // What is in use now, in the black bar the game shows the worn weapon in.
    let (now, value) = match (state.snapshot(), state.tab()) {
        (CampSnapshot::Equip(s), 0) => match &s.audio {
            Ok(k) => (k.sink_name.clone(), if k.muted { "Muted".into() } else { format!("{}%", k.volume_pct) }),
            Err(_) => ("No sound".into(), String::new()),
        },
        (CampSnapshot::Equip(s), 1) => (
            match state.chosen_screen() {
                Some(c) => c.mode.map_or(c.label.clone(), |m| format!("{}, {}x{}, {}", c.label, m.width, m.height, m.rate_label())),
                None => s.display.as_ref().ok().and_then(|d| d.outputs.first().cloned()).unwrap_or_else(|| "Screen".into()),
            },
            match (state.trial(), state.chosen_screen()) {
                (Some(n), _) => format!("Keep? {n} s"),
                (_, Some(c)) => c.percent().map(|p| format!("{p}%")).unwrap_or_default(),
                _ => s.display.as_ref().ok().and_then(|d| d.brightness_pct).map(|p| format!("{p}%")).unwrap_or_default(),
            },
        ),
        (CampSnapshot::Equip(s), _) => s.bluetooth.iter().find(|b| b.connected).map(|b| (b.name.clone(), "Connected".into())).unwrap_or(("Nothing connected".into(), String::new())),
        _ => Default::default(),
    };
    a.shapes.push(poly("worn", &[[0.0, 206.0], [1130.0, 206.0], [1110.0, 292.0], [0.0, 292.0]], BLACK));
    a.text("worn_label", "Now", [160.0, 206.0, 100.0, 86.0], 27.0, MUTED);
    a.text("worn", now, [290.0, 206.0, 540.0, 86.0], 34.0, WHITE);
    a.text("worn_value_right", value, [820.0, 206.0, 250.0, 86.0], 38.0, WHITE);
    tab_strip(a, state);

    if l.rows.is_empty() {
        empty(a, l.empty, layout::row_rect(CampScreenKind::Equip, 0));
    }
    for (slot, sel, r) in l.visible() {
        let b = layout::row_rect(CampScreenKind::Equip, slot);
        if sel {
            a.focus([0.0, b[1] - 6.0, b[2], b[3] + 12.0], -8.0);
        }
        a.item_icon(r.icon, [215.0, b[1] + 27.0], 0.83);
        if r.tag == "E" {
            a.sprite(sprite::WORN, [215.0, b[1] + 27.0], 0.83, WHITE);
        }
        left_text(a, r.left.clone(), [292.0, b[1], 560.0, b[3]], 33.0, if sel { BLACK } else { CYAN }, sel);
        let pct = r.right.strip_suffix('%').and_then(|p| p.parse::<f32>().ok());
        if let Some(p) = pct {
            a.shapes.push(slab("level_track", [872.0, b[1] + 38.0, 150.0, 6.0], -2.0, if sel { [190, 198, 214, 255] } else { [4, 14, 52, 255] }));
            a.shapes.push(slab("level", [872.0, b[1] + 38.0, 150.0 * (p / 100.0).clamp(0.0, 1.0), 6.0], -2.0, if sel { EDGE_RED } else { CYAN }));
        }
        a.text("camp_row_value_right", &r.right, [860.0, b[1], 270.0, b[3]], 31.0, if sel { BLACK } else if r.active { WHITE } else { CYAN });
    }
    a.scrollbar([60.0, 356.0, 14.0, 330.0], 0.0, l.first, l.shown, l.rows.len());
    a.info(l.info(), [196.0, 826.0], 480.0, 3, CYAN);
    let keys: &[(&str, &str)] = match state.tab() {
        0 if state.has_detail(state.selected()) => &[("Tab", "Page"), ("\u{2190} \u{2192}", "Volume"), ("Space", "Mute"), ("I", "Info"), ("Enter", "Choose"), ("Esc", "Back")],
        0 => &[("Tab", "Page"), ("\u{2190} \u{2192}", "Volume"), ("Space", "Mute"), ("Esc", "Back")],
        1 if state.trial().is_some() => &[("Enter", "Keep"), ("Esc", "Go back")],
        1 => match state.display_rows().get(state.selected()) {
            Some(DisplayRow::Rate | DisplayRow::Size | DisplayRow::Scale) => &[("Tab", "Page"), ("\u{2190} \u{2192}", "Adjust"), ("I", "Info"), ("Enter", "Try"), ("Esc", "Back")],
            Some(DisplayRow::Night) => &[("Tab", "Page"), ("I", "Info"), ("Enter", "Switch"), ("Esc", "Back")],
            _ => &[("Tab", "Page"), ("\u{2190} \u{2192}", "Adjust"), ("I", "Info"), ("Esc", "Back")],
        },
        _ => {
            let rows = state.bluetooth_rows();
            let does = match rows.get(state.selected()) {
                Some(d) if d.connected => "Disconnect",
                Some(d) if d.paired => "Connect",
                Some(_) => "Pair",
                None => "Search",
            };
            let info = state.has_detail(state.selected());
            let all = [("Tab", "Page"), ("I", "Info"), ("Enter", does), ("Esc", "Back")];
            a.guide("What will you equip?", &all.into_iter().filter(|k| info || k.0 != "I").collect::<Vec<_>>());
            return;
        }
    };
    a.guide(if state.trial().is_some() { "Do you want to keep this picture?" } else { "What will you equip?" }, keys);
}

fn persona(state: &CampState, a: &mut Art) {
    let l = Listing::of(state);
    a.under.push(Piece::Plate(poly("header", &[[0.0, 0.0], [1330.0, 0.0], [0.0, 304.0]], WHITE)));
    a.under.push(Piece::Plg { name: "PersonaList_PERSONA", pos: [545.0, 214.0], scale: 1.6, angle: 0.0, tint: TITLE_GREY });
    tab_strip(a, state);
    if l.rows.is_empty() {
        empty(a, l.empty, layout::row_rect(CampScreenKind::Persona, 0));
    }
    for (slot, sel, r) in l.visible() {
        let b = layout::row_rect(CampScreenKind::Persona, slot);
        if sel {
            a.focus([0.0, b[1] - 3.0, b[0] + b[2], b[3] + 6.0], 0.0);
            a.sprites.push(SpriteAt { id: sprite::CARD, pos: [62.0, b[1] + b[3] / 2.0], pivot: None, scale: [0.62; 2], angle: -38.0, tint: [40, 178, 255, 255] });
        }
        let plate = [110.0, b[1] + 6.0, 236.0, b[3] - 12.0];
        a.shapes.push(pill("app", plate, 8.0, if sel { CARD_CYAN } else { [4, 8, 62, 235] }));
        let icon = if state.tab() == 0 { 44.0 } else { 0.0 };
        if icon > 0.0 {
            a.app_icon(&r.tag, r.tag.rsplit('.').next().unwrap_or(""), [plate[0] + 28.0, b[1] + b[3] / 2.0], if sel { INK } else { CARD_CYAN });
        }
        a.text("app_centre", r.tag.rsplit('.').find(|p| !p.trim().is_empty()).unwrap_or("window").trim(), [plate[0] + 10.0 + icon, plate[1], plate[2] - 20.0 - icon, plate[3]], 28.0, if sel { INK } else { CARD_CYAN });
        a.sprite(sprite::DOT, [376.0, b[1] + b[3] / 2.0], if r.active { 0.9 } else { 0.5 }, if r.active { [255, 77, 148, 255] } else if sel { BLACK } else { CYAN });
        // The programs of a workspace stand at the end of its row.
        let mut room = b[0] + b[2] - 420.0;
        if let (CampSnapshot::Persona(p), 1, Some(i)) = (state.snapshot(), state.tab(), (l.first + slot).checked_sub(1)) {
            let mut here: Vec<_> = p.workspaces.get(i).map(|ws| p.windows.iter().filter(|w| w.workspace_id == Some(ws.id)).collect()).unwrap_or_default();
            // In the order they stand in on the map.
            here.sort_by_key(|w| w.place.unwrap_or((u16::MAX, 0)));
            here.truncate(ROW_ICONS);
            for (k, w) in here.iter().rev().enumerate() {
                a.app_icon(&w.app_id, w.app_id.rsplit('.').next().unwrap_or(""), [b[0] + b[2] - 44.0 - 46.0 * k as f32, b[1] + b[3] / 2.0], if sel { INK } else { CARD_CYAN });
            }
            room -= 46.0 * here.len() as f32 + 12.0;
        }
        left_text(a, r.left.clone(), [400.0, b[1], room, b[3]], 33.0, if sel { BLACK } else { CYAN }, sel);
    }
    if let CampSnapshot::Persona(s) = state.snapshot() {
        let (window, workspace) = match (state.tab(), l.selected) {
            (0, i) => (s.windows.get(i).map(|w| w.id), s.windows.get(i).and_then(|w| w.workspace_id)),
            (_, 0) => (None, None),
            (_, i) => (None, s.workspaces.get(i - 1).map(|w| w.id)),
        };
        workspace_map(a, s, window, workspace);
    }
    a.scrollbar([28.0, 318.0, 14.0, 336.0], 0.0, l.first, l.shown, l.rows.len());
    let keys: &[(&str, &str)] = if state.has_detail(l.selected) {
        &[("Tab", "Page"), ("Enter", "Go there"), ("Space", "Look closer"), ("Esc", "Back")]
    } else {
        &[("Tab", "Page"), ("Enter", "Go there"), ("Esc", "Back")]
    };
    a.guide(if state.tab() == 0 { "Which window do you want to go to?" } else { "Which workspace do you want to go to?" }, keys);
}

/// Programs shown in the row of a workspace.
const ROW_ICONS: usize = 4;

/// Below the list: the workspace of the chosen row at a size where its windows can be told apart, and those around it.
// Left of the words of the Persona.
const MAP: [f32; 4] = [110.0, 704.0, 446.0, 226.0];
const MAP_SMALL: [f32; 4] = [574.0, 704.0, 252.0, 70.0];
const MAP_SMALL_ROWS: usize = 3;

fn workspace_map(a: &mut Art, s: &PersonaSnapshot, window: Option<u64>, workspace: Option<u64>) {
    let focus = s.workspaces.iter().position(|w| Some(w.id) == workspace || (workspace.is_none() && w.is_focused)).unwrap_or(0);
    let Some(chosen) = s.workspaces.get(focus) else { return };
    workspace_box(a, s, chosen, window, MAP, true);
    let others = s.workspaces.len() - 1;
    let first = focus.saturating_sub(1).min(others.saturating_sub(MAP_SMALL_ROWS));
    for (i, ws) in s.workspaces.iter().filter(|w| w.id != chosen.id).skip(first).take(MAP_SMALL_ROWS).enumerate() {
        let [x, y, w, h] = MAP_SMALL;
        workspace_box(a, s, ws, None, [x, y + (h + 8.0) * i as f32, w, h], false);
    }
}

/// One workspace as niri lays it out: columns side by side, windows of a column below each other. The chosen window is
/// white.
fn workspace_box(a: &mut Art, s: &PersonaSnapshot, ws: &p3r_actions::camp::NiriWorkspace, window: Option<u64>, [x0, y0, width, height]: [f32; 4], large: bool) {
    let (head, pad) = if large { (40.0, 8.0) } else { (26.0, 4.0) };
    let name = ws.name.clone().unwrap_or_else(|| "Workspace".into());
    a.shapes.push(slab("map_floor", [x0, y0, width, height], 12.0, [4, 8, 62, if large { 235 } else { 200 }]));
    a.text("map_name", format!("{} {name}", ws.idx), [x0 + 18.0, y0, width * 0.6, head], if large { 27.0 } else { 20.0 }, if large { WHITE } else { CARD_CYAN });
    if large {
        if let Some(o) = &ws.output {
            a.text("camp_row_value_right", o, [x0 + width * 0.6, y0, width * 0.4 - 18.0, head], 22.0, CARD_CYAN);
        }
    }
    // Column number, then the windows in it from top to bottom. Floating ones stand at the end, each on its own.
    let mut columns: std::collections::BTreeMap<(u32, u64), Vec<&NiriWindow>> = Default::default();
    for w in s.windows.iter().filter(|w| w.workspace_id == Some(ws.id)) {
        columns.entry(w.place.map_or((u32::MAX, w.id), |p| (p.0 as u32, 0))).or_default().push(w);
    }
    if columns.is_empty() {
        a.text("map_empty_centre", "Empty", [x0, y0 + head, width, height - head], if large { 27.0 } else { 20.0 }, [96, 130, 200, 255]);
    }
    let wide = |ws: &[&NiriWindow]| ws.iter().map(|w| w.size.0).max().unwrap_or(0).max(320) as f32;
    let total: f32 = columns.values().map(|c| wide(c)).sum();
    let gaps = pad * (columns.len() as f32 + 1.0) + 12.0;
    // A full-width window takes the half of the band, so that a lonely one does not look like many.
    let k = ((width - gaps).max(10.0) / total.max(1.0)).min(width * 0.5 / 1920.0);
    let room = height - head - pad;
    let mut x = x0 + pad;
    for column in columns.values_mut() {
        column.sort_by_key(|w| w.place.map_or(0, |p| p.1));
        let w = wide(column) * k;
        let h = (room - pad * (column.len() as f32 - 1.0)).max(4.0) / column.len() as f32;
        for (j, win) in column.iter().enumerate() {
            let y = y0 + head + (h + pad) * j as f32;
            let sel = Some(win.id) == window;
            if sel {
                a.shapes.push(slab("map_edge", [x, y - 4.0, w, h], 6.0, EDGE_RED));
            }
            a.shapes.push(slab("map_window", [x, y, w, h], 6.0, if sel { WHITE } else if large { CARD_CYAN } else { [38, 120, 214, 255] }));
            if w >= 46.0 && h >= 38.0 {
                // With room for it, the title stands under the picture.
                let titled = large && w >= 130.0 && h >= 96.0;
                a.app_icon(&win.app_id, win.app_id.rsplit('.').next().unwrap_or(""), [x + w / 2.0 + 3.0, y + h / 2.0 - if titled { 16.0 } else { 0.0 }], INK);
                if titled {
                    a.text("map_title_centre", &win.title, [x + 12.0, y + h / 2.0 + 14.0, w - 24.0, 30.0], 21.0, INK);
                }
            }
        }
        x += w + pad;
    }
}

fn quest(state: &CampState, a: &mut Art) {
    let l = Listing::of(state);
        a.under.push(Piece::Plate(poly("header", &[[0.0, 130.0], [560.0, 0.0], [860.0, 0.0], [770.0, 100.0], [0.0, 190.0]], WHITE)));
    a.under.push(Piece::Plg { name: "QUEST", pos: [330.0, 100.0], scale: 0.95, angle: -10.0, tint: TITLE_GREY });
    // The board lies over his sleeve, which shows through it faintly; his face and hands are to the right of it.
    a.shapes.push(poly("board_edge", &[[-10.0, 185.0], [-10.0, 200.0], [115.0, 1090.0], [98.0, 1090.0]], WHITE));
    a.shapes.push(poly("board_edge", &[[1218.0, -10.0], [1230.0, -10.0], [1464.0, 1090.0], [1452.0, 1090.0]], WHITE));
    a.shapes.push(poly("board", &[[-10.0, 200.0], [1218.0, -10.0], [1452.0, 1090.0], [115.0, 1090.0]], [8, 7, 74, 218]));
    a.shapes.push(poly("board_light", &[[-10.0, 200.0], [60.0, 188.0], [240.0, 1090.0], [115.0, 1090.0]], [60, 64, 170, 110]));
    quest_art::lattice(a);
    tab_strip(a, state);
    let seen = layers(state.kind(), state.detail());
    if seen.detail {
        quest_art::page(state, a);
    }
    if seen.list > 0.0 {
        let mark = a.mark();
        quest_list(state, a, &l);
        a.carry(mark, [-60.0 * (1.0 - seen.list), 0.0], seen.list);
    }
    if state.detail().is_open() {
        quest_art::keys(state, a);
        return;
    }
    let keys: &[(&str, &str)] = match state.tab() {
        0 if state.asks_to_remove() => &[("Del", "Remove"), ("Esc", "Keep")],
        0 if !l.rows.is_empty() => &[("Tab", "Page"), ("I", "Info"), ("Enter", "Done"), ("Del", "Remove"), ("Esc", "Back")],
        0 => &[("Tab", "Page"), ("Esc", "Back")],
        1 if l.rows.is_empty() => &[("Tab", "Page"), ("R", "Refresh"), ("Esc", "Back")],
        1 if state.quest_acts().is_empty() => &[("Tab", "Page"), ("I", "Info"), ("Esc", "Back")],
        1 => &[("Tab", "Page"), ("I", "Info"), ("Enter", "Restart"), ("Esc", "Back")],
        _ => &[("Tab", "Page"), ("R", "Refresh"), ("Esc", "Back")],
    };
    let question = ["What is there to do?", "Which service do you want to restart?", "What is installed?"][state.tab().min(2)];
    a.guide(if state.asks_to_remove() { "Remove this task for good?" } else { question }, keys);
}

fn quest_list(state: &CampState, a: &mut Art, l: &Listing) {
    a.sprite(sprite::COL_NO, [130.0, 193.0], 1.0, MUTED);
    a.sprite(if state.tab() == 0 { sprite::COL_QUEST } else { sprite::COL_NAME }, [470.0, 193.0], 1.0, MUTED);
    if state.tab() < 2 {
        a.sprite(sprite::COL_STATUS, [1146.0, 193.0], 1.0, MUTED);
    }
    if l.rows.is_empty() {
        empty(a, l.empty, layout::row_rect(CampScreenKind::Quest, 0));
    }
    // While the page opens or closes, the chosen row is its bar.
    let taken = layers(state.kind(), state.detail()).detail;
    for (slot, sel, r) in l.visible().filter(|v| !(v.1 && taken)) {
        let b = layout::row_rect(CampScreenKind::Quest, slot);
        if sel {
            a.focus(b, 0.0);
        }
        let c = if sel { BLACK } else if r.active || matches!(r.tag.as_str(), "Running" | "Finished") { [117, 205, 247, 255] } else { MUTED };
        a.digits(l.first + slot + 1, 172.0, b[1] + 12.0, 1.0, c);
        left_text(a, r.left.clone(), [218.0, b[1], if r.right.is_empty() { 800.0 } else { 520.0 }, b[3]], 33.0, c, sel);
        a.text("camp_row_value_right", &r.right, [730.0, b[1], 510.0, b[3]], 32.0, c);
        if !r.tag.is_empty() {
            let c = if r.tag == "Failed" { [255, 60, 90, 255] } else { c };
            quest_art::status(a, &r.tag, [1146.0, b[1] + b[3] / 2.0], 0.9, c);
        }
    }
    // The rest of the form stays ruled, as the game shows its unknown requests.
    if state.tab() == 0 {
        for slot in l.shown.max(1)..layout::visible_rows(CampScreenKind::Quest) {
            let b = layout::row_rect(CampScreenKind::Quest, slot);
            a.digits(slot + 1, 172.0, b[1] + 12.0, 1.0, [150, 154, 167, 90]);
            for k in 0..9 {
                a.shapes.push(slab("quest_blank", [222.0 + 30.0 * k as f32, b[1] + 32.0, 20.0, 3.0], 0.0, [150, 154, 167, 90]));
            }
            a.sprite(sprite::BOX, [1146.0, b[1] + b[3] / 2.0], 0.9, [150, 154, 167, 70]);
        }
    }
    a.scrollbar([38.0, 330.0, 13.0, 330.0], 0.0, l.first, l.shown, l.rows.len());
    let head = [35, 206, 248, 255];
    if state.tab() == 0 && !l.info().is_empty() {
        // The game's heading and its dot, with the lines beside it.
        a.sprite_at(sprite::TASK, [226.0, 690.0], 0.92, head);
        a.sprite(sprite::DOT, [267.0, 779.0], 0.8, head);
        for (i, line) in wrap(l.info(), 29.0, 860.0, 2).into_iter().enumerate() {
            a.text("camp_info", line, [296.0, 758.0 + 42.0 * i as f32, 900.0, 42.0], 29.0, WHITE);
        }
    } else {
        a.info(l.info(), [218.0, 712.0], 860.0, 2, head);
    }
    if let CampSnapshot::Quest(s) = state.snapshot() {
        quest_summary(a, s, state.tab() == 0);
    }
}

/// One dot for each task on a line, like the trail under "Last Sighted" in the game, and what the other pages hold.
fn quest_summary(a: &mut Art, s: &QuestSnapshot, trail: bool) {
    const HEAD: Rgba = [35, 206, 248, 255];
    // The trail is about the tasks, and stands only with them.
    if trail {
        let done = s.tasks.iter().filter(|t| t.done).count();
        let y = 872.0;
        a.text("quest_done", format!("{done} of {} done", s.tasks.len()), [218.0, y - 24.0, 240.0, 48.0], 32.0, HEAD);
        let n = s.tasks.len().clamp(1, 20);
        let step = (560.0 / n as f32).min(90.0);
        a.shapes.push(slab("quest_line", [480.0, y - 1.5, step * (n as f32 - 1.0), 3.0], 0.0, [120, 130, 190, 255]));
        for (i, t) in s.tasks.iter().take(20).enumerate() {
            let at = [480.0 + step * i as f32, y];
            a.sprite(sprite::DOT, at, if t.done { 1.7 } else { 1.0 }, if t.done { CYAN } else { MUTED });
        }
    }
    let failed = s.services.iter().filter(|u| u.state == "failed").count();
    let running = s.services.iter().filter(|u| u.state == "active").count();
    let facts = [
        ("Services", if failed > 0 { format!("{running} running, {failed} failed") } else { format!("{running} running") }, failed > 0),
        ("Packages", s.package_count.map_or_else(|| "n/a".into(), |n| n.to_string()), false),
        ("Upgraded", s.last_upgrade.as_deref().and_then(|d| d.split(' ').next()).unwrap_or("n/a").to_string(), false),
    ];
    for (i, (name, value, bad)) in facts.into_iter().enumerate() {
        let x = 218.0 + 330.0 * i as f32;
        a.shapes.push(slab("quest_fact", [x, 930.0, 300.0, 4.0], 0.0, if bad { [255, 60, 90, 255] } else { [60, 64, 170, 255] }));
        a.text("quest_fact_name", name, [x, 940.0, 300.0, 32.0], 24.0, MUTED);
        a.text("quest_fact_value", value, [x, 972.0, 300.0, 44.0], 32.0, if bad { [255, 120, 140, 255] } else { WHITE });
    }
}

fn commu(state: &CampState, a: &mut Art) {
    let l = Listing::of(state);
    a.under.push(Piece::Plate(poly("wedge_left", &[[762.0, 385.0], [572.0, 1080.0], [0.0, 1080.0], [0.0, 1056.0]], WHITE)));
    a.under.push(Piece::Plate(poly("wedge_right", &[[1162.0, 0.0], [1920.0, 0.0], [1920.0, 478.0], [1245.0, 1071.0], [1145.0, 750.0]], WHITE)));
    a.under.push(Piece::Sprite(SpriteAt { id: sprite::SOCIAL_LINK, pos: [1600.0, 640.0], pivot: None, scale: [1.05, 1.25], angle: -41.3, tint: TITLE_GREY }));
    tab_strip(a, state);
    a.sprite_at(sprite::LIST, [62.0, 166.0], 0.9, WHITE);
    // What goes on right now, always in the same place.
    let (now, failed) = state.link_line();
    a.shapes.push(slab("link_now", [306.0, 178.0, 700.0, 56.0], 10.0, BLACK));
    a.shapes.push(slab("link_now_edge", [296.0, 178.0, 10.0, 56.0], 10.0, if failed { EDGE_RED } else { CYAN }));
    a.text("link_now", now, [336.0, 178.0, 650.0, 56.0], 30.0, WHITE);
    if l.rows.is_empty() {
        empty(a, l.empty, layout::row_rect(CampScreenKind::Commu, 0));
    }
    for (slot, sel, r) in l.visible() {
        let [x, y, w, h] = layout::row_rect(CampScreenKind::Commu, slot);
        // After the second layer they come back one after another.
        let back = if state.detail().moved() == Move::Close { ramp(state.detail().frame(), 1.0 + 3.0 * slot as f32, 4.0) } else { 1.0 };
        let mark = a.mark();
        if sel {
            a.shapes.push(slab("focus_edge", [x + 13.0, y - 5.0, w, h], 23.0, EDGE_RED));
        }
        a.shapes.push(slab(if sel { "focus" } else { "card" }, [x, y, w, h], 23.0, if sel { WHITE } else { CARD_NAVY }));
        a.shapes.push(slab("card_bar", [x + 36.0, y + 82.0, 530.0, 46.0], 0.0, if sel { BLACK } else { CARD_CYAN }));
        let c = if sel { BLACK } else { CARD_CYAN };
        let on_card = if sel { WHITE } else { CARD_CYAN };
        a.sprite(sprite::CARD_EDGE, [x + 52.0, y + 46.0], 1.0, on_card);
        a.sprite(sprite::CARD, [x + 52.0, y + 46.0], 1.0, if sel { BLACK } else { CARD_NAVY });
        a.sprite(sprite::ARCANA0 + arcana_of(l.first + slot), [x + 52.0, y + 47.0], 1.0, on_card);
        left_text(a, r.left.clone(), [x + 104.0, y + 12.0, 270.0, 64.0], 38.0, c, sel);
        a.text("card_sub_centre", &r.right, [x + 46.0, y + 82.0, 510.0, 46.0], 29.0, if sel { WHITE } else { INK });
        match r.tag.parse::<usize>() {
            Ok(n) => {
                a.text("card_unit_right", "Signal", [x + 370.0, y + 40.0, 96.0, 36.0], 23.0, c);
                a.sprite(sprite::RANK1 + n - 1, [x + 522.0, y + 45.0], 0.44, c);
            }
            Err(_) => a.text("card_unit_right", &r.tag, [x + 420.0, y + 14.0, 136.0, 62.0], 42.0, c),
        }
        a.carry(mark, [-60.0 * (1.0 - up2(back)), 0.0], back);
    }
    a.scrollbar([20.0, 420.0, 16.0, 380.0], 30.0, l.first, l.shown, l.rows.len());
    a.guide("Who do you want to connect with?", &state.link_keys());
}

/// The four phases fall on the day whose noon is nearest to them: name, sprite, tint on the calendar.
fn phase_on(date: CalendarDate) -> Option<(&'static str, usize, Rgba)> {
    let age = moon_phase_for(date).age_days;
    let near = |x: f32| { let e = (age - x).abs(); e.min(29.53059 - e) <= 0.5 };
    [
        (0.0, "New moon", sprite::MOON_NEW, [214, 178, 40, 235]),
        (7.38265, "First quarter", sprite::MOON_FIRST, [224, 240, 255, 84]),
        (14.76529, "Full moon", sprite::MOON_FULL, [196, 150, 40, 245]),
        (22.14794, "Last quarter", sprite::MOON_LAST, [224, 240, 255, 84]),
    ]
    .into_iter()
    .find(|p| near(p.0))
    .map(|p| (p.1, p.2, p.3))
}

/// Where the game offers its two part-time jobs: the next two notes, or else the next phases of the moon.
fn coming_up(a: &mut Art, cal: &CalendarSnapshot) {
    const W: f32 = 540.0;
    let today = cal.today.ymd_string();
    let mut notes: Vec<_> = cal.notes.iter().filter(|n| n.date > today && !n.done).collect();
    notes.sort_by(|a, b| (&a.date, &a.time).cmp(&(&b.date, &b.time)));
    // Of a series only the next one.
    let mut seen = std::collections::HashSet::new();
    notes.retain(|n| seen.insert(n.title.as_str()));
    let days = (1..=45).map(|k| (k, shift_days(cal.today, k)));
    let when = |k: i32, d: CalendarDate| format!("{}/{}, {}", d.month, d.day, if k == 1 { "tomorrow".into() } else { format!("in {k} days") });
    // Days from today, for the order of the two.
    let mut cards: Vec<(i32, String, String, Option<usize>)> = notes
        .iter()
        .take(2)
        .map(|n| {
            let (k, at) = days.clone().find(|(_, d)| d.ymd_string() == n.date).map_or_else(|| (i32::MAX, n.date.clone()), |(k, d)| (k, if n.time.is_empty() { when(k, d) } else { format!("{} at {}", when(k, d), n.time) }));
            (k, n.title.clone(), at, None)
        })
        .collect();
    cards.extend(days.filter_map(|(k, d)| phase_on(d).map(|(name, id, _)| (k, name.to_string(), when(k, d), Some(id)))).take(2 - cards.len()));
    cards.sort_by_key(|c| c.0);
    for (i, (_, title, when, moon)) in cards.into_iter().enumerate() {
        let (x, y) = (1400.0, 292.0 + 122.0 * i as f32);
        a.shapes.push(slab("card_shadow", [x - 8.0, y + 10.0, W, 106.0], 0.0, [178, 186, 204, 255]));
        a.shapes.push(slab("coming_card", [x, y, W, 106.0], 0.0, if i == 0 { [10, 34, 92, 255] } else { [18, 78, 158, 255] }));
        a.shapes.push(slab("card_wedge", [x, y, 92.0, 106.0], 34.0, if i == 0 { [36, 66, 140, 255] } else { [44, 116, 200, 255] }));
        match moon {
            Some(id) => a.sprite(id, [x + 62.0, y + 53.0], 0.95, [255, 244, 200, 255]),
            None => a.sprite(sprite::TRIANGLE, [x + 60.0, y + 53.0], 0.9, [255, 60, 235, 255]),
        }
        a.text("coming_title", title, [x + 142.0, y + 8.0, 370.0, 48.0], 34.0, WHITE);
        let tag = if when.contains(" at ") { 310.0 } else { 212.0 };
        a.shapes.push(pill("coming_tag", [x + 142.0, y + 62.0, tag, 32.0], 6.0, WHITE));
        a.text("coming_when_centre", when, [x + 148.0, y + 62.0, tag - 12.0, 32.0], 22.0, INK);
    }
}

fn calendar(state: &CampState, cal: &CalendarSnapshot, a: &mut Art, plg: &Plg) -> Result<(), SceneError> {
    const NAVY: Rgba = [0, 0, 56, 255];
    const RED: Rgba = [242, 24, 54, 255];
    const SAT: Rgba = [43, 255, 248, 255];
    let (year, month, day) = (state.cal_view_year(), state.cal_view_month(), state.cal_selected_day());
    let sel = CalendarDate { year, month, day };

    // The water shows through a disc; the page outside it is white with a yellow corner.
    a.under.push(Piece::Shape(ring("page", [442.0, 193.0], 910.0, 2600.0, WHITE)));
    a.under.push(Piece::Shape(poly("corner", &[[1207.0, 0.0], [1920.0, 0.0], [1920.0, 270.0], [1700.0, 270.0]], [255, 236, 66, 255])));

    a.under.push(Piece::Shape(plg_shape(plg, &format!("CALENDAR{}", month.clamp(1, 12)), [616.0, 169.0], 1.0, 0.0, NAVY)?));
    a.sprite_at(sprite::CALENDAR, [-12.0, 12.0], 1.0, WHITE);
    for (i, c) in year.to_string().chars().enumerate() {
        a.shapes.push(plg_shape(plg, &format!("Top_Num_{c}"), [420.0 + 38.0 * i as f32, 92.0], 0.072, -90.0, WHITE)?);
    }
    let before = if month == 1 { 12 } else { month - 1 };
    let after = if month == 12 { 1 } else { month + 1 };
    a.sprite(sprite::MONTH1 + before as usize - 1, [125.0, 229.0], 0.9, NAVY);
    a.sprite(sprite::MONTH1 + after as usize - 1, [1048.0, 229.0], 0.9, NAVY);
    a.chevrons([238.0, 229.0], [930.0, 229.0], 0.75);

    for col in 0..7usize {
        let x = layout::day_rect(2026, 6, 1 + col as u8); // June 2026 starts on a Monday
        let c = match col { 5 => SAT, 6 => RED, _ => WHITE };
        a.sprite(sprite::SUNDAY + (col + 1) % 7, [x[0] + x[2] / 2.0, 314.0], 1.0, c);
    }
    let today = (cal.today.year, cal.today.month, cal.today.day);
    for d in 1..=days_in_month(year, month) {
        let r = layout::day_rect(year, month, d);
        let (cx, cy) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let past = (year, month, d) < today;
        if let Some((_, id, tint)) = phase_on(CalendarDate { year, month, day: d }) {
            a.sprite(id, [cx, cy], 0.92, if past && id == sprite::MOON_FULL { [217, 235, 250, 80] } else { tint });
        }
        if d == day {
            a.sprite(sprite::TRIANGLE, [cx - 6.0, cy - 2.0], 1.0, [255, 60, 235, 255]);
        }
        let col = p3r_actions::camp::weekday_mon0(CalendarDate { year, month, day: d });
        let mut c = match col { 5 => SAT, 6 => RED, _ => WHITE };
        if past {
            c[3] = 150;
        }
        if d == day {
            c = INK;
        }
        a.sprite(sprite::DAY1 + d as usize - 1, [cx, cy], 1.0, c);
        if (year, month, d) == today {
            a.sprite(sprite::TODAY, [cx, cy - 40.0], 0.9, WHITE);
        }
        let key = CalendarDate { year, month, day: d }.ymd_string();
        if cal.notes.iter().any(|n| n.date == key) {
            a.sprite(sprite::NOTE_DOT, [cx, cy + 36.0], 1.0, WHITE);
        }
    }

    // The game counts part-time jobs here; this desktop counts down to the full moon.
    let moon = moon_phase_for(sel);
    a.text("cal_moon_right", if moon.days_to_full_moon == 0 { "Full moon" } else { "Full moon in" }, [1370.0, 60.0, 250.0, 50.0], 32.0, NAVY);
    let left = moon.days_to_full_moon.to_string();
    if moon.days_to_full_moon == 0 {
        a.text("cal_moon", "tonight", [1634.0, 60.0, 220.0, 50.0], 32.0, NAVY);
    } else {
        for (i, c) in left.chars().enumerate() {
            a.shapes.push(plg_shape(plg, &format!("Top_Num_{c}"), [1642.0 + 94.0 * i as f32, 24.0], 0.40, -90.0, NAVY)?);
        }
        a.text("cal_moon", if left == "1" { "day" } else { "days" }, [1642.0 + 94.0 * left.len() as f32 + 12.0, 130.0, 74.0, 44.0], 29.0, NAVY);
    }

    coming_up(a, cal);

    const DOW: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
    a.shapes.push(slab("date_tag", [1200.0, 589.0, 262.0, 48.0], 0.0, CARD_CYAN));
    a.text("cal_agenda_date_centre", format!("{month}/{day} ({})", DOW[p3r_actions::camp::weekday_mon0(sel) as usize]), [1200.0, 589.0, 262.0, 48.0], 32.0, NAVY);
    let name: String = moon.name.chars().take(1).chain(moon.name.to_lowercase().chars().skip(1)).collect();
    a.text("cal_moon_name", name, [1484.0, 589.0, 380.0, 48.0], 28.0, [92, 100, 124, 255]);
    let synced = match (state.busy(), &cal.synced) {
        (Some(super::camp::CampCommand::SyncCalendar { .. }), _) => "Asking Google Calendar…".to_string(),
        (_, Some(t)) => format!("Google Calendar, {t}"),
        _ => String::new(),
    };
    if !synced.is_empty() {
        a.text("cal_synced", synced, [1285.0, 636.0, 560.0, 30.0], 20.0, [128, 132, 142, 255]);
    }
    let notes = state.cal_entries();
    if notes.is_empty() {
        a.sprite(sprite::DOT, [1262.0, 693.0], 0.8, [178, 178, 178, 255]);
        a.text("cal_agenda_empty", "Nothing in particular", [1285.0, 669.0, 560.0, 48.0], 31.0, [128, 132, 142, 255]);
    }
    // Each entry with its lines and height; the chosen one also tells its place and description.
    const TOP: f32 = 672.0;
    const BOTTOM: f32 = 912.0;
    let blocks: Vec<_> = notes.iter().enumerate().map(|(i, n)| {
        let on = state.cal_line() == Some(i);
        let more = [n.detail.as_str(), n.category.as_str()].into_iter().find(|t| !t.is_empty()).filter(|_| on);
        let lines = wrap(&n.title, 29.0, if n.time.is_empty() { 540.0 } else { 450.0 }, if on { 2 } else { 1 });
        let h = 38.0 * lines.len() as f32 + if more.is_some() { 30.0 } else { 0.0 } + 10.0;
        (*n, on, lines, more, h)
    }).collect();
    let mut from = state.cal_line().unwrap_or(0).min(blocks.len().saturating_sub(1));
    let mut used: f32 = blocks.get(from).map_or(0.0, |b| b.4);
    while from > 0 && used + blocks[from - 1].4 <= BOTTOM - TOP {
        from -= 1;
        used += blocks[from].4;
    }
    let mut y = TOP;
    let mut shown = from;
    for (n, on, lines, more, h) in blocks.iter().skip(from) {
        if y + h > BOTTOM {
            break;
        }
        if *on {
            a.shapes.push(slab("agenda_cursor", [1232.0, y - 4.0, 660.0, h - 2.0], 0.0, NAVY));
            a.shapes.push(slab("agenda_edge", [1232.0, y - 8.0, 660.0, 4.0], 0.0, RED));
        }
        let ink = if n.done { [140, 146, 160, 255] } else if *on { WHITE } else { INK };
        let mark: Rgba = [255, 60, 235, 255];
        if n.task.is_some() {
            // A box to tick.
            a.shapes.push(slab("task_box", [1250.0, y + 7.0, 24.0, 24.0], 0.0, ink));
            a.shapes.push(slab("task_open", [1253.0, y + 10.0, 18.0, 18.0], 0.0, if *on { NAVY } else { WHITE }));
            if n.done {
                a.shapes.push(slab("task_done", [1256.0, y + 13.0, 12.0, 12.0], 0.0, mark));
            }
        } else {
            a.sprite(sprite::DOT, [1262.0, y + 19.0], 0.8, mark);
        }
        let x = if n.time.is_empty() { 1290.0 } else { 1380.0 };
        if !n.time.is_empty() {
            a.text("cal_agenda_time", &n.time, [1290.0, y, 90.0, 38.0], 27.0, if *on { [120, 232, 255, 255] } else { [20, 84, 196, 255] });
        }
        for line in lines {
            a.text("cal_agenda_item", line.clone(), [x, y, 1880.0 - x, 38.0], 29.0, ink);
            y += 38.0;
        }
        if let Some(t) = more {
            a.text("cal_agenda_kind", *t, [x, y - 2.0, 1880.0 - x, 30.0], 21.0, [170, 190, 224, 255]);
            y += 30.0;
        }
        y += 10.0;
        shown += 1;
    }
    if shown < notes.len() {
        a.text("cal_agenda_more", format!("{} more", notes.len() - shown), [1700.0, 636.0, 180.0, 30.0], 20.0, [92, 100, 124, 255]);
    }
    if let Some(l) = state.cal_line() {
        let task = notes.get(l).filter(|n| n.task.is_some());
        let tick = task.map(|n| ("Enter", if n.done { "Undo" } else { "Done" }));
        let keys: Vec<_> = tick.into_iter().chain([("Up Down", "Choose"), ("Esc", "Month")]).collect();
        a.guide(if task.is_some() { "Is this one done?" } else { "What is on this day?" }, &keys);
        return Ok(());
    }
    a.guide("Which day do you want to view?", &[("Enter", "Look"), ("Tab", "Month"), ("Home", "Today"), ("F5", "Sync"), ("Esc", "Back")]);
    Ok(())
}

pub(crate) fn scene(state: &CampState, plg: &Plg) -> Result<Art, SceneError> {
    let mut a = Art::default();
    match (state.kind(), state.snapshot()) {
        (CampScreenKind::Item, _) => item(state, &mut a),
        (CampScreenKind::Equip, _) => equip(state, &mut a),
        (CampScreenKind::Persona, CampSnapshot::Persona(s)) => {
            let l = layers(state.kind(), state.detail());
            if l.detail {
                crate::detail_art::window(state, s, &mut a);
            }
            if l.list > 0.0 {
                let mark = a.mark();
                persona(state, &mut a);
                a.carry(mark, [0.0, 0.0], l.list);
            }
        }
        (CampScreenKind::Quest, _) => quest(state, &mut a),
        (CampScreenKind::Commu, _) if layers(state.kind(), state.detail()).detail => crate::detail_art::link(state, &mut a, plg)?,
        (CampScreenKind::Commu, _) => commu(state, &mut a),
        (_, CampSnapshot::Status(s)) => crate::stats_art::status(state, s, &mut a, plg)?,
        (_, CampSnapshot::Calendar(c)) => calendar(state, c, &mut a, plg)?,
        _ => {}
    }
    Ok(a)
}
