//! The second layer of Equip and Item.
use p3r_actions::camp::*;
use p3r_actions::displays::{Mode, Screen};
use p3r_actions::settings::{AudioState, DisplayState};
use p3r_data::Plg;
use p3r_actions::peek::Look;
use p3r_ui::camp::{camp_scene, CampCommand, CampEvent, CampOutcome, CampScreenKind, CampSnapshot, CampState};
use p3r_ui::detail::Move;
use p3r_ui::thing::Thing;

fn test_plg() -> Plg {
    let poly = |name: &str| {
        format!(
            r#"{{"Vertices":[{{"X":-10.0,"Y":-5.0,"Z":0.0}},{{"X":10.0,"Y":-5.0,"Z":0.0}},{{"X":0.0,"Y":5.0,"Z":0.0}}],"Indices":[0,1,2],"Colors":[4294967295,4294967295,4294967295],"Name":"{name}","MinX":-10.0,"MinY":-5.0,"MaxX":10.0,"MaxY":5.0}}"#
        )
    };
    let mut names = vec![
        "WhiteBoard".to_string(),
        "Item".to_string(),
        "Equip".to_string(),
        "PersonaList_PERSONA".to_string(),
        "Status_STATUS".to_string(),
        "Status_SenterCircle".to_string(),
        "QUEST".to_string(),
        "COMMU".to_string(),
    ];
    for m in 1..=12 {
        names.push(format!("CALENDAR{m}"));
    }
    for d in 0..10 {
        names.push(format!("Top_Num_{d}"));
    }
    let polys: Vec<String> = names.iter().map(|n| poly(n)).collect();
    let json = format!(
        r#"{{"exports":[{{"Type":"PlgAsset","Properties":{{"PlgData":{{"PlgDatas":[{}]}}}}}}]}}"#,
        polys.join(",")
    );
    Plg::from_json(json.as_bytes()).unwrap()
}

fn sink(id: u32, name: &str, on: bool) -> AudioSink {
    AudioSink { id, name: name.into(), volume_pct: Some(50), muted: false, is_default: on, more: SoundMore { via: "USB", channels: 2, hertz: 48_000, state: "Playing", worn: false } }
}

fn screen(name: &str) -> Screen {
    let mode = Mode { width: 1920, height: 1080, mhz: 60_000 };
    Screen { name: name.into(), label: format!("Monitor {name}"), id: format!("id {name}"), modes: vec![mode], mode: Some(mode), scale: 100, pos: (0, 0), width: 1920, level: Some(50_000), vrr: None }
}

fn device(mac: &str, on: bool) -> BluetoothDevice {
    BluetoothDevice { mac: mac.into(), name: format!("Thing {}", &mac[..2]), connected: on, paired: true, battery: on.then_some(80), sort: "audio-headset".into() }
}

fn worn(sinks: &[(u32, bool)], screens: &[&str], macs: &[(&str, bool)]) -> CampSnapshot {
    CampSnapshot::Equip(EquipSnapshot {
        audio: Ok(AudioState { volume_pct: 50, muted: false, sink_name: "A".into() }),
        sinks: sinks.iter().map(|(i, on)| sink(*i, &format!("Output {i}"), *on)).collect(),
        mics: vec![sink(90, "Microphone", true)],
        display: Ok(DisplayState { brightness_pct: Some(50), screens: screens.iter().map(|s| screen(s)).collect(), ..Default::default() }),
        bluetooth: macs.iter().map(|(m, on)| device(m, *on)).collect(),
    })
}

const A: &str = "AA:00:00:00:00:01";
const B: &str = "BB:00:00:00:00:02";

fn equip() -> CampState {
    CampState::new(CampScreenKind::Equip, worn(&[(1, true), (2, false)], &["DP-1", "DP-2"], &[(A, true), (B, false)]))
}

fn press(s: &mut CampState, keys: &[CampEvent]) -> CampOutcome {
    keys.iter().map(|k| s.apply(*k)).last().unwrap()
}

fn clip(id: &str, t: &str) -> ClipboardEntry {
    ClipboardEntry { id: id.into(), preview: t.into() }
}

fn file(path: &str) -> RecentFile {
    RecentFile { name: path.rsplit('/').next().unwrap().into(), path: path.into(), folder: "Downloads".into(), size: Some(2_500_000) }
}

fn items(clips: &[&str], files: &[&str]) -> CampSnapshot {
    let clipboard = clips.iter().map(|c| clip(c, c)).collect();
    CampSnapshot::Item(ItemSnapshot { clipboard, recent_files: files.iter().map(|f| file(f)).collect(), ..Default::default() })
}

#[test]
fn i_tells_about_a_device_and_space_still_mutes_it() {
    use CampEvent::*;
    let mut s = equip();
    assert_eq!(s.apply(Info), CampOutcome::None);
    assert!(!s.detail().is_open(), "the volume of everything has no page");
    press(&mut s, &[Down, Info]);
    assert_eq!((s.detail().is_open(), s.shown_thing()), (true, Some(Thing::Sound(1))));
    assert_eq!(s.apply(Mute), CampOutcome::Run(CampCommand::ToggleSinkMute(1)));
    assert_eq!(s.apply(Right), CampOutcome::Run(CampCommand::SetSinkVolume { id: 1, pct: 55 }));
    assert_eq!(press(&mut s, &[Down, Confirm]), CampOutcome::Run(CampCommand::SetDefaultSink(2)));
    assert_eq!(s.detail().moved(), Move::Turn { from: 0, on: true });
    assert_eq!(press(&mut s, &[Down, Confirm]), CampOutcome::Run(CampCommand::SetDefaultMic(90)));
    press(&mut s, &[Down]);
    assert_eq!(s.shown_thing(), Some(Thing::Sound(1)), "round to the first, past the volume of everything");
    assert_eq!(press(&mut s, &[Back]), CampOutcome::None);
    assert!(!s.detail().is_open());
    assert_eq!(s.apply(Back), CampOutcome::Back);
}

#[test]
fn the_page_of_a_screen_turns_to_the_other_screen_and_dims_it_alone() {
    use CampEvent::*;
    let mut s = equip();
    press(&mut s, &[NextTab, Info]);
    assert_eq!(s.shown_thing(), Some(Thing::Screen("DP-1".into())));
    press(&mut s, &[Down]);
    assert_eq!(s.shown_thing(), Some(Thing::Screen("DP-2".into())));
    assert_eq!(s.apply(Right), CampOutcome::Run(CampCommand::SetScreenBrightness { id: "id DP-2".into(), pct: 55 }));
    assert_eq!(s.apply(Confirm), CampOutcome::None);
    // It is unplugged.
    s.update_snapshot(worn(&[(1, true)], &["DP-1"], &[]));
    assert!(!s.detail().is_open());
}

#[test]
fn what_is_shown_stays_shown_when_the_list_is_read_again_and_closes_when_it_is_gone() {
    use CampEvent::*;
    let mut s = equip();
    press(&mut s, &[Down, Down, Info]);
    s.update_snapshot(worn(&[(7, false), (1, true), (2, false)], &[], &[]));
    assert_eq!((s.shown_thing(), s.selected()), (Some(Thing::Sound(2)), 3));
    s.update_snapshot(worn(&[(7, true)], &[], &[]));
    assert_eq!((s.shown_thing(), s.detail().moved()), (None, Move::Close));

    let mut s = CampState::new(CampScreenKind::Item, items(&["a", "b"], &["/h/x", "/h/y"]));
    press(&mut s, &[NextTab, Down, Mute]);
    s.update_snapshot(items(&[], &["/h/new", "/h/x", "/h/y"]));
    assert_eq!(s.shown_thing(), Some(Thing::File("/h/y".into())));
    s.update_snapshot(items(&[], &["/h/new", "/h/x"]));
    assert!(!s.detail().is_open());
}

#[test]
fn the_flash_comes_when_something_else_is_in_use_and_not_before() {
    let all = |two: bool, b: bool| worn(&[(1, !two), (2, two)], &[], &[(A, true), (B, b)]);
    let mut s = CampState::new(CampScreenKind::Equip, worn(&[], &[], &[]));
    s.update_snapshot(all(false, false));
    assert_eq!(s.equipped(), 0, "the first reading is no change");
    s.update_snapshot(all(false, false));
    assert_eq!(s.equipped(), 0);
    s.update_snapshot(all(true, false));
    assert_eq!(s.equipped(), 1);
    s.update_snapshot(all(true, true));
    assert_eq!(s.equipped(), 2, "a connected device counts");
    s.update_snapshot(all(true, false));
    assert_eq!(s.equipped(), 2, "one that is gone does not");
}

#[test]
fn only_what_makes_sense_can_be_done_with_an_item() {
    use CampEvent::*;
    let link = "https://a.b/c";
    let mut s = CampState::new(CampScreenKind::Item, items(&["just words", link, "[[ binary data 9 KiB png 20x10 ]]"], &["/h/a b.pdf"]));
    press(&mut s, &[Mute]);
    assert_eq!(s.item_acts().len(), 1);
    assert_eq!(s.apply(Confirm), CampOutcome::Run(CampCommand::CopyClipboard(clip("just words", "just words"))));
    assert_eq!(press(&mut s, &[Right, Down, Confirm]), CampOutcome::Run(CampCommand::OpenClipLink(clip(link, link))));
    assert!(matches!(press(&mut s, &[Right, Up, Confirm]), CampOutcome::Run(CampCommand::SaveClipPicture(_))), "the next one starts at its first");
    press(&mut s, &[Info, NextTab, Info]);
    let path = || "/h/a b.pdf".to_string();
    for want in [CampCommand::OpenFile(path()), CampCommand::ShowInFolder(path()), CampCommand::CopyFile(path()), CampCommand::CopyPath(path())] {
        assert_eq!(s.apply(Confirm), CampOutcome::Run(want));
        s.apply(Down);
    }
    assert_eq!(s.detail().act(), 0);
}

#[test]
fn every_moment_of_both_pages_stays_on_the_canvas_and_keeps_addresses_to_itself() {
    use CampEvent::*;
    let plg = test_plg();
    let long = "Tai nghe có tên rất dài dùng để thử xem chữ có tràn ra ngoài hay không";
    let mut many = worn(&(0..14).map(|i| (i, i == 3)).collect::<Vec<_>>(), &["DP-1", "DP-2"], &[(A, true), (B, false)]);
    if let CampSnapshot::Equip(e) = &mut many {
        e.sinks[2].name = long.into();
    }
    let item = items(&["https://a.b/c", "#2df0ff", "ペルソナ３リロード メインメニュー"], &["/home/u/Downloads/a.png"]);
    let mut states = Vec::new();
    for tab in 0..3 {
        for row in [1, 13] {
            let mut s = CampState::new(CampScreenKind::Equip, many.clone());
            press(&mut s, &[SelectTab(tab), SelectRow(row), Info]);
            states.push(s);
        }
    }
    for (tab, row) in [(0, 0), (0, 1), (0, 2), (1, 0)] {
        let mut s = CampState::new(CampScreenKind::Item, item.clone());
        press(&mut s, &[SelectTab(tab), SelectRow(row), Info]);
        states.push(s);
    }
    for mut s in states {
        for (ev, look) in [(None, false), (Some(Down), true), (Some(Right), true), (Some(Back), true)] {
            ev.map(|e| s.apply(e));
            s.detail_mut().look = look.then(|| Look { lines: vec![format!("    {}", "word ".repeat(300)); 20], size: Some(9), ..Default::default() });
            for age in [0.0, 0.05, 0.1, 0.2, 0.4, 1000.0] {
                (s.detail_mut().age, s.equipped_age) = (age, age);
                let a = match camp_scene(&s, &plg) {
                    Ok(a) => a,
                    Err(e) => panic!("{e}"),
                };
                for t in &a.texts {
                    assert!(!t.text.contains(A) && !t.text.contains(B), "{}", t.text);
                    if age > 1.0 {
                        assert!(t.x >= 0.0 && t.x + t.max_width <= 1922.0 && t.y >= 0.0 && t.y + t.h <= 1072.0, "{:?} at {:?}", t.text, (t.x, t.y, t.max_width, t.h));
                    }
                }
            }
        }
    }
}

#[test]
fn an_address_is_shown_only_to_tell_two_of_the_same_name_apart() {
    let plg = test_plg();
    let shown = |names: [&str; 2]| {
        let mut snap = worn(&[], &[], &[(A, true), (B, false)]);
        if let CampSnapshot::Equip(e) = &mut snap {
            (0..2).for_each(|i| e.bluetooth[i].name = names[i].into());
        }
        let mut s = CampState::new(CampScreenKind::Equip, snap);
        press(&mut s, &[CampEvent::SelectTab(2)]);
        camp_scene(&s, &plg).unwrap().texts.iter().any(|t| t.text.contains(A))
    };
    assert!(!shown(["Headphones", "Keyboard"]));
    assert!(shown(["Headphones", "Headphones"]));
}
