use p3r_actions::camp::{
    AudioSink, BluetoothDevice, CalendarDate, CalendarNote, CalendarSnapshot, ClipboardEntry,
    CommuSnapshot, DiskUsage, EquipSnapshot, ItemSnapshot, NiriWindow, NiriWorkspace,
    PersonaSnapshot, QuestSnapshot, QuestTask, RecentFile, SavedConnection, StatusSnapshot,
    UserService, WifiAp,
};
use p3r_actions::settings::{AudioState, DisplayState, PowerState};
use p3r_data::Plg;
use p3r_ui::{
    camp_scene, CampCommand, CampEvent, CampOutcome, CampScreenKind, CampSnapshot, CampState,
    MotionMode, RootEntry,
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
        "QUEST".to_string(),
        "COMMU".to_string(),
    ];
    for m in 1..=12 {
        names.push(format!("CALENDAR{m}"));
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
            folder: "Documents".into(),
        }],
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
                is_default: true,
            },
            AudioSink {
                id: 61,
                name: "Headphones".into(),
                volume_pct: Some(80),
                muted: false,
                is_default: false,
            },
        ],
        display: Ok(DisplayState {
            brightness_pct: Some(70),
            outputs: vec!["eDP-1 (1920x1080)".into()],
        }),
        bluetooth: vec![BluetoothDevice {
            mac: "AA:BB:CC:11:22:33".into(),
            name: "Sony WH-1000XM5".into(),
            connected: false,
        }],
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
        }],
        workspaces: vec![NiriWorkspace {
            id: 1,
            idx: 1,
            name: Some("dev".into()),
            output: Some("eDP-1".into()),
            is_active: true,
            is_focused: true,
            window_count: 1,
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
        gpu_note: "Intel Iris Xe (iGPU active · dGPU isolated)".into(),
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
        }],
        wifi_aps: vec![WifiAp {
            in_use: true,
            ssid: "HomeWiFi".into(),
            signal: 86,
            security: "WPA2".into(),
        }],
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
        }],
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
    let mut item = CampState::new(CampScreenKind::Item, CampSnapshot::Item(sample_item()), MotionMode::Balanced);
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

    let mut persona = CampState::new(CampScreenKind::Persona, CampSnapshot::Persona(sample_persona()), MotionMode::Balanced);
    assert_eq!(persona.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::FocusWindow(42)));
    assert_eq!(persona.apply(CampEvent::NextTab), CampOutcome::None);
    assert_eq!(persona.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::ToggleOverview));
    assert_eq!(persona.apply(CampEvent::Down), CampOutcome::None);
    assert_eq!(persona.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::FocusWorkspace(1)));

    let mut quest = CampState::new(CampScreenKind::Quest, CampSnapshot::Quest(sample_quest()), MotionMode::Balanced);
    assert_eq!(quest.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::ToggleQuestTask("q1".into())));
    assert_eq!(quest.apply(CampEvent::NextTab), CampOutcome::None);
    assert_eq!(quest.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::RestartUserService("pipewire.service".into())));
}

#[test]
fn equip_status_commu_and_calendar_state_transitions() {
    let mut equip = CampState::new(CampScreenKind::Equip, CampSnapshot::Equip(sample_equip()), MotionMode::Balanced);
    assert_eq!(equip.apply(CampEvent::Right), CampOutcome::Run(CampCommand::SetVolume(65)));
    assert_eq!(equip.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::ToggleMute));
    equip.apply(CampEvent::Down);
    equip.apply(CampEvent::Down); // Sink index 1 -> Headphones id 61
    assert_eq!(equip.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::SetDefaultSink(61)));
    equip.apply(CampEvent::NextTab); // Displays
    assert_eq!(equip.apply(CampEvent::Left), CampOutcome::Run(CampCommand::SetBrightness(65)));
    equip.apply(CampEvent::Down); // Motion Budget
    assert_eq!(equip.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::SetMotionMode(MotionMode::Reduced)));
    equip.apply(CampEvent::NextTab); // Bluetooth
    assert_eq!(
        equip.apply(CampEvent::Confirm),
        CampOutcome::Run(CampCommand::SetBluetooth {
            mac: "AA:BB:CC:11:22:33".into(),
            connect: true
        })
    );

    let mut status = CampState::new(CampScreenKind::Status, CampSnapshot::Status(sample_status()), MotionMode::Balanced);
    assert_eq!(status.apply(CampEvent::Right), CampOutcome::Run(CampCommand::SetPowerProfile("performance".into())));
    assert_eq!(status.apply(CampEvent::Refresh), CampOutcome::Run(CampCommand::Refresh { rescan_wifi: false }));

    let mut commu = CampState::new(CampScreenKind::Commu, CampSnapshot::Commu(sample_commu()), MotionMode::Balanced);
    assert_eq!(commu.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::SetWifi(false)));
    commu.apply(CampEvent::Down);
    assert_eq!(
        commu.apply(CampEvent::Confirm),
        CampOutcome::Run(CampCommand::SetConnectionActive {
            name: "HomeWiFi".into(),
            up: false
        })
    );
    assert_eq!(
        commu.apply(CampEvent::Refresh),
        CampOutcome::Run(CampCommand::Refresh { rescan_wifi: true })
    );

    let mut cal = CampState::new(CampScreenKind::Calendar, CampSnapshot::Calendar(sample_calendar()), MotionMode::Balanced);
    assert_eq!((cal.cal_view_year(), cal.cal_view_month(), cal.cal_selected_day()), (2026, 12, 8));
    cal.apply(CampEvent::NextTab);
    assert_eq!((cal.cal_view_year(), cal.cal_view_month()), (2027, 1));
    cal.apply(CampEvent::First);
    assert_eq!((cal.cal_view_year(), cal.cal_view_month(), cal.cal_selected_day()), (2026, 12, 8));
    assert_eq!(cal.apply(CampEvent::Back), CampOutcome::Back);
}

#[test]
fn camp_scene_builds_clean_single_line_layout_for_all_seven_screens() {
    let plg = test_plg();
    let states = [
        CampState::new(CampScreenKind::Item, CampSnapshot::Item(sample_item()), MotionMode::Balanced),
        CampState::new(CampScreenKind::Equip, CampSnapshot::Equip(sample_equip()), MotionMode::Balanced),
        CampState::new(CampScreenKind::Persona, CampSnapshot::Persona(sample_persona()), MotionMode::Balanced),
        CampState::new(CampScreenKind::Status, CampSnapshot::Status(sample_status()), MotionMode::Balanced),
        CampState::new(CampScreenKind::Quest, CampSnapshot::Quest(sample_quest()), MotionMode::Balanced),
        CampState::new(CampScreenKind::Commu, CampSnapshot::Commu(sample_commu()), MotionMode::Balanced),
        CampState::new(CampScreenKind::Calendar, CampSnapshot::Calendar(sample_calendar()), MotionMode::Balanced),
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
