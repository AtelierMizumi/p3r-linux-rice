//! The second layer of Quest: one task or service on the game's ruled form. The game has a page of its own for a request,
//! which the footage does not show. This one is put together from its parts: its drawn words, its ruled paper
//! (`QUESTREQUESTBGDecoration`, measured in `p3r-reload-menu/data/measurements/quest-layout.json`) and its butterflies.
use crate::art::*;
use crate::camp::{layout, CampCommand, CampSnapshot, CampState};
use crate::detail::Move;
use crate::stats_art::{ramp, up2};
use p3r_actions::camp::UserService;
use p3r_actions::peek::size_words;
use p3r_actions::program::span;
use p3r_actions::service::{carries_session, ServiceAct, ServiceFacts};

pub(crate) const BOARD: [[f32; 2]; 4] = [[-10.0, 200.0], [1218.0, -10.0], [1452.0, 1090.0], [115.0, 1090.0]];
const GRID: Rgba = [60, 64, 170, 105];
const HEAD: Rgba = [35, 206, 248, 255];
const DIM: Rgba = [150, 154, 190, 255];
const BAD: Rgba = [255, 120, 140, 255];
/// The bar with the name: the chosen row, grown.
const BAR: [f32; 4] = [74.0, 231.0, 1266.0, 104.0];
const TRAIL_Y: f32 = 935.0;
const TURNS: [[f32; 2]; 2] = [[236.0, TRAIL_Y], [1290.0, TRAIL_Y]];

/// The ruled paper of the game on the board.
pub(crate) fn lattice(a: &mut Art) {
    const O: [f32; 2] = [610.0, 493.0];
    const U: [f32; 2] = [432.0, -88.0];
    const V: [f32; 2] = [90.0, 435.0];
    let line = |from: [f32; 2], along: [f32; 2]| {
        let n = along[0].hypot(along[1]);
        let (sx, sy) = (-along[1] / n * 1.5, along[0] / n * 1.5);
        let (p, q) = ([from[0] - 4.0 * along[0], from[1] - 4.0 * along[1]], [from[0] + 4.0 * along[0], from[1] + 4.0 * along[1]]);
        clip(&[[p[0] - sx, p[1] - sy], [q[0] - sx, q[1] - sy], [q[0] + sx, q[1] + sy], [p[0] + sx, p[1] + sy]], &BOARD)
    };
    let at = |i: f32, k: f32| [O[0] + U[0] * i + V[0] * k, O[1] + U[1] * i + V[1] * k];
    let dot = |c: [f32; 2]| clip(&(0..12).map(|i| (i as f32 * 30.0).to_radians()).map(|t| [c[0] + 7.5 * t.cos(), c[1] + 7.5 * t.sin()]).collect::<Vec<_>>(), &BOARD);
    let mut all: Vec<Vec<[f32; 2]>> = [-1.0, 0.0, 1.0].into_iter().flat_map(|k| [line(at(0.0, k), U), line(at(k, 0.0), V)]).collect();
    all.extend([-1.0, 0.0, 1.0].into_iter().flat_map(|i| [-1.0, 0.0, 1.0].map(|k| dot(at(i, k)))));
    a.shapes.push(mesh("board_lattice", all.iter().map(|p| &p[..]), GRID));
}

/// What systemd calls the state of a service, in plain words.
pub(crate) fn state_word(u: &UserService) -> String {
    match (u.state.as_str(), u.sub_state.as_str()) {
        ("failed", _) => "Failed".into(),
        (_, "running") => "Running".into(),
        ("active", "exited") => "Finished".into(),
        (_, "dead") => "Stopped".into(),
        (_, "auto-restart") => "Trying again".into(),
        (_, sub) => sub.into(),
    }
}

/// The state in its box: in the drawn words of the game where it has them.
pub(crate) fn status(a: &mut Art, tag: &str, [x, y]: [f32; 2], scale: f32, c: Rgba) {
    a.sprite(sprite::BOX, [x, y], scale, c);
    match tag {
        "Open" => a.sprite(sprite::IN_PROGRESS, [x, y], scale * 0.94, c),
        "Done" => a.sprite(sprite::DONE, [x, y], scale * 0.94, c),
        tag => a.text("status_centre", tag, [x - 87.0, y - 31.0, 174.0, 62.0], 27.0, c),
    }
}

/// The place of one of the things to do.
pub fn quest_act_rect(i: usize) -> [f32; 4] {
    [218.0, 714.0 + 72.0 * i as f32, 780.0, 60.0]
}

/// Which way the red arrow under a point turns the page.
pub fn quest_turn_at([x, y]: [f32; 2]) -> Option<bool> {
    TURNS.iter().position(|p| (p[0] - x).abs() < 44.0 && (p[1] - y).abs() < 44.0).map(|k| k == 1)
}

/// What is told about one service: a name, a value, and whether that is bad news.
fn told(f: &ServiceFacts) -> Vec<(&'static str, String, bool)> {
    let or = |v: Option<String>| v.unwrap_or_else(|| "Not known".into());
    let starts = match f.starts.as_str() {
        "enabled" | "enabled-runtime" | "generated" | "linked" => "With your session",
        "disabled" | "static" | "indirect" | "alias" => "When it is needed",
        "masked" | "masked-runtime" => "Never, it is blocked",
        "transient" => "Only this once",
        _ => "Not known",
    };
    let result = match f.result.as_str() {
        "exit-code" => "It ended with an error",
        "signal" | "core-dump" => "It crashed",
        "timeout" | "watchdog" => "It did not answer",
        "oom-kill" => "Out of memory",
        "start-limit-hit" => "Too many tries",
        _ => "Not known",
    };
    let mut v = vec![];
    if f.active {
        v.push(("Running for", or(f.since_s.map(span)), false));
        v.push(("Memory", or(f.memory.map(size_words)), false));
        v.push(("Processor time", or(f.cpu_s.map(span)), false));
        v.push(("Process", or(f.pid.map(|p| p.to_string())), false));
    } else if f.failed {
        v.push(("Why", result.into(), true));
    }
    v.push(("Starts", starts.into(), false));
    v.push(("Restarted by itself", match f.restarts {
        0 => "Never".into(),
        1 => "Once".into(),
        n => format!("{n} times"),
    }, f.restarts > 0));
    v
}

pub(crate) fn page(state: &CampState, a: &mut Art) {
    let CampSnapshot::Quest(s) = state.snapshot() else { return };
    let d = state.detail();
    let f = d.frame();
    let at = state.selected();
    let tasks = state.tab() == 0;
    let (title, tag, done, total) = match (s.tasks.get(at), s.services.get(at)) {
        (Some(t), _) if tasks => (t.title.clone(), if t.done { "Done" } else { "Open" }.to_string(), t.done, s.tasks.len()),
        (_, Some(u)) if !tasks => (u.unit.trim_end_matches(".service").to_string(), state_word(u), u.state == "active", s.services.len()),
        _ => return,
    };

    // The chosen row moves up and grows; on the way back the other way round.
    let row = layout::row_rect(state.kind(), at.saturating_sub(state.scroll()).min(layout::visible_rows(state.kind()) - 1));
    let up = match d.moved() {
        Move::Open => up2(ramp(f, 0.0, 9.0)),
        Move::Close => 1.0 - up2(ramp(f, 0.0, 9.0)),
        _ => 1.0,
    };
    let bar: [f32; 4] = std::array::from_fn(|i| row[i] + (BAR[i] - row[i]) * up);
    a.focus(bar, 0.0);
    let mid = bar[1] + bar[3] / 2.0;
    a.digits(at + 1, 172.0, mid - 19.0, 1.0, BLACK);
    let words = if let Move::Turn { .. } = d.moved() { ramp(f, 1.0, 5.0) } else { 1.0 };
    let side = if let Move::Turn { on, .. } = d.moved() { if on { 90.0 } else { -90.0 } } else { 0.0 } * (1.0 - up2(ramp(f, 0.0, 10.0)));
    let mark = a.mark();
    let lines = wrap(&title, 40.0, 790.0, 2);
    for (i, line) in lines.iter().enumerate() {
        let h = bar[3] / lines.len() as f32;
        a.text("quest_title", line.clone(), [218.0, bar[1] + h * i as f32, 810.0, h], if lines.len() > 1 { 34.0 } else { 40.0 }, BLACK);
        a.texts.last_mut().expect("just added").selected = true;
    }
    a.carry(mark, [side.max(-30.0), 0.0], words);
    // The stamp comes down on the form when the task is ticked while it is shown.
    let down = if d.stamped() { up2(ramp(d.read_age * 60.0, 0.0, 9.0)) } else { 1.0 };
    let mark = a.mark();
    status(a, &tag, [1146.0, mid], 0.9 + 1.1 * (1.0 - down), if tag == "Failed" { [214, 0, 36, 255] } else { [0, 0, 110, 255] });
    a.carry(mark, [0.0, 0.0], down.max(0.15));

    // What there is to tell.
    let enter = |wait: f32| match d.moved() {
        Move::Open => up2(ramp(f, 5.0 + wait, 9.0)),
        Move::Turn { .. } => up2(ramp(f, wait * 0.5, 8.0)),
        Move::Close => 1.0 - ramp(f, 0.0, 5.0),
        Move::Enter => 0.0,
    };
    let from = if let Move::Turn { on: false, .. } = d.moved() { -1.0 } else { 1.0 };
    let came = |a: &mut Art, mark, wait: f32| {
        let t = enter(wait);
        a.carry(mark, [70.0 * from * (1.0 - t), 0.0], t);
    };
    let mark = a.mark();
    a.sprite_at(if tasks { sprite::DETAILS } else { sprite::PROFILE_HEAD }, [222.0, 366.0], 0.95, HEAD);
    came(a, mark, 0.0);
    if tasks {
        let about = Some(s.tasks[at].detail.trim()).filter(|t| !t.is_empty()).unwrap_or("Nothing more is written about it.");
        let mark = a.mark();
        a.sprite(sprite::DOT, [263.0, 465.0], 0.8, HEAD);
        for (i, line) in wrap(about, 31.0, 900.0, 4).into_iter().enumerate() {
            a.text("quest_about", line, [296.0, 443.0 + 46.0 * i as f32, 940.0, 46.0], 31.0, WHITE);
        }
        came(a, mark, 3.0);
    } else {
        let u = &s.services[at];
        let mark = a.mark();
        a.text("quest_about", if u.description.is_empty() { "No description" } else { &u.description }, [222.0, 424.0, 1000.0, 46.0], 31.0, WHITE);
        came(a, mark, 2.0);
        // Systemd answers a moment later than the page opens.
        let known = d.service().map(told).unwrap_or_default();
        let here = ramp(d.read_age * 60.0, 0.0, 7.0).max(if d.stamped() { 1.0 } else { 0.0 });
        for (i, (name, value, bad)) in known.into_iter().enumerate() {
            let (x, y) = (222.0 + 530.0 * (i % 2) as f32, 490.0 + 62.0 * (i / 2) as f32);
            let mark = a.mark();
            a.shapes.push(slab("fact_line", [x, y + 52.0, 490.0, 2.0], 0.0, [90, 96, 200, 200]));
            a.text("quest_fact_name", name, [x, y, 240.0, 52.0], 25.0, DIM);
            a.text("quest_fact_right", value, [x + 200.0, y, 290.0, 52.0], 29.0, if bad { BAD } else { WHITE });
            a.carry(mark, [0.0, 0.0], here);
            came(a, mark, 3.0 + i as f32);
        }
    }

    for (i, act) in state.quest_acts().into_iter().enumerate() {
        let r = quest_act_rect(i);
        let (sel, sure) = (i == d.act(), i == d.act() && d.asks());
        let busy = matches!(state.busy(), Some(CampCommand::Service { unit, .. }) if s.services.get(at).is_some_and(|u| u.unit == *unit)) && sel && !tasks;
        let mark = a.mark();
        if sel {
            a.focus(r, -8.0);
        } else {
            a.shapes.push(slab("quest_act", r, -8.0, [7, 6, 65, 235]));
        }
        let (name, hint) = act.words();
        let hint = if busy { "Please wait\u{2026}" } else if sure { "Are you sure? Enter does it" } else { hint };
        a.text("quest_act", name, [r[0] + 32.0, r[1], 280.0, r[3]], 32.0, if sel { BLACK } else { WHITE });
        a.texts.last_mut().expect("just added").selected = sel;
        a.text("quest_act_hint", hint, [r[0] + 320.0, r[1], 440.0, r[3]], 26.0, if sure { [200, 0, 36, 255] } else if sel { [40, 44, 90, 255] } else { HEAD });
        came(a, mark, 7.0 + 2.0 * i as f32);
    }
    if !tasks && carries_session(&s.services[at].unit) {
        let mark = a.mark();
        a.info("Your session runs on this service, so it can only be looked at here.", [218.0, 722.0], 860.0, 2, HEAD);
        came(a, mark, 7.0);
    }

    // The butterfly sits on the one that is shown and flies on with the page.
    let mark = a.mark();
    let n = total.clamp(1, 20);
    let first = at.saturating_sub(n / 2).min(total - n);
    let step = (880.0 / (n.max(2) - 1) as f32).min(90.0);
    let x0 = 763.0 - step * (n - 1) as f32 / 2.0;
    let place = |i: usize| x0 + step * (i.clamp(first, first + n - 1) - first) as f32;
    a.shapes.push(slab("quest_line", [x0, TRAIL_Y - 1.5, step * (n - 1) as f32, 3.0], 0.0, [120, 130, 190, 255]));
    for i in first..first + n {
        let on = if tasks { s.tasks[i].done } else { s.services[i].state == "active" };
        let c = if !tasks && s.services[i].state == "failed" { BAD } else if on { CYAN } else { DIM };
        a.sprite(sprite::DOT, [place(i), TRAIL_Y], if on { 1.4 } else { 0.9 }, c);
    }
    if total > 1 {
        a.chevrons(TURNS[0], TURNS[1], 0.5);
    }
    let (x, lift) = match d.moved() {
        Move::Turn { from, .. } => {
            let t = up2(ramp(f, 0.0, 22.0));
            let (p, q) = (place(from), place(at));
            (p + (q - p) * t, (t * std::f32::consts::PI).sin() * ((q - p).abs() * 0.3).clamp(14.0, 60.0))
        }
        _ => (place(at), 0.0),
    };
    let wings = sprite_wings(f, lift);
    a.sprites.push(SpriteAt { id: if done { sprite::BUTTERFLY_CYAN } else { sprite::BUTTERFLY }, pos: [x, TRAIL_Y - 44.0 - lift], pivot: None, scale: [0.9 * wings, 0.9], angle: 0.0, tint: WHITE });
    came(a, mark, 5.0);
}

/// How wide the butterfly is: it beats its wings while it flies.
fn sprite_wings(f: f32, lift: f32) -> f32 {
    if lift > 0.5 { 0.62 + 0.38 * (f * 0.9).cos() } else { 1.0 }
}

pub(crate) fn keys(state: &CampState, a: &mut Art) {
    use crate::thing::QuestAct;
    let d = state.detail();
    let act = state.quest_acts().get(d.act()).copied();
    if d.asks() {
        let (question, yes) = if act == Some(QuestAct::Remove) { ("Remove this task for good?", "Remove") } else { ("Stop this service?", "Stop") };
        return a.guide(question, &[("Enter", yes), ("Esc", "Keep")]);
    }
    let does = match act {
        Some(QuestAct::Done) => "Done",
        Some(QuestAct::Reopen) => "Open again",
        Some(QuestAct::Remove) => "Remove",
        Some(QuestAct::Service(ServiceAct::Start)) => "Start",
        Some(QuestAct::Service(ServiceAct::Stop)) => "Stop",
        Some(QuestAct::Service(ServiceAct::Restart)) => "Restart",
        None => "",
    };
    let question = if state.tab() == 0 { "What about this task?" } else { "What about this service?" };
    let turn = ("\u{2190} \u{2192}", "Next");
    match act {
        Some(_) => a.guide(question, &[turn, ("Enter", does), ("Esc", "Back")]),
        None => a.guide(question, &[turn, ("Esc", "Back")]),
    }
}
