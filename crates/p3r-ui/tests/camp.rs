use p3r_actions::camp::{
    AudioSink, BluetoothDevice, CalendarDate, CalendarNote, CalendarSnapshot, ClipboardEntry,
    CommuSnapshot, DiskUsage, EquipSnapshot, ItemSnapshot, NiriWindow, NiriWorkspace,
    PersonaSnapshot, QuestSnapshot, QuestTask, RecentFile, SavedConnection, StatusSnapshot,
    UserService, WifiAp,
};
use p3r_actions::settings::{AudioState, DisplayState, PowerState};
use p3r_data::Plg;
use p3r_ui::{
    camp_scene, CampCommand, CampEvent, CampOutcome, CampScreenKind, CampSnapshot, CampState, DisplayRow,
    RootEntry,
};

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

fn sample_item() -> ItemSnapshot {
    ItemSnapshot {
        clipboard: vec![ClipboardEntry {
            id: "1".into(),
            preview: "cargo test --workspace".into(),
        }],
        recent_files: vec![RecentFile {
            name: "notes.md".into(),
            path: "/home/u/Documents/notes.md".into(),
            folder: "Documents".into(), size: None }],
        folders: Default::default(),
    }
}

fn sample_equip() -> EquipSnapshot {
    EquipSnapshot {
        audio: Ok(AudioState {
            volume_pct: 60,
            muted: false,
            sink_name: "Speakers".into(),
        }),
        sinks: vec![
            AudioSink {
                id: 48,
                name: "Speakers".into(),
                volume_pct: Some(60),
                muted: false,
                is_default: true, more: Default::default() },
            AudioSink {
                id: 61,
                name: "Headphones".into(),
                volume_pct: Some(80),
                muted: false,
                is_default: false, more: Default::default() },
        ],
        mics: vec![AudioSink { id: 79, name: "Laptop microphone".into(), volume_pct: Some(74), muted: false, is_default: false, more: Default::default() }],
        display: Ok(DisplayState {
            brightness_pct: Some(70),
            outputs: vec!["eDP-1 (1920x1080)".into()],
            ..Default::default()
        }),
        bluetooth: vec![BluetoothDevice {
            mac: "AA:BB:CC:11:22:33".into(),
            name: "Sony WH-1000XM5".into(),
            connected: false, paired: true, battery: None, sort: String::new() }],
    }
}

fn sample_persona() -> PersonaSnapshot {
    PersonaSnapshot {
        windows: vec![NiriWindow {
            id: 42,
            title: "Firefox".into(),
            app_id: "firefox".into(),
            workspace_id: Some(1),
            is_focused: true,
            place: Some((1, 1)),
            size: (952, 1008), pid: None,
        }],
        workspaces: vec![NiriWorkspace {
            id: 1,
            idx: 1,
            name: Some("dev".into()),
            output: Some("eDP-1".into()),
            is_active: true,
            is_focused: true,
            window_count: 1,
            front: None,
        }],
    }
}

fn sample_status() -> StatusSnapshot {
    StatusSnapshot {
        cpu_model: "Intel Core i5".into(),
        load_avg: [0.4, 0.5, 0.3],
        cpu_pct: 12,
        mem_used_mib: 4096,
        mem_total_mib: 16384,
        mem_pct: 25,
        disks: vec![DiskUsage {
            mount: "/".into(),
            used_gib: 50.0,
            total_gib: 200.0,
            pct: 25,
        }],
        battery_pct: Some(88),
        battery_status: "Charging".into(),
        temp_c: Some(46.0),
        uptime: "2h 15m".into(),
        kernel: "6.12.1-cachyos".into(),
        os_name: "Arch Linux".into(),
        power: Ok(PowerState {
            profile: Some("balanced".into()),
            choices: vec!["low-power".into(), "balanced".into(), "performance".into()],
            battery_summary: Some("88% (Charging)".into()),
        }),
                swap_used_mib: 812, swap_total_mib: 8192, net_bytes: Some((9_400_000_000, 1_100_000_000)), gpu_mhz: Some((650, 1300)), machine: Default::default(),
    }
}

fn sample_quest() -> QuestSnapshot {
    QuestSnapshot {
        tasks: vec![QuestTask {
            id: "q1".into(),
            title: "Verify iGPU".into(),
            detail: "0 NVIDIA FDs".into(),
            done: false,
        }],
        services: vec![UserService {
            unit: "pipewire.service".into(),
            state: "active".into(),
            sub_state: "running".into(),
            description: "PipeWire".into(),
        }],
        package_count: Some(950),
        last_upgrade: Some("2026-12-08 09:00".into()),
        upgraded: vec![],
    }
}

fn sample_commu() -> CommuSnapshot {
    CommuSnapshot {
        wifi_enabled: Some(true),
        connections: vec![SavedConnection {
            name: "HomeWiFi".into(),
            conn_type: "802-11-wireless".into(),
            device: "wlan0".into(),
            active: true,
            uuid: "u-home".into(),
        }],
        wifi_aps: vec![WifiAp {
            in_use: true,
            ssid: "HomeWiFi".into(),
            signal: 86,
            security: "WPA2".into(),
            saved: Some("u-home".into()),
            ..Default::default()
        }],
        bluetooth: vec![BluetoothDevice { mac: "AA:BB:CC:11:22:33".into(), name: "Sony WH-1000XM5".into(), connected: false, paired: true, battery: None, sort: String::new() }],
        ..Default::default()
    }
}

fn sample_calendar() -> CalendarSnapshot {
    CalendarSnapshot {
        today: CalendarDate {
            year: 2026,
            month: 12,
            day: 8,
        },
        notes: vec![CalendarNote {
            date: "2026-12-08".into(),
            title: "Finish M10".into(),
            category: "Milestone".into(),
            ..Default::default()
        }],
        synced: None,
    }
}

#[test]
fn root_entry_maps_all_seven_daily_driver_camp_screens() {
    let pairs = [
        (RootEntry::Item, CampScreenKind::Item),
        (RootEntry::Equip, CampScreenKind::Equip),
        (RootEntry::Persona, CampScreenKind::Persona),
        (RootEntry::Status, CampScreenKind::Status),
        (RootEntry::Quest, CampScreenKind::Quest),
        (RootEntry::Commu, CampScreenKind::Commu),
        (RootEntry::Calendar, CampScreenKind::Calendar),
    ];
    for (entry, kind) in pairs {
        assert_eq!(CampScreenKind::from_root_entry(entry), Some(kind));
    }
    assert_eq!(CampScreenKind::from_root_entry(RootEntry::Skill), None);
    assert_eq!(CampScreenKind::from_root_entry(RootEntry::System), None);
}

#[test]
fn item_and_quest_and_persona_state_transitions_emit_expected_commands() {
    let mut item = CampState::new(CampScreenKind::Item, CampSnapshot::Item(sample_item()));
    assert_eq!(
        item.apply(CampEvent::Confirm),
        CampOutcome::Run(CampCommand::CopyClipboard(sample_item().clipboard[0].clone()))
    );
    assert_eq!(item.apply(CampEvent::NextTab), CampOutcome::None);
    assert_eq!(item.tab(), 1);
    assert_eq!(
        item.apply(CampEvent::Confirm),
        CampOutcome::Run(CampCommand::OpenFile("/home/u/Documents/notes.md".into()))
    );

    let mut persona = CampState::new(CampScreenKind::Persona, CampSnapshot::Persona(sample_persona()));
    assert_eq!(persona.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::FocusWindow(42)));
    assert_eq!(persona.apply(CampEvent::NextTab), CampOutcome::None);
    assert_eq!(persona.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::ToggleOverview));
    assert_eq!(persona.apply(CampEvent::Down), CampOutcome::None);
    assert_eq!(persona.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::FocusWorkspace(1)));

    let mut quest = CampState::new(CampScreenKind::Quest, CampSnapshot::Quest(sample_quest()));
    assert_eq!(quest.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::ToggleQuestTask("q1".into())));
    assert_eq!(quest.apply(CampEvent::NextTab), CampOutcome::None);
    assert_eq!(quest.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::Service { unit: "pipewire.service".into(), act: p3r_actions::service::ServiceAct::Restart }));
}

#[test]
fn equip_status_commu_and_calendar_state_transitions() {
    let mut equip = CampState::new(CampScreenKind::Equip, CampSnapshot::Equip(sample_equip()));
    assert_eq!(equip.apply(CampEvent::Right), CampOutcome::Run(CampCommand::SetVolume(65)));
    assert_eq!(equip.apply(CampEvent::Mute), CampOutcome::Run(CampCommand::ToggleMute));
    assert_eq!(equip.apply(CampEvent::Confirm), CampOutcome::None, "Enter only ever chooses a device");
    equip.apply(CampEvent::Down);
    equip.apply(CampEvent::Down); // Sink index 1 -> Headphones id 61
    assert_eq!(equip.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::SetDefaultSink(61)));
    equip.apply(CampEvent::NextTab); // Displays
    assert_eq!(equip.apply(CampEvent::Left), CampOutcome::Run(CampCommand::SetBrightness(65)));
    equip.apply(CampEvent::NextTab); // Bluetooth
    assert_eq!(
        equip.apply(CampEvent::Confirm),
        CampOutcome::Run(CampCommand::SetBluetooth {
            mac: "AA:BB:CC:11:22:33".into(),
            connect: true
        })
    );

    let mut status = CampState::new(CampScreenKind::Status, CampSnapshot::Status(sample_status()));
    // The power profile is the last row; the rows over it have cards instead.
    assert_eq!(status.apply(CampEvent::Right), CampOutcome::None);
    status.apply(CampEvent::Last);
    assert_eq!(status.apply(CampEvent::Right), CampOutcome::Run(CampCommand::SetPowerProfile("performance".into())));
    assert_eq!(status.apply(CampEvent::Refresh), CampOutcome::Run(CampCommand::Refresh { rescan_wifi: false }));

    let mut commu = CampState::new(CampScreenKind::Commu, CampSnapshot::Commu(sample_commu()));
    assert_eq!(commu.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::SetWifi(false)));
    commu.apply(CampEvent::Down);
    assert_eq!(
        commu.apply(CampEvent::Confirm),
        CampOutcome::Run(CampCommand::SetConnectionActive {
            name: "HomeWiFi".into(),
            uuid: "u-home".into(),
            up: false
        })
    );
    assert_eq!(
        commu.apply(CampEvent::Refresh),
        CampOutcome::Run(CampCommand::Refresh { rescan_wifi: true })
    );

    let mut cal = CampState::new(CampScreenKind::Calendar, CampSnapshot::Calendar(sample_calendar()));
    assert_eq!((cal.cal_view_year(), cal.cal_view_month(), cal.cal_selected_day()), (2026, 12, 8));
    cal.apply(CampEvent::NextTab);
    assert_eq!((cal.cal_view_year(), cal.cal_view_month()), (2027, 1));
    cal.apply(CampEvent::First);
    assert_eq!((cal.cal_view_year(), cal.cal_view_month(), cal.cal_selected_day()), (2026, 12, 8));
    assert_eq!(cal.apply(CampEvent::Back), CampOutcome::Back);
}

#[test]
fn on_equip_the_arrows_only_adjust_and_space_only_mutes() {
    let mut equip = CampState::new(CampScreenKind::Equip, CampSnapshot::Equip(sample_equip()));
    equip.apply(CampEvent::SelectRow(2)); // Headphones, id 61, 80%, not the one in use
    assert_eq!(equip.apply(CampEvent::Left), CampOutcome::Run(CampCommand::SetSinkVolume { id: 61, pct: 75 }));
    assert_eq!(equip.apply(CampEvent::Right), CampOutcome::Run(CampCommand::SetSinkVolume { id: 61, pct: 85 }));
    assert_eq!(equip.apply(CampEvent::Mute), CampOutcome::Run(CampCommand::ToggleSinkMute(61)));
    assert_eq!(equip.tab(), 0);
    for tab in 0..3 {
        equip.apply(CampEvent::SelectTab(tab));
        for r in 0..equip.row_count() {
            equip.apply(CampEvent::SelectRow(r));
            for ev in [CampEvent::Left, CampEvent::Right] {
                equip.apply(ev);
                assert_eq!(equip.tab(), tab, "an arrow left page {tab} from row {r}");
            }
        }
    }
}

fn equip_with(audio: Result<p3r_actions::settings::AudioState, String>) -> CampState {
    CampState::new(CampScreenKind::Equip, CampSnapshot::Equip(p3r_actions::camp::EquipSnapshot { audio, ..sample_equip() }))
}

#[test]
fn the_volume_stays_between_0_and_150_and_can_be_unreadable() {
    let at = |volume_pct| equip_with(Ok(p3r_actions::settings::AudioState { volume_pct, muted: false, sink_name: "Speaker".into() }));
    assert_eq!(at(2).apply(CampEvent::Left), CampOutcome::Run(CampCommand::SetVolume(0)));
    assert_eq!(at(148).apply(CampEvent::Right), CampOutcome::Run(CampCommand::SetVolume(150)));
    let mut none = equip_with(Err("wpctl not found".into()));
    assert_eq!((none.apply(CampEvent::Left), none.apply(CampEvent::Right)), (CampOutcome::None, CampOutcome::None));
    assert!(camp_scene(&none, &test_plg()).unwrap().texts.iter().any(|t| t.text.contains("wpctl not found")), "it says why");
}

#[test]
fn the_brightness_is_never_nothing_and_can_be_unknown() {
    let at = |p| {
        let mut snap = sample_equip();
        snap.display = Ok(DisplayState { brightness_pct: p, ..Default::default() });
        let mut st = CampState::new(CampScreenKind::Equip, CampSnapshot::Equip(snap));
        st.apply(CampEvent::SelectTab(1));
        st
    };
    assert_eq!(at(Some(3)).apply(CampEvent::Left), CampOutcome::Run(CampCommand::SetBrightness(1)));
    assert_eq!(at(Some(98)).apply(CampEvent::Right), CampOutcome::Run(CampCommand::SetBrightness(100)));
    assert_eq!(at(None).apply(CampEvent::Left), CampOutcome::None);
    assert_eq!(at(Some(50)).display_rows(), [DisplayRow::Overall], "how the menu moves is Config's to say");
}

#[test]
fn wifi_that_cannot_be_read_is_asked_again_and_the_rest_of_the_settings_open_all_the_same() {
    for snap in [sample_commu(), CommuSnapshot::default()] {
        let known = snap.wifi_enabled.is_some();
        let mut st = CampState::new(CampScreenKind::Commu, CampSnapshot::Commu(snap));
        if !known {
            assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::Refresh { rescan_wifi: true }));
        }
        st.apply(CampEvent::Last);
        assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::OpenNetworkSettings));
        let sc = camp_scene(&st, &test_plg()).unwrap();
        assert!(sc.texts.iter().any(|t| t.text == "More" && t.selected));
        assert!(sc.shapes.iter().any(|s| s.name == "help:Open"));
    }
}

#[test]
fn power_without_profiles_does_nothing() {
    let mut s = sample_status();
    s.power = Ok(p3r_actions::settings::PowerState { profile: None, choices: vec![], battery_summary: None });
    let mut st = CampState::new(CampScreenKind::Status, CampSnapshot::Status(s));
    st.apply(CampEvent::Last);
    for ev in [CampEvent::Left, CampEvent::Right, CampEvent::Confirm] {
        assert!(!matches!(st.apply(ev), CampOutcome::Run(CampCommand::SetPowerProfile(_))), "{ev:?}");
    }
}

#[test]
fn wifi_is_switched_by_enter_and_not_by_an_arrow() {
    let mut commu = CampState::new(CampScreenKind::Commu, CampSnapshot::Commu(sample_commu()));
    assert_eq!(commu.apply(CampEvent::Right), CampOutcome::None);
    assert_eq!(commu.tab(), 1);
}

#[test]
fn camp_scene_builds_clean_single_line_layout_for_all_seven_screens() {
    let plg = test_plg();
    let states = [
        CampState::new(CampScreenKind::Item, CampSnapshot::Item(sample_item())),
        CampState::new(CampScreenKind::Equip, CampSnapshot::Equip(sample_equip())),
        CampState::new(CampScreenKind::Persona, CampSnapshot::Persona(sample_persona())),
        CampState::new(CampScreenKind::Status, CampSnapshot::Status(sample_status())),
        CampState::new(CampScreenKind::Quest, CampSnapshot::Quest(sample_quest())),
        CampState::new(CampScreenKind::Commu, CampSnapshot::Commu(sample_commu())),
        CampState::new(CampScreenKind::Calendar, CampSnapshot::Calendar(sample_calendar())),
    ];

    for st in &states {
        let scene = camp_scene(st, &plg).unwrap();
        assert!(!scene.shapes.is_empty(), "{:?} shapes empty", st.kind());
        assert!(!scene.texts.is_empty(), "{:?} texts empty", st.kind());
        for t in &scene.texts {
            assert!(
                !t.text.contains('\n'),
                "{:?} text run {:?} contains newline: {:?}",
                st.kind(),
                t.role,
                t.text
            );
            assert!(t.x >= 0.0 && t.x + t.max_width <= 1920.0, "{:?} text {:?} x={} w={}", st.kind(), t.role, t.x, t.max_width);
        }
    }
}

fn all_states() -> Vec<CampState> {
    let new = |k, s| CampState::new(k, s);
    vec![
        new(CampScreenKind::Item, CampSnapshot::Item(sample_item())),
        new(CampScreenKind::Equip, CampSnapshot::Equip(sample_equip())),
        new(CampScreenKind::Persona, CampSnapshot::Persona(sample_persona())),
        new(CampScreenKind::Status, CampSnapshot::Status(sample_status())),
        new(CampScreenKind::Quest, CampSnapshot::Quest(sample_quest())),
        new(CampScreenKind::Commu, CampSnapshot::Commu(sample_commu())),
        new(CampScreenKind::Calendar, CampSnapshot::Calendar(sample_calendar())),
    ]
}

fn area(p: &p3r_ui::SceneItem) -> f32 {
    p.indices
        .chunks(3)
        .map(|t| {
            let [a, b, c] = [0, 1, 2].map(|i| p.vertices[t[i] as usize].pos);
            ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.0
        })
        .sum()
}

#[test]
fn nothing_large_is_drawn_over_makoto() {
    // The old screens put a dark panel of 790,000 square pixels in front of him.
    for st in all_states() {
        let sc = camp_scene(&st, &test_plg()).unwrap();
        // The Quest board is the exception: it lies beside his face, as in the game (footage frame 4700).
        for s in sc.shapes.iter().filter(|s| !(st.kind() == CampScreenKind::Quest && s.name.starts_with("board"))) {
            assert!(area(s) < 130_000.0, "{:?}: {} covers {}", st.kind(), s.name, area(s));
        }
        assert!(!sc.under.is_empty(), "{:?}: no planes behind him", st.kind());
    }
}

#[test]
fn exactly_one_row_is_white_and_edged_in_red() {
    for st in all_states() {
        let sc = camp_scene(&st, &test_plg()).unwrap();
        let n = |name: &str| sc.shapes.iter().filter(|s| s.name == name).count();
        let want = usize::from(st.kind() != CampScreenKind::Calendar);
        assert_eq!((n("focus"), n("focus_edge")), (want, want), "{:?}", st.kind());
    }
}

#[test]
fn the_selected_row_shows_its_whole_text_below_the_list() {
    let long = "a long clipboard entry that no single row could ever show in full, with the part that matters at the very end: XYZZY";
    let mut s = sample_item();
    s.clipboard[0].preview = long.into();
    let st = CampState::new(CampScreenKind::Item, CampSnapshot::Item(s));
    let sc = camp_scene(&st, &test_plg()).unwrap();
    let info: Vec<&str> = sc.texts.iter().filter(|t| t.role == "camp_info").map(|t| t.text.as_str()).collect();
    assert!(info.len() > 1 && info.join(" ").ends_with("XYZZY"), "{info:?}");
}

#[test]
fn a_list_longer_than_the_screen_gets_a_scrollbar_that_moves() {
    let mut s = sample_item();
    s.clipboard = (0..40).map(|i| ClipboardEntry { id: i.to_string(), preview: format!("clip {i}") }).collect();
    let mut st = CampState::new(CampScreenKind::Item, CampSnapshot::Item(s));
    let top = |st: &CampState| {
        let sc = camp_scene(st, &test_plg()).unwrap();
        sc.shapes.iter().find(|s| s.name == "scroll_thumb").expect("a thumb").vertices[0].pos[1]
    };
    let a = top(&st);
    st.apply(CampEvent::Last);
    assert!(top(&st) > a + 50.0);
    let rows = camp_scene(&st, &test_plg()).unwrap().texts.iter().filter(|t| t.role == "camp_row_left").count();
    assert_eq!(rows, p3r_ui::camp::layout::visible_rows(CampScreenKind::Item));
}

#[test]
fn every_month_fits_above_the_guide_line() {
    use p3r_ui::camp::layout::day_rect;
    for year in 2026..2029 {
        for month in 1..=12u8 {
            for day in 1..=p3r_actions::camp::days_in_month(year, month) {
                let [x, y, w, h] = day_rect(year, month, day);
                assert!(x >= 0.0 && x + w <= 1130.0 && y + h <= 1010.0, "{year}-{month}-{day}: {x} {y}");
            }
        }
    }
    // August 2026 starts on a Saturday: six weeks.
    assert!(day_rect(2026, 8, 31)[1] > day_rect(2026, 8, 30)[1]);
}

fn window(id: u64, ws: u64, place: Option<(u16, u16)>) -> NiriWindow {
    NiriWindow { id, title: format!("Window {id}"), app_id: "firefox".into(), workspace_id: Some(ws), is_focused: id == 1, place, size: (952, 1008), pid: None }
}

fn workspace(id: u64) -> NiriWorkspace {
    NiriWorkspace { id, idx: id as u8, name: None, output: None, is_active: id == 1, is_focused: id == 1, window_count: 0, front: None }
}

/// The seven screens holding `n` of everything.
fn filled(n: usize) -> Vec<CampState> {
    let file = |i: usize| RecentFile { name: format!("a rather long file name number {i}.tar.gz"), path: format!("/home/u/{i}"), folder: "Downloads".into(), size: None };
    let files = || (0..n).map(file).collect::<Vec<_>>();
    let mut item = sample_item();
    item.clipboard = (0..n).map(|i| ClipboardEntry { id: i.to_string(), preview: format!("clip {i}") }).collect();
    item.recent_files = files();
    item.folders = [files(), files(), files(), files()];
    let mut quest = sample_quest();
    quest.tasks = (0..n).map(|i| QuestTask { id: i.to_string(), title: format!("task {i}"), detail: "why ".repeat(80), done: i % 2 == 0 }).collect();
    let mut commu = sample_commu();
    commu.bluetooth = (0..n).map(|i| BluetoothDevice { mac: format!("{i}"), name: format!("Headset {i}"), connected: false, paired: true, battery: None, sort: String::new() }).collect();
    let mut cal = sample_calendar();
    cal.notes = (0..n).map(|i| CalendarNote { date: format!("2026-12-{:02}", 9 + i % 20), title: format!("Appointment {i} with a long name that goes on"), category: "X".into(), ..Default::default() }).collect();
    let persona = PersonaSnapshot { windows: (1..=n as u64).map(|i| window(i, 1 + i % 7, (i % 5 != 0).then_some((i as u16, 1)))).collect(), workspaces: (1..=n as u64).map(workspace).collect() };
    let mut status = sample_status();
    if n == 0 {
        (status.swap_total_mib, status.net_bytes, status.gpu_mhz) = (0, None, None);
        status.disks.clear();
    }
    let new = |k, s| CampState::new(k, s);
    vec![
        new(CampScreenKind::Item, CampSnapshot::Item(item)),
        new(CampScreenKind::Persona, CampSnapshot::Persona(persona)),
        new(CampScreenKind::Status, CampSnapshot::Status(status)),
        new(CampScreenKind::Quest, CampSnapshot::Quest(quest)),
        new(CampScreenKind::Commu, CampSnapshot::Commu(commu)),
        new(CampScreenKind::Calendar, CampSnapshot::Calendar(cal)),
    ]
}

#[test]
fn every_page_stays_on_the_screen_and_off_the_guide_with_nothing_one_and_twenty() {
    for n in [0, 1, 20] {
        for mut st in filled(n) {
            for tab in 0..st.tabs().len() {
                if st.kind() != CampScreenKind::Calendar {
                    st.apply(CampEvent::SelectTab(tab));
                }
                for last in [false, true] {
                    if last && st.kind() != CampScreenKind::Calendar {
                        st.apply(CampEvent::Last);
                    }
                    let sc = camp_scene(&st, &test_plg()).unwrap();
                    for t in sc.texts.iter() {
                        let (r, b) = (t.x + t.max_width, t.y + t.h);
                        assert!(t.x >= 0.0 && t.y >= 0.0 && r <= 1920.0 && b <= 1070.0, "{:?} {n}: {} at {} {} to {r} {b}", st.kind(), t.role, t.x, t.y);
                    }
                }
            }
        }
    }
}

#[test]
fn the_item_screen_opens_the_file_of_the_page_it_shows() {
    let mut s = sample_item();
    s.folders[2] = vec![RecentFile { name: "shot.png".into(), path: "/shots/shot.png".into(), folder: "Screenshots".into(), size: None }];
    let mut st = CampState::new(CampScreenKind::Item, CampSnapshot::Item(s));
    st.apply(CampEvent::SelectTab(4));
    assert_eq!((st.tabs()[4], st.row_count()), ("Screenshots", 1));
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::OpenFile("/shots/shot.png".into())));
    st.apply(CampEvent::SelectTab(5));
    assert_eq!((st.row_count(), st.apply(CampEvent::Confirm)), (0, CampOutcome::None));
}

#[test]
fn a_paired_device_follows_the_saved_networks() {
    let mut st = CampState::new(CampScreenKind::Commu, CampSnapshot::Commu(sample_commu()));
    assert_eq!(st.row_count(), 4); // Wi-Fi, one network, one headset, the rest of the settings
    st.apply(CampEvent::Down);
    assert!(matches!(st.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::SetConnectionActive { .. })));
    st.apply(CampEvent::Down);
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::SetBluetooth { mac: "AA:BB:CC:11:22:33".into(), connect: true }));
}

#[test]
fn the_map_shows_the_chosen_window_among_the_others() {
    let s = PersonaSnapshot { windows: vec![window(1, 1, Some((2, 1))), window(2, 1, Some((1, 1))), window(3, 1, Some((1, 2))), window(4, 2, None)], workspaces: vec![workspace(1), workspace(2)] };
    let mut st = CampState::new(CampScreenKind::Persona, CampSnapshot::Persona(s));
    let tiles = |st: &CampState| camp_scene(st, &test_plg()).unwrap().shapes.into_iter().filter(|s| s.name == "map_window").map(|s| (s.vertices[0].pos, s.vertices[0].rgba)).collect::<Vec<_>>();
    let white = |t: &[([f32; 2], [u8; 4])]| t.iter().position(|t| t.1 == [255; 4]).unwrap();
    let t = tiles(&st);
    assert_eq!(t.len(), 4);
    // Columns from left to right: windows 2 and 3 share the first, window 1 is right of them.
    assert_eq!(white(&t), 2);
    assert!(t[0].0[0] == t[1].0[0] && t[1].0[1] > t[0].0[1] && t[2].0[0] > t[0].0[0]);
    st.apply(CampEvent::Down);
    assert_eq!(white(&tiles(&st)), 0);
}

#[test]
fn the_calendar_names_the_next_two_notes_and_then_the_moon() {
    let titles = |cal: CalendarSnapshot| {
        let st = CampState::new(CampScreenKind::Calendar, CampSnapshot::Calendar(cal));
        camp_scene(&st, &test_plg()).unwrap().texts.into_iter().filter(|t| t.role.starts_with("coming")).map(|t| t.text).collect::<Vec<_>>()
    };
    let mut cal = sample_calendar(); // today is 8 December; its only note is today's
    assert_eq!(titles(cal.clone())[..2], ["New moon", "12/9, tomorrow"]);
    let note = |d: &str, t: &str| CalendarNote { date: d.into(), title: t.into(), ..Default::default() };
    cal.notes = vec![note("2027-01-02", "Later"), note("2026-12-10", "Exam")];
    assert_eq!(titles(cal), ["Exam", "12/10, in 2 days", "Later", "1/2, in 25 days"]);
}

#[test]
fn bluetooth_lists_only_the_owners_devices_until_a_search() {
    let dev = |name: &str, paired, connected| BluetoothDevice { mac: name.into(), name: name.into(), connected, paired, battery: None, sort: String::new() };
    let mut snap = sample_equip();
    snap.bluetooth = vec![dev("Keyboard", true, true), dev("Phone", true, false), dev("Neighbour", false, false)];
    let mut st = CampState::new(CampScreenKind::Equip, CampSnapshot::Equip(snap));
    st.apply(CampEvent::SelectTab(2));
    assert_eq!(st.row_count(), 3, "two devices and the search");
    st.apply(CampEvent::SelectRow(2));
    let search = CampCommand::SearchBluetooth;
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::Run(search.clone()));

    // While it runs the keys still move, and no second slow command starts.
    st.set_busy(Some(search));
    st.apply(CampEvent::SelectRow(0));
    assert_eq!(st.selected(), 0);
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::None);
    assert_eq!(st.apply(CampEvent::Back), CampOutcome::Back);

    st.set_busy(None);
    assert_eq!(st.row_count(), 4);
    st.apply(CampEvent::SelectRow(2));
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::PairBluetooth("Neighbour".into())));
}

#[test]
fn what_waits_for_another_device_never_runs_in_the_drawing_loop() {
    for c in [CampCommand::SetBluetooth { mac: "x".into(), connect: true }, CampCommand::Forget { name: "x".into(), uuid: "x".into() }, CampCommand::ConnectWifi(p3r_actions::camp::WifiJoin { ssid: "x".into(), security: "OPEN".into(), saved: None, password: None }), CampCommand::SetConnectionActive { name: "x".into(), uuid: "x".into(), up: true }, CampCommand::Refresh { rescan_wifi: true }] {
        assert!(c.is_slow(), "{c:?}");
    }
    assert!(!CampCommand::SetVolume(5).is_slow());
}

#[test]
fn a_task_is_removed_with_del_pressed_twice() {
    let quest = || CampState::new(CampScreenKind::Quest, CampSnapshot::Quest(sample_quest()));
    let mut st = quest();
    assert_eq!((st.apply(CampEvent::Delete), st.asks_to_remove()), (CampOutcome::None, true));
    assert_eq!(st.apply(CampEvent::Delete), CampOutcome::Run(CampCommand::RemoveQuestTask("q1".into())));
    assert!(!st.asks_to_remove());
    // Anything else in between takes the question back.
    let mut st = quest();
    st.apply(CampEvent::Delete);
    st.apply(CampEvent::Up);
    assert_eq!((st.asks_to_remove(), st.apply(CampEvent::Delete)), (false, CampOutcome::None));
    assert_eq!((st.apply(CampEvent::Back), st.asks_to_remove()), (CampOutcome::None, false), "Esc only answers no");
    // Services are not removed.
    st.apply(CampEvent::NextTab);
    assert_eq!((st.apply(CampEvent::Delete), st.apply(CampEvent::Delete), st.asks_to_remove()), (CampOutcome::None, CampOutcome::None, false));
}

#[test]
fn enter_goes_into_the_day_and_ticks_a_task_off() {
    let mut cal = sample_calendar();
    cal.notes = vec![
        CalendarNote { date: "2026-12-08".into(), title: "Exam".into(), time: "14:00".into(), ..Default::default() },
        CalendarNote { title: "Water".into(), task: Some("todo:0:Water".into()), ..Default::default() },
    ];
    let mut st = CampState::new(CampScreenKind::Calendar, CampSnapshot::Calendar(cal));
    assert_eq!((st.apply(CampEvent::Confirm), st.cal_line()), (CampOutcome::None, Some(1)), "the open task");
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::ToggleQuestTask("todo:0:Water".into())));
    st.apply(CampEvent::Up);
    assert_eq!((st.apply(CampEvent::Confirm), st.cal_selected_day()), (CampOutcome::None, 8), "an event has nothing to tick");
    // Escape goes back to the month first, then out.
    assert_eq!((st.apply(CampEvent::Back), st.cal_line()), (CampOutcome::None, None));
    assert_eq!(st.apply(CampEvent::Back), CampOutcome::Back);
    // Another day leaves the list, and an empty day has none.
    st.apply(CampEvent::Confirm);
    st.apply(CampEvent::Right);
    assert_eq!((st.cal_line(), st.cal_selected_day()), (None, 9));
    st.apply(CampEvent::Confirm);
    assert_eq!(st.cal_line(), None);
    assert_eq!(st.apply(CampEvent::Refresh), CampOutcome::Run(CampCommand::SyncCalendar { asked: true }));
    assert!(CampCommand::SyncCalendar { asked: false }.is_slow());
}

#[test]
fn a_full_day_keeps_the_chosen_line_in_sight() {
    let mut cal = sample_calendar();
    cal.notes = (0..12).map(|i| CalendarNote { date: "2026-12-08".into(), title: format!("Entry {i:02} with a long name that will not fit on a single line of it"), time: format!("{:02}:00", 8 + i), detail: "Room".into(), ..Default::default() }).collect();
    let mut st = CampState::new(CampScreenKind::Calendar, CampSnapshot::Calendar(cal));
    st.apply(CampEvent::Confirm);
    for i in 0..12 {
        let sc = camp_scene(&st, &test_plg()).unwrap();
        let mine = sc.texts.iter().filter(|t| t.role == "cal_agenda_item").collect::<Vec<_>>();
        assert!(mine.iter().any(|t| t.text.starts_with(&format!("Entry {i:02}"))), "line {i}");
        assert!(mine.iter().all(|t| t.y >= 660.0 && t.y + t.h <= 920.0));
        st.apply(CampEvent::Down);
    }
}

/// Displays with a laptop at 80 % and a monitor at 40 %.
fn two_screens() -> CampState {
    use p3r_actions::displays::{Mode, Screen};
    let mode = |width, height, mhz| Mode { width, height, mhz };
    let screen = |name: &str, modes: Vec<Mode>, level| Screen {
        name: name.into(),
        label: name.into(),
        id: format!("id {name}"),
        mode: modes.first().copied(),
        modes,
        scale: 100,
        pos: (0, 0),
        width: 1920,
        level: Some(level),
        vrr: None,
    };
    let mut snap = sample_equip();
    snap.display = Ok(DisplayState {
        brightness_pct: Some(80),
        screens: vec![
            screen("eDP-1", vec![mode(1920, 1080, 144_000), mode(1920, 1080, 60_000)], 80_000),
            screen("HDMI-A-1", vec![mode(1920, 1080, 60_000), mode(1920, 1080, 119_982), mode(1280, 720, 60_000)], 40_000),
        ],
        ..Default::default()
    });
    let mut st = CampState::new(CampScreenKind::Equip, CampSnapshot::Equip(snap));
    st.apply(CampEvent::SelectTab(1));
    st
}

fn on(st: &mut CampState, row: DisplayRow) {
    let i = st.display_rows().iter().position(|r| *r == row).unwrap();
    st.apply(CampEvent::SelectRow(i));
}

#[test]
fn dimming_all_screens_keeps_their_shares() {
    let mut st = two_screens();
    assert_eq!(st.apply(CampEvent::Left), CampOutcome::Run(CampCommand::SetBrightness(75)));
    for want in [70, 65, 60, 55, 50, 45, 40] {
        assert_eq!(st.apply(CampEvent::Left), CampOutcome::Run(CampCommand::SetBrightness(want)), "a second press counts before the first has run");
    }
    let pct: Vec<_> = st.display().unwrap().screens.iter().map(|s| s.percent()).collect();
    assert_eq!(pct, [Some(40), Some(20)]);
    on(&mut st, DisplayRow::Screen);
    st.apply(CampEvent::Right);
    on(&mut st, DisplayRow::Brightness);
    assert_eq!(st.apply(CampEvent::Right), CampOutcome::Run(CampCommand::SetScreenBrightness { id: "id HDMI-A-1".into(), pct: 25 }));
    assert_eq!(st.display().unwrap().brightness_pct, Some(40));
}

#[test]
fn a_new_mode_is_chosen_with_the_arrows_tried_with_enter_and_kept_only_on_a_second_enter() {
    let mut st = two_screens();
    on(&mut st, DisplayRow::Screen);
    st.apply(CampEvent::Right);
    on(&mut st, DisplayRow::Rate);
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::None, "nothing chosen yet");
    assert_eq!(st.apply(CampEvent::Right), CampOutcome::None, "an arrow alone changes no screen");
    on(&mut st, DisplayRow::Scale);
    st.apply(CampEvent::Right);
    let CampOutcome::Run(CampCommand::TryScreen { name, mode, scale, .. }) = st.apply(CampEvent::Confirm) else { panic!() };
    assert_eq!((name.as_str(), mode.unwrap().mhz, scale), ("HDMI-A-1", 119_982, 125));

    st.set_trial(Some(15));
    for ev in [CampEvent::Left, CampEvent::Down, CampEvent::NextTab, CampEvent::SelectRow(0), CampEvent::Refresh] {
        assert_eq!(st.apply(ev), CampOutcome::None);
    }
    assert_eq!(st.tab(), 1);
    assert_eq!(st.apply(CampEvent::Back), CampOutcome::Run(CampCommand::TakeBackScreen));
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::KeepScreen));
    st.set_trial(None);
    assert!(!st.has_wish());
    assert_eq!(st.apply(CampEvent::Back), CampOutcome::Back);
}

#[test]
fn another_resolution_takes_a_rate_it_has() {
    let mut st = two_screens();
    on(&mut st, DisplayRow::Screen);
    st.apply(CampEvent::Right);
    on(&mut st, DisplayRow::Rate);
    st.apply(CampEvent::Right);
    on(&mut st, DisplayRow::Size);
    st.apply(CampEvent::Left);
    assert_eq!(st.wished().unwrap().0.unwrap().to_niri(), "1280x720@60.000");
    // Another screen starts from what it shows, not from what was chosen for this one.
    on(&mut st, DisplayRow::Screen);
    st.apply(CampEvent::Left);
    assert!(!st.has_wish());
}

#[test]
fn equip_only_switches_the_night_light_and_says_when_and_how_warm_it_is() {
    use p3r_actions::displays::Night;
    let mut st = two_screens();
    on(&mut st, DisplayRow::Night);
    for (ev, is) in [(CampEvent::Confirm, true), (CampEvent::Left, false), (CampEvent::Right, true)] {
        assert_eq!(st.apply(ev), CampOutcome::Run(CampCommand::SetNight(Night { on: is, ..Night::default() })));
    }
    let info = camp_scene(&st, &test_plg()).unwrap().texts.into_iter().map(|t| t.text).collect::<Vec<_>>().join(" ");
    assert!(info.contains("all day") && info.contains("4500 K"), "{info}");
}

#[test]
fn an_item_page_that_is_still_reading_does_not_say_that_there_is_nothing() {
    let mut st = CampState::new(CampScreenKind::Item, CampSnapshot::Item(Default::default()));
    let words = |st: &CampState| camp_scene(st, &test_plg()).unwrap().texts.iter().filter(|t| t.role == "camp_empty").map(|t| t.text.clone()).collect::<Vec<_>>();
    assert_eq!(words(&st), ["Nothing has been copied yet"]);
    st.set_loading(true);
    assert_eq!(words(&st), ["Looking…"]);
    st.update_snapshot(CampSnapshot::Item(sample_item()));
    assert!(words(&st).is_empty());
}

#[test]
fn a_microphone_is_chosen_muted_and_turned_up_like_an_output() {
    let mut e = CampState::new(CampScreenKind::Equip, CampSnapshot::Equip(sample_equip()));
    // Master volume, two outputs, the microphone.
    for _ in 0..3 {
        e.apply(CampEvent::Down);
    }
    assert_eq!(e.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::SetDefaultMic(79)));
    assert_eq!(e.apply(CampEvent::Mute), CampOutcome::Run(CampCommand::ToggleSinkMute(79)));
    assert_eq!(e.apply(CampEvent::Right), CampOutcome::Run(CampCommand::SetSinkVolume { id: 79, pct: 79 }));
    assert_eq!(e.row_count(), 4, "how loud the menu is, is Config's to say");
}

#[test]
fn on_the_day_of_the_full_moon_the_calendar_says_so_in_plain_words() {
    let moon = |day| {
        let mut cal = sample_calendar();
        cal.today.day = day;
        let st = CampState::new(CampScreenKind::Calendar, CampSnapshot::Calendar(cal));
        let words: Vec<_> = camp_scene(&st, &test_plg()).unwrap().texts.iter().filter(|t| t.role.starts_with("cal_moon") && t.role != "cal_moon_name").map(|t| t.text.clone()).collect();
        words.join(" ")
    };
    assert_eq!(moon(24), "Full moon tonight");
    assert_eq!(moon(23), "Full moon in day");
    assert_eq!(moon(20), "Full moon in days");
}

#[test]
fn a_volume_counts_from_what_was_asked_for_and_not_from_what_was_read_last() {
    let mut equip = CampState::new(CampScreenKind::Equip, CampSnapshot::Equip(sample_equip()));
    for pct in [65, 70, 75] {
        let CampOutcome::Run(cmd) = equip.apply(CampEvent::Right) else { panic!("no command") };
        assert_eq!(cmd, CampCommand::SetVolume(pct));
        equip.expect_sound(&cmd);
    }
    let sound = |e: &CampState| match e.snapshot() {
        CampSnapshot::Equip(s) => (s.audio.clone().unwrap(), s.sinks.clone()),
        _ => unreachable!(),
    };
    let (master, sinks) = sound(&equip);
    assert_eq!(sinks.iter().find(|k| k.is_default).unwrap().volume_pct, Some(75), "one output, one volume");
    assert!(!master.muted);
    equip.expect_sound(&CampCommand::ToggleMute);
    assert!(sound(&equip).0.muted && sound(&equip).1.iter().find(|k| k.is_default).unwrap().muted);

    // Another output: its own volume is the master one now, and the page says that something was put on.
    let (before, other) = (equip.equipped(), sinks.iter().find(|k| !k.is_default).unwrap().clone());
    equip.expect_sound(&CampCommand::SetDefaultSink(other.id));
    let (master, sinks) = sound(&equip);
    assert_eq!((master.sink_name, Some(master.volume_pct), master.muted), (other.name, other.volume_pct, false));
    assert_eq!(sinks.iter().filter(|k| k.is_default).count(), 1);
    assert_eq!(equip.equipped(), before + 1);
}

#[test]
fn a_workspace_shows_its_programs_in_its_row_and_stands_large_below_the_list() {
    let s = PersonaSnapshot { windows: vec![window(1, 1, Some((1, 1))), window(2, 1, Some((2, 1))), window(3, 2, None)], workspaces: vec![workspace(1), workspace(2)] };
    let mut st = CampState::new(CampScreenKind::Persona, CampSnapshot::Persona(s));
    st.apply(CampEvent::SelectTab(1));
    st.apply(CampEvent::SelectRow(1));
    let sc = camp_scene(&st, &test_plg()).unwrap();
    let row = p3r_ui::camp::layout::row_rect(CampScreenKind::Persona, 1);
    let in_row = sc.icons.iter().filter(|i| i.centre[1] > row[1] && i.centre[1] < row[1] + row[3]).count();
    assert_eq!(in_row, 2, "the two programs of the first workspace");
    let list_end = p3r_ui::camp::layout::row_rect(CampScreenKind::Persona, p3r_ui::camp::layout::visible_rows(CampScreenKind::Persona) - 1);
    let floors: Vec<_> = sc.shapes.iter().filter(|s| s.name == "map_floor").map(|s| s.vertices.iter().map(|v| v.pos[1]).fold(f32::MAX, f32::min)).collect();
    assert_eq!(floors.len(), 2);
    assert!(floors.iter().all(|y| *y >= list_end[1] + list_end[3]), "the map never lies over the list");
}

#[test]
fn the_trail_of_tasks_stands_only_with_the_tasks() {
    let mut st = CampState::new(CampScreenKind::Quest, CampSnapshot::Quest(sample_quest()));
    let trail = |st: &CampState| camp_scene(st, &test_plg()).unwrap().texts.iter().any(|t| t.role == "quest_done");
    assert!(trail(&st));
    st.apply(CampEvent::SelectTab(1));
    assert!(!trail(&st));
}
