use p3r_actions::prefs::Prefs;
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
            ..Default::default()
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
fn group_navigation_wraps_across_all_groups_and_escape_returns_back() {
    let mut state = ConfigState::new(ok_snapshot());
    assert_eq!(state.selected_group(), ConfigGroup::Audio);
    assert!(!state.in_detail());

    assert_eq!(state.apply(ConfigEvent::Up), ConfigOutcome::None);
    assert_eq!(state.selected_group(), ConfigGroup::Away);

    assert_eq!(state.apply(ConfigEvent::Down), ConfigOutcome::None);
    assert_eq!(state.selected_group(), ConfigGroup::Audio);

    for expected in [
        ConfigGroup::Display,
        ConfigGroup::Network,
        ConfigGroup::Power,
        ConfigGroup::Input,
        ConfigGroup::Away,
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

fn shape_box(s: &p3r_ui::SceneItem) -> [f32; 4] {
    s.vertices.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, v| {
        [b[0].min(v.pos[0]), b[1].min(v.pos[1]), b[2].max(v.pos[0]), b[3].max(v.pos[1])]
    })
}

#[test]
fn the_list_of_groups_stands_where_the_game_has_it_and_shows_each_value() {
    use p3r_ui::Piece;
    let data = config_data(true, true);
    let state = ConfigState::new(ok_snapshot());
    let sc = config_scene(&state, &data).unwrap();
    let names: Vec<&str> = sc.under.iter().filter_map(|p| if let Piece::Plg { name, .. } = p { Some(*name) } else { None }).collect();
    assert_eq!(names, ["BlueBoard", "CONFIG"]);

    let rows: Vec<_> = sc.texts.iter().filter(|t| t.role == "config_row_right").collect();
    assert_eq!(rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["Audio", "Display", "Network", "Power", "Input", "Away"]);
    // Footage frame 7950: rows 78 apart, right-aligned at 570, the white bar from the left edge to 687.
    for (i, r) in rows.iter().enumerate() {
        assert_eq!((r.y, r.h, r.x + r.max_width), (201.0 + 78.0 * i as f32, 72.0, 570.0));
        assert_eq!(r.selected, i == 0);
    }
    let focus: Vec<_> = sc.shapes.iter().filter(|s| s.name == "focus").map(shape_box).collect();
    assert_eq!(focus.len(), 1);
    assert_eq!((focus[0][1], focus[0][3]), (201.0, 273.0));
    assert!(focus[0][0] <= 0.0 && (focus[0][2] - 687.0).abs() < 4.0);
    // What each group is set to can be read without opening it.
    let values: Vec<_> = sc.texts.iter().filter(|t| t.role == "config_value").collect();
    assert_eq!(values.len(), 6);
    assert!(values.iter().all(|v| !v.text.is_empty() && v.x > 690.0));
    assert!(sc.texts.iter().any(|t| t.role == "config_info" && t.text == ConfigGroup::Audio.description()));
    assert!(sc.shapes.iter().any(|s| s.name.starts_with("guide:")));
}

#[test]
fn an_open_group_shows_its_settings_as_rows_under_its_own_title() {
    let data = config_data(true, true);
    for (g, n) in [(ConfigGroup::Audio, 2), (ConfigGroup::Display, 2), (ConfigGroup::Network, 2), (ConfigGroup::Power, 1), (ConfigGroup::Input, 7), (ConfigGroup::Away, 2)] {
        let mut st = ConfigState::open_group(ok_snapshot(), g);
        st.apply(ConfigEvent::Confirm);
        assert_eq!(st.editable_rows(), n, "{g:?}");
        for i in 0..n {
            let sc = config_scene(&st, &data).unwrap();
            assert!(sc.under.iter().any(|p| matches!(p, p3r_ui::Piece::Shape(s) if s.name == format!("title:{}", g.label()))));
            assert_eq!(sc.shapes.iter().filter(|s| s.name == "focus").count(), 1);
            let rows: Vec<_> = sc.texts.iter().filter(|t| t.role == "setting").collect();
            assert!(rows.len() >= n && rows.len() <= 8);
            assert_eq!(rows.iter().position(|r| r.selected), Some(i), "{g:?}");
            assert!(rows.iter().all(|r| r.y + r.h < 846.0), "above the white floor");
            st.apply(ConfigEvent::Down);
        }
        assert_eq!(st.setting_row(), 0, "the last row goes on to the first");
    }
}

#[test]
fn mute_has_a_row_and_a_click_on_a_track_sets_the_value() {
    let mut st = ConfigState::open_group(ok_snapshot(), ConfigGroup::Audio);
    st.apply(ConfigEvent::Confirm);
    st.apply(ConfigEvent::Down);
    assert_eq!(st.apply(ConfigEvent::Right), ConfigOutcome::Run(ConfigCommand::ToggleMute));
    assert_eq!(st.apply(ConfigEvent::SetLevel(0, 0.5)), ConfigOutcome::Run(ConfigCommand::SetVolume(75)));
    assert_eq!(st.setting_row(), 0);
    assert_eq!(st.apply(ConfigEvent::SetLevel(0, 7.0)), ConfigOutcome::Run(ConfigCommand::SetVolume(150)));
    assert_eq!(st.apply(ConfigEvent::SetLevel(1, 0.5)), ConfigOutcome::None, "a switch has no track");
    assert_eq!(st.setting_row(), 0);
    st.apply(ConfigEvent::SelectRow(1));
    assert_eq!(st.apply(ConfigEvent::SelectRow(9)), ConfigOutcome::None, "no such row");
    assert_eq!(st.setting_row(), 1);

    let mut st = ConfigState::open_group(ok_snapshot(), ConfigGroup::Display);
    st.apply(ConfigEvent::Confirm);
    assert_eq!(st.apply(ConfigEvent::SetLevel(0, 0.0)), ConfigOutcome::Run(ConfigCommand::SetBrightness(1)), "never black");
    let mut st = ConfigState::open_group(err_snapshot(), ConfigGroup::Audio);
    st.apply(ConfigEvent::Confirm);
    assert_eq!(st.apply(ConfigEvent::SetLevel(0, 0.5)), ConfigOutcome::None);
}

#[test]
fn a_group_that_cannot_be_read_says_why() {
    let data = config_data(true, true);
    // What the page keeps itself (Away) needs nobody's answer.
    for g in ConfigGroup::ALL.into_iter().filter(|g| *g != ConfigGroup::Away) {
        let mut st = ConfigState::open_group(err_snapshot(), g);
        let closed = config_scene(&st, &data).unwrap();
        assert_eq!(closed.texts.iter().filter(|t| t.role == "config_value" && t.text == "Not available").count(), 5);
        st.apply(ConfigEvent::Confirm);
        let sc = config_scene(&st, &data).unwrap();
        assert!(sc.texts.iter().any(|t| t.role == "detail_error" && t.text.starts_with(g.label())), "{g:?}");
    }
}

#[test]
fn many_outputs_and_long_names_stay_above_the_floor() {
    let mut snap = ok_snapshot();
    snap.display = Ok(p3r_actions::settings::DisplayState { brightness_pct: None, outputs: (0..12).map(|i| format!("HDMI-A-{i} with a very long name of the monitor (3840x2160)")).collect(), ..Default::default() });
    let mut st = ConfigState::open_group(snap, ConfigGroup::Display);
    st.apply(ConfigEvent::Confirm);
    let sc = config_scene(&st, &config_data(true, true)).unwrap();
    assert!(sc.texts.iter().filter(|t| t.role.starts_with("setting")).all(|t| t.y + t.h < 846.0 && t.x + t.max_width <= 1190.0));
    assert!(sc.texts.iter().any(|t| t.role == "setting_value_centre" && t.text == "Not available"));
}

#[test]
fn missing_game_data_is_an_error() {
    let state = ConfigState::new(ok_snapshot());
    assert_eq!(config_scene(&state, &config_data(false, true)).unwrap_err(), SceneError::MissingPolygon("CONFIG".into()));
    assert_eq!(config_scene(&state, &config_data(true, false)).unwrap_err(), SceneError::MissingRow("INFO_POS".into()));
}

#[test]
fn the_shortcuts_page_draws_every_key_as_a_cap_inside_the_board() {
    let sc = shortcuts_scene();
    let caps = sc.texts.iter().filter(|t| t.role == "shortcut_key_centre").count();
    let keys: usize = p3r_ui::config::SHORTCUT_BINDINGS.iter().map(|(k, _)| k.split(" / ").flat_map(|k| k.split('+')).flat_map(|k| k.split(", ")).count()).sum();
    assert_eq!(caps, keys);
    for (_, what) in p3r_ui::config::SHORTCUT_BINDINGS {
        assert!(sc.texts.iter().any(|t| t.role == "shortcut_action" && t.text == what));
    }
    let actions = sc.texts.iter().find(|t| t.role == "shortcut_action").unwrap().x;
    assert!(sc.texts.iter().filter(|t| t.role == "shortcut_key_centre").all(|t| t.x >= 60.0 && t.x + t.max_width < actions));
    assert!(sc.under.iter().any(|p| matches!(p, p3r_ui::Piece::Shape(s) if s.name == "title:SHORTCUTS")));
}

#[test]
fn display_motion_budget_cycles_without_breaking_brightness() {
    use p3r_ui::MotionMode;
    let mut state = ConfigState::open_group(ok_snapshot(), ConfigGroup::Display);
    state.apply(ConfigEvent::Confirm); // enter Display detail -> row 0 (Brightness)
    assert_eq!(state.motion_mode(), MotionMode::Balanced);
    assert_eq!(state.apply(ConfigEvent::Down), ConfigOutcome::None); // row 1 (Motion)
    assert_eq!(
        state.apply(ConfigEvent::Confirm),
        ConfigOutcome::Run(ConfigCommand::SetMotionMode(MotionMode::Reduced))
    );
    state.set_motion_mode(MotionMode::Reduced);
    assert_eq!(
        state.apply(ConfigEvent::Left),
        ConfigOutcome::Run(ConfigCommand::SetMotionMode(MotionMode::Balanced))
    );

    let data = config_data(true, true);
    let chosen = |s: &ConfigState| config_scene(s, &data).unwrap().texts.iter().find(|t| t.role == "setting" && t.selected).unwrap().text.clone();
    assert_eq!(chosen(&state), "Motion");
    assert_eq!(state.apply(ConfigEvent::Up), ConfigOutcome::None);
    assert_eq!(chosen(&state), "Brightness");
}

fn prefs_after(row: usize, e: ConfigEvent, g: ConfigGroup) -> Prefs {
    let mut st = ConfigState::open_group(ok_snapshot(), g);
    st.apply(ConfigEvent::Confirm);
    st.apply(ConfigEvent::SelectRow(row));
    match st.apply(e) {
        ConfigOutcome::Run(ConfigCommand::SetPrefs(p)) => p,
        other => panic!("{row} {e:?}: {other:?}"),
    }
}

#[test]
fn touchpad_mouse_and_keys_are_set_on_the_input_page() {
    let (g, d) = (ConfigGroup::Input, Prefs::default());
    assert_eq!(prefs_after(0, ConfigEvent::Right, g), Prefs { pad_speed: 10, ..d });
    assert_eq!(prefs_after(0, ConfigEvent::SetLevel(0, 1.0), g), Prefs { pad_speed: 100, ..d });
    assert_eq!(prefs_after(1, ConfigEvent::SetLevel(1, 0.0), g), Prefs { mouse_speed: -100, ..d });
    for e in [ConfigEvent::Left, ConfigEvent::Right, ConfigEvent::Confirm] {
        assert_eq!(prefs_after(2, e, g), Prefs { tap: false, ..d });
        assert_eq!(prefs_after(3, e, g), Prefs { natural_scroll: false, ..d });
        assert_eq!(prefs_after(4, e, g), Prefs { rest_while_typing: false, ..d });
    }
    assert_eq!(prefs_after(5, ConfigEvent::Right, g), Prefs { repeat_rate: 35, ..d });
    assert_eq!(prefs_after(6, ConfigEvent::Left, g), Prefs { repeat_delay: 300, ..d });
}

#[test]
fn enter_on_a_speed_goes_back_to_normal_and_speeds_have_ends() {
    let mut st = ConfigState::open_group(ok_snapshot(), ConfigGroup::Input);
    st.set_prefs(Prefs { pad_speed: 100, repeat_rate: 80, ..Prefs::default() });
    st.apply(ConfigEvent::Confirm);
    assert_eq!(st.apply(ConfigEvent::Right), ConfigOutcome::Run(ConfigCommand::SetPrefs(Prefs { pad_speed: 100, repeat_rate: 80, ..Prefs::default() })));
    assert_eq!(st.apply(ConfigEvent::Confirm), ConfigOutcome::Run(ConfigCommand::SetPrefs(Prefs { repeat_rate: 80, ..Prefs::default() })));
}

#[test]
fn nothing_happens_while_away_until_the_owner_wants_it() {
    let (g, d) = (ConfigGroup::Away, Prefs::default());
    assert_eq!((d.screens_off, d.lock), (0, 0));
    assert_eq!(prefs_after(0, ConfigEvent::Right, g).screens_off, 1);
    assert_eq!(prefs_after(1, ConfigEvent::Confirm, g).lock, 1);
    assert_eq!(prefs_after(1, ConfigEvent::Left, g).lock, 60, "round the other way");
    let mut st = ConfigState::open_group(ok_snapshot(), g);
    st.set_prefs(Prefs { lock: 10, ..d });
    st.apply(ConfigEvent::Confirm);
    let sc = config_scene(&st, &config_data(true, true)).unwrap();
    let values: Vec<_> = sc.texts.iter().filter(|t| t.role == "setting_value_centre").map(|t| t.text.as_str()).collect();
    assert_eq!(values, ["Never", "10 minutes"]);
}

#[test]
fn the_rest_of_the_network_settings_open_even_when_ours_cannot_be_read() {
    for snap in [ok_snapshot(), err_snapshot()] {
        let mut st = ConfigState::open_group(snap, ConfigGroup::Network);
        st.apply(ConfigEvent::Confirm);
        st.apply(ConfigEvent::SelectRow(1));
        assert_eq!(st.apply(ConfigEvent::Confirm), ConfigOutcome::Run(ConfigCommand::OpenNetworkSettings));
        assert_eq!(st.apply(ConfigEvent::Right), ConfigOutcome::None);
        let sc = config_scene(&st, &config_data(true, true)).unwrap();
        assert!(sc.texts.iter().any(|t| t.role == "setting" && t.selected && t.text == "More"));
    }
}
