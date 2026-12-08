use p3r_actions::settings::{
    AudioState, DisplayState, InputState, NetworkState, PowerState, SettingsSnapshot,
};
use p3r_data::{Plg, UiLayout};
use p3r_ui::{
    config_scene, shortcuts_scene, ConfigCommand, ConfigData, ConfigEvent, ConfigGroup,
    ConfigOutcome, ConfigState, SceneError,
};

fn ok_snapshot() -> SettingsSnapshot {
    SettingsSnapshot {
        audio: Ok(AudioState {
            volume_pct: 65,
            muted: false,
            sink_name: "Built-in Audio Analog Stereo".into(),
        }),
        display: Ok(DisplayState {
            brightness_pct: Some(80),
            outputs: vec!["eDP-1 (1920x1080)".into()],
        }),
        network: Ok(NetworkState {
            wifi_enabled: Some(true),
            active_connections: vec!["HomeWiFi (802-11-wireless: wlan0)".into()],
        }),
        power: Ok(PowerState {
            profile: Some("balanced".into()),
            choices: vec![
                "low-power".into(),
                "balanced".into(),
                "performance".into(),
            ],
            battery_summary: Some("88% (Discharging)".into()),
        }),
        input: Ok(InputState {
            ime_status: "active".into(),
            keyboard_layout: "English (US)".into(),
        }),
    }
}

fn err_snapshot() -> SettingsSnapshot {
    SettingsSnapshot {
        audio: Err("wpctl not found".into()),
        display: Err("niri IPC unavailable".into()),
        network: Err("nmcli exited with 1".into()),
        power: Err("sysfs EACCES".into()),
        input: Err("keyboard-layouts missing".into()),
    }
}

fn poly(name: &str, min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> String {
    format!(
        r#"{{"Vertices":[{{"X":{min_x},"Y":{min_y},"Z":0.0}},{{"X":{max_x},"Y":{min_y},"Z":0.0}},{{"X":{min_x},"Y":{max_y},"Z":0.0}}],"Indices":[0,1,2],"Colors":[4294967295,4294967295,4294967295],"Name":"{name}","MinX":{min_x},"MinY":{min_y},"MaxX":{max_x},"MaxY":{max_y}}}"#
    )
}

fn config_data(include_config_poly: bool, include_info_row: bool) -> ConfigData {
    let mut polys = vec![
        poly("BlueBoard", -899.27734, 699.27734, -2197.287, 1197.2872),
        poly("WhiteBoard", -1.0606601, 2099.0605, -1.0606601, 555.0605),
    ];
    if include_config_poly {
        polys.push(poly("CONFIG", -27.53092, 1077.6632, -1.704895, 215.84886));
    }
    let plg_json = format!(
        r#"{{"exports":[{{"Type":"PlgAsset","Properties":{{"PlgData":{{"PlgDatas":[{}]}}}}}}]}}"#,
        polys.join(",")
    );
    let plg = Plg::from_json(plg_json.as_bytes()).unwrap();

    let rows = if include_info_row {
        r#""PLAYLIST_POS":{"X":-234.0,"Y":-90.0,"Angle":0.0,"Scale":1.0},"INFO_POS":{"X":-54.0,"Y":16.0,"Angle":0.0,"Scale":1.0}"#
    } else {
        r#""PLAYLIST_POS":{"X":-234.0,"Y":-90.0,"Angle":0.0,"Scale":1.0}"#
    };
    let layout_json = format!(r#"{{"exports":[{{"Type":"DataTable","Rows":{{{rows}}}}}]}}"#);
    let layout = UiLayout::from_json(layout_json.as_bytes()).unwrap();

    ConfigData { plg, layout }
}

#[test]
fn group_navigation_wraps_across_5_groups_and_escape_returns_back() {
    let mut state = ConfigState::new(ok_snapshot());
    assert_eq!(state.selected_group(), ConfigGroup::Audio);
    assert!(!state.in_detail());

    assert_eq!(state.apply(ConfigEvent::Up), ConfigOutcome::None);
    assert_eq!(state.selected_group(), ConfigGroup::Input);

    assert_eq!(state.apply(ConfigEvent::Down), ConfigOutcome::None);
    assert_eq!(state.selected_group(), ConfigGroup::Audio);

    for expected in [
        ConfigGroup::Display,
        ConfigGroup::Network,
        ConfigGroup::Power,
        ConfigGroup::Input,
        ConfigGroup::Audio,
    ] {
        assert_eq!(state.apply(ConfigEvent::Down), ConfigOutcome::None);
        assert_eq!(state.selected_group(), expected);
    }

    assert_eq!(state.apply(ConfigEvent::Back), ConfigOutcome::Back);

    let net_state = ConfigState::open_group(ok_snapshot(), ConfigGroup::Network);
    assert_eq!(net_state.selected_group(), ConfigGroup::Network);
    assert!(!net_state.in_detail());
}

#[test]
fn enter_opens_group_detail_and_escape_returns_to_group_list() {
    let mut state = ConfigState::new(ok_snapshot());
    state.apply(ConfigEvent::Down); // Display
    assert_eq!(state.selected_group(), ConfigGroup::Display);
    assert!(!state.in_detail());

    assert_eq!(state.apply(ConfigEvent::Confirm), ConfigOutcome::None);
    assert!(state.in_detail());

    // Up/Down inside detail must not switch groups.
    assert_eq!(state.apply(ConfigEvent::Down), ConfigOutcome::None);
    assert_eq!(state.selected_group(), ConfigGroup::Display);

    assert_eq!(state.apply(ConfigEvent::Back), ConfigOutcome::None);
    assert!(!state.in_detail());

    // Right also opens detail.
    assert_eq!(state.apply(ConfigEvent::Right), ConfigOutcome::None);
    assert!(state.in_detail());
    assert_eq!(state.apply(ConfigEvent::Back), ConfigOutcome::None);
    assert!(!state.in_detail());
    assert_eq!(state.apply(ConfigEvent::Back), ConfigOutcome::Back);
}

#[test]
fn audio_left_right_steps_volume_clamped_0_to_150_and_enter_toggles_mute() {
    let mut state = ConfigState::new(ok_snapshot());
    state.apply(ConfigEvent::Confirm); // enter Audio detail

    assert_eq!(
        state.apply(ConfigEvent::Right),
        ConfigOutcome::Run(ConfigCommand::SetVolume(70))
    );
    assert_eq!(
        state.apply(ConfigEvent::Left),
        ConfigOutcome::Run(ConfigCommand::SetVolume(60))
    );
    assert_eq!(
        state.apply(ConfigEvent::Confirm),
        ConfigOutcome::Run(ConfigCommand::ToggleMute)
    );

    // Clamp at lower bound 0.
    let mut low = ok_snapshot();
    low.audio.as_mut().unwrap().volume_pct = 2;
    state.update_snapshot(low);
    assert_eq!(
        state.apply(ConfigEvent::Left),
        ConfigOutcome::Run(ConfigCommand::SetVolume(0))
    );

    // Clamp at upper bound 150.
    let mut high = ok_snapshot();
    high.audio.as_mut().unwrap().volume_pct = 148;
    state.update_snapshot(high);
    assert_eq!(
        state.apply(ConfigEvent::Right),
        ConfigOutcome::Run(ConfigCommand::SetVolume(150))
    );

    // Err branch: Left/Right -> None, Confirm -> Refresh.
    state.update_snapshot(err_snapshot());
    assert_eq!(state.apply(ConfigEvent::Left), ConfigOutcome::None);
    assert_eq!(state.apply(ConfigEvent::Right), ConfigOutcome::None);
    assert_eq!(
        state.apply(ConfigEvent::Confirm),
        ConfigOutcome::Run(ConfigCommand::Refresh)
    );
}

#[test]
fn display_left_right_steps_brightness_clamped_1_to_100() {
    let mut state = ConfigState::open_group(ok_snapshot(), ConfigGroup::Display);
    state.apply(ConfigEvent::Confirm);

    assert_eq!(
        state.apply(ConfigEvent::Left),
        ConfigOutcome::Run(ConfigCommand::SetBrightness(75))
    );
    assert_eq!(
        state.apply(ConfigEvent::Right),
        ConfigOutcome::Run(ConfigCommand::SetBrightness(85))
    );
    assert_eq!(
        state.apply(ConfigEvent::Confirm),
        ConfigOutcome::Run(ConfigCommand::Refresh)
    );

    // Clamp at 1..=100.
    let mut low = ok_snapshot();
    low.display.as_mut().unwrap().brightness_pct = Some(3);
    state.update_snapshot(low);
    assert_eq!(
        state.apply(ConfigEvent::Left),
        ConfigOutcome::Run(ConfigCommand::SetBrightness(1))
    );

    let mut high = ok_snapshot();
    high.display.as_mut().unwrap().brightness_pct = Some(98);
    state.update_snapshot(high);
    assert_eq!(
        state.apply(ConfigEvent::Right),
        ConfigOutcome::Run(ConfigCommand::SetBrightness(100))
    );

    // Missing brightness -> None on Left/Right.
    let mut none_b = ok_snapshot();
    none_b.display.as_mut().unwrap().brightness_pct = None;
    state.update_snapshot(none_b);
    assert_eq!(state.apply(ConfigEvent::Left), ConfigOutcome::None);
}

#[test]
fn network_enter_toggles_wifi() {
    let mut state = ConfigState::open_group(ok_snapshot(), ConfigGroup::Network);
    state.apply(ConfigEvent::Confirm);

    assert_eq!(
        state.apply(ConfigEvent::Confirm),
        ConfigOutcome::Run(ConfigCommand::SetWifi(false))
    );

    let mut off = ok_snapshot();
    off.network.as_mut().unwrap().wifi_enabled = Some(false);
    state.update_snapshot(off);
    assert_eq!(
        state.apply(ConfigEvent::Left),
        ConfigOutcome::Run(ConfigCommand::SetWifi(true))
    );
    assert_eq!(
        state.apply(ConfigEvent::Right),
        ConfigOutcome::Run(ConfigCommand::SetWifi(true))
    );

    // Unavailable Wi-Fi -> Refresh.
    let mut unknown = ok_snapshot();
    unknown.network.as_mut().unwrap().wifi_enabled = None;
    state.update_snapshot(unknown);
    assert_eq!(
        state.apply(ConfigEvent::Confirm),
        ConfigOutcome::Run(ConfigCommand::Refresh)
    );
}

#[test]
fn power_left_right_cycles_available_profiles_and_handles_empty_choices() {
    let mut state = ConfigState::open_group(ok_snapshot(), ConfigGroup::Power);
    state.apply(ConfigEvent::Confirm);

    // choices: ["low-power", "balanced", "performance"], current: "balanced"
    assert_eq!(
        state.apply(ConfigEvent::Right),
        ConfigOutcome::Run(ConfigCommand::SetPowerProfile("performance".into()))
    );
    assert_eq!(
        state.apply(ConfigEvent::Left),
        ConfigOutcome::Run(ConfigCommand::SetPowerProfile("low-power".into()))
    );

    // Wrap around from last to first and first to last.
    let mut perf = ok_snapshot();
    perf.power.as_mut().unwrap().profile = Some("performance".into());
    state.update_snapshot(perf);
    assert_eq!(
        state.apply(ConfigEvent::Right),
        ConfigOutcome::Run(ConfigCommand::SetPowerProfile("low-power".into()))
    );

    let mut lp = ok_snapshot();
    lp.power.as_mut().unwrap().profile = Some("low-power".into());
    state.update_snapshot(lp);
    assert_eq!(
        state.apply(ConfigEvent::Left),
        ConfigOutcome::Run(ConfigCommand::SetPowerProfile("performance".into()))
    );

    // Empty choices must never panic.
    let mut empty = ok_snapshot();
    empty.power.as_mut().unwrap().choices.clear();
    empty.power.as_mut().unwrap().profile = None;
    state.update_snapshot(empty);
    assert_eq!(state.apply(ConfigEvent::Right), ConfigOutcome::None);
    assert_eq!(state.apply(ConfigEvent::Left), ConfigOutcome::None);
    assert_eq!(
        state.apply(ConfigEvent::Confirm),
        ConfigOutcome::Run(ConfigCommand::Refresh)
    );
}

#[test]
fn config_scene_emits_config_polygons_info_line_and_5_rows() {
    let data = config_data(true, true);
    let mut state = ConfigState::new(ok_snapshot());

    let scene = config_scene(&state, &data).unwrap();

    // Polygons BlueBoard, WhiteBoard, CONFIG emitted cleanly at 1920x1080 without colliding with row 4.
    for poly_name in ["BlueBoard", "CONFIG"] {
        let item = scene
            .shapes
            .iter()
            .find(|s| s.name.contains(poly_name))
            .unwrap_or_else(|| panic!("missing polygon {poly_name}"));
        assert!(!item.vertices.is_empty());
        for v in &item.vertices {
            assert!(
                v.pos[0] >= 0.0 && v.pos[0] <= 1920.0 && v.pos[1] >= 0.0 && v.pos[1] <= 1080.0,
                "polygon {poly_name} vertex {:?} out of 1920x1080 canvas",
                v.pos
            );
        }
    }
    let config_poly = scene.shapes.iter().find(|s| s.name == "plg:CONFIG").unwrap();
    let config_min_y = config_poly.vertices.iter().map(|v| v.pos[1]).fold(f32::INFINITY, f32::min);
    assert!(config_min_y >= 850.0, "CONFIG must sit cleanly below row 4 (min_y={config_min_y})");

    let white_board = scene.shapes.iter().find(|s| s.name == "plg:WhiteBoard").unwrap();
    let (wb_x0, wb_x1, wb_y0, wb_y1) = white_board.vertices.iter().fold(
        (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY),
        |(x0, x1, y0, y1), v| (x0.min(v.pos[0]), x1.max(v.pos[0]), y0.min(v.pos[1]), y1.max(v.pos[1])),
    );
    assert!(wb_x0 <= 0.0 && wb_x1 >= 1920.0, "WhiteBoard x=[{wb_x0}, {wb_x1}] must span full width");
    assert!(wb_y0 >= 870.0 && wb_y0 <= 890.0 && wb_y1 >= 1080.0, "WhiteBoard y=[{wb_y0}, {wb_y1}] must anchor bottom band");

    // Top info line from INFO_POS.
    let info = scene
        .texts
        .iter()
        .find(|t| t.text == "Change the basic settings")
        .expect("missing top info TextRun");
    assert!(info.x >= 0.0 && info.y >= 0.0);

    // 5 category rows at frame-7950 measured positions.
    let rows: Vec<_> = scene
        .texts
        .iter()
        .filter(|t| t.role == "config_row")
        .collect();
    assert_eq!(rows.len(), 5);
    assert_eq!(
        rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(),
        vec!["Audio", "Display", "Network", "Power", "Input"]
    );
    assert!(rows[0].selected);
    assert_eq!(rows[0].color, [15, 22, 42, 255]);
    assert_eq!(rows[0].y, 219.0);
    assert!(!rows[1].selected);
    assert_eq!(rows[1].color, [101, 253, 252, 255]);
    assert_eq!(rows[1].y, 298.5);
    assert_eq!(rows[2].y, 375.0);
    assert_eq!(rows[3].y, 453.0);
    assert_eq!(rows[4].y, 531.0);

    // Selected row white bar + red stripe at measured frame 7950 Y coordinates.
    let stripe = scene
        .shapes
        .iter()
        .find(|s| s.name == "config:selected_stripe")
        .expect("missing selected_stripe");
    assert_eq!(stripe.vertices[0].pos[1], 193.5);
    assert_eq!(stripe.vertices[0].rgba, [250, 29, 73, 255]);

    let bar = scene
        .shapes
        .iter()
        .find(|s| s.name == "config:selected_bar")
        .expect("missing selected_bar");
    assert_eq!(bar.vertices[0].pos[1], 201.0);
    assert_eq!(bar.vertices[0].rgba, [255, 255, 255, 255]);

    // Every Err(...) branch renders inline without panicking across all 5 groups.
    state.update_snapshot(err_snapshot());
    for group in ConfigGroup::ALL {
        let err_state = ConfigState::open_group(err_snapshot(), group);
        let err_scene = config_scene(&err_state, &data).unwrap();
        assert!(
            err_scene.texts.iter().any(|t| t.role == "detail_error"),
            "group {group:?} Err branch must render inline detail_error text"
        );
    }

    // Shortcuts overlay reuses Config polygons and lists key bindings.
    let sc_shortcuts = shortcuts_scene(&data).unwrap();
    assert!(sc_shortcuts.shapes.iter().any(|s| s.name.contains("CONFIG")));
    assert!(!sc_shortcuts.texts.is_empty());

    // Missing polygon / missing INFO_POS return SceneError.
    let no_poly = config_data(false, true);
    assert_eq!(
        config_scene(&state, &no_poly).unwrap_err(),
        SceneError::MissingPolygon("CONFIG".into())
    );
    let no_info = config_data(true, false);
    assert_eq!(
        config_scene(&state, &no_info).unwrap_err(),
        SceneError::MissingRow("INFO_POS".into())
    );
}

#[test]
fn display_motion_budget_cycles_without_breaking_brightness() {
    use p3r_ui::MotionMode;
    let mut state = ConfigState::open_group(ok_snapshot(), ConfigGroup::Display);
    state.apply(ConfigEvent::Confirm); // enter Display detail -> row 0 (Brightness)
    assert_eq!(state.motion_mode(), MotionMode::Balanced);
    assert_eq!(state.apply(ConfigEvent::Down), ConfigOutcome::None); // row 1 (Motion Budget)
    assert_eq!(
        state.apply(ConfigEvent::Confirm),
        ConfigOutcome::Run(ConfigCommand::SetMotionMode(MotionMode::Reduced))
    );
    state.set_motion_mode(MotionMode::Reduced);
    assert_eq!(
        state.apply(ConfigEvent::Left),
        ConfigOutcome::Run(ConfigCommand::SetMotionMode(MotionMode::Balanced))
    );

    // Highlight moves between Brightness (row 0) and Motion Budget (row 1).
    let data = config_data(true, true);
    let scene_motion = config_scene(&state, &data).unwrap();
    let motion_run = scene_motion.texts.iter().find(|t| t.text.starts_with("Motion Budget:")).unwrap();
    let bright_run = scene_motion.texts.iter().find(|t| t.text.starts_with("Brightness:")).unwrap();
    assert!(motion_run.selected && !bright_run.selected);

    assert_eq!(state.apply(ConfigEvent::Up), ConfigOutcome::None);
    let scene_bright = config_scene(&state, &data).unwrap();
    let motion_run2 = scene_bright.texts.iter().find(|t| t.text.starts_with("Motion Budget:")).unwrap();
    let bright_run2 = scene_bright.texts.iter().find(|t| t.text.starts_with("Brightness:")).unwrap();
    assert!(!motion_run2.selected && bright_run2.selected);
}
