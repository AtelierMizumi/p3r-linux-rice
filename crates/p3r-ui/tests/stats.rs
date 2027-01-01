use p3r_actions::camp::{DiskUsage, StatusSnapshot};
use p3r_actions::settings::PowerState;
use p3r_actions::vitals::{Battery, Machine, Net};
use p3r_data::Plg;
use p3r_ui::stats::{bytes, vital, Move, AT_REST, POWER, ROWS, VITALS};
use p3r_ui::{camp_scene, neighbour_at, CampCommand, CampEvent, CampOutcome, CampScreenKind, CampSnapshot, CampState};

fn snapshot() -> StatusSnapshot {
    StatusSnapshot {
        cpu_model: "12th Gen Intel(R) Core(TM) i5-12450H @ 2.00GHz".into(),
        load_avg: [0.8, 0.5, 0.3],
        cpu_pct: 18,
        mem_used_mib: 4096,
        mem_total_mib: 16384,
        mem_pct: 25,
        disks: vec![DiskUsage { mount: "/".into(), used_gib: 50.0, total_gib: 200.0, pct: 25 }],
        battery_pct: Some(88),
        battery_status: "Discharging".into(),
        temp_c: Some(46.0),
        uptime: "2h 15m".into(),
        kernel: "7.0".into(),
        os_name: "Arch Linux".into(),
        power: Ok(PowerState { profile: Some("balanced".into()), choices: vec!["low-power".into(), "balanced".into(), "performance".into()], battery_summary: None }),
        swap_used_mib: 812,
        swap_total_mib: 8192,
        net_bytes: None,
        gpu_mhz: Some((650, 1300)),
        machine: Machine {
            cores: 12,
            tasks: 400,
            busiest: Some(("firefox".into(), 41.0)),
            fans: vec![2400],
            net: Some(Net { device: "wlan0".into(), down: 3 << 20, up: 0, received: 1 << 30, sent: 1 << 20 }),
            battery: Some(Battery { now_wh: 40.0, full_wh: 50.0, design_wh: 57.0, watts: Some(12.0), cycles: Some(212), minutes: Some(200) }),
            ..Default::default()
        },
    }
}

/// A machine that tells nothing.
fn silent() -> StatusSnapshot {
    StatusSnapshot {
        disks: vec![], battery_pct: None, battery_status: String::new(), temp_c: None, swap_used_mib: 0, swap_total_mib: 0, gpu_mhz: None,
        power: Err("missing".into()), machine: Machine::default(), load_avg: [0.0; 3], cpu_model: String::new(), mem_total_mib: 0, mem_used_mib: 0, ..snapshot()
    }
}

fn page(s: StatusSnapshot) -> CampState {
    CampState::new(CampScreenKind::Status, CampSnapshot::Status(s))
}

fn plg() -> Plg {
    let mut names: Vec<String> = ["WhiteBoard", "Status_STATUS", "Status_SenterCircle"].map(String::from).into();
    names.extend((1..=8).map(|n| format!("Status_{n}")));
    let v = |x: i32, y: i32| format!(r#"{{"X":{x}.0,"Y":{y}.0,"Z":0.0}}"#);
    let polys: Vec<String> = names
        .iter()
        .map(|n| format!(r#"{{"Vertices":[{},{},{}],"Indices":[0,1,2],"Colors":[4294967295,4294967295,4294967295],"Name":"{n}","MinX":0.0,"MinY":0.0,"MaxX":10.0,"MaxY":10.0}}"#, v(0, 0), v(10, 0), v(0, 10)))
        .collect();
    Plg::from_json(format!(r#"{{"exports":[{{"Type":"PlgAsset","Properties":{{"PlgData":{{"PlgDatas":[{}]}}}}}}]}}"#, polys.join(",")).as_bytes()).unwrap()
}

#[test]
fn enter_opens_a_card_and_escape_goes_back_one_step_at_a_time() {
    let mut st = page(snapshot());
    st.apply(CampEvent::Down);
    assert_eq!((st.selected(), st.stats().moved()), (1, Move::Face(0)));
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::None);
    assert!(st.stats().on_card());
    assert_eq!(st.stats().moved(), Move::Open);
    assert_eq!(st.apply(CampEvent::Back), CampOutcome::None, "the page stays");
    assert_eq!((st.stats().on_card(), st.stats().moved(), st.selected()), (false, Move::Close, 1));
    assert_eq!(st.apply(CampEvent::Back), CampOutcome::Back);
}

#[test]
fn cards_turn_both_ways_round_and_never_reach_the_power_profile() {
    for (on, back) in [(CampEvent::Right, CampEvent::Left), (CampEvent::Down, CampEvent::Up), (CampEvent::NextTab, CampEvent::PrevTab)] {
        let mut st = page(snapshot());
        st.apply(CampEvent::Confirm);
        let mut seen = vec![];
        for _ in 0..VITALS {
            let from = st.selected();
            assert_eq!(st.apply(on.clone()), CampOutcome::None, "no profile is changed from a card");
            assert_eq!(st.stats().moved(), Move::Change(from));
            seen.push(st.selected());
        }
        assert_eq!(seen, [1, 2, 3, 4, 5, 6, 7, 0]);
        st.apply(back);
        assert_eq!(st.selected(), VITALS - 1);
        st.apply(CampEvent::Last);
        assert_eq!(st.selected(), VITALS - 1);
        let turns = st.stats().turns();
        st.apply(CampEvent::SelectRow(POWER));
        st.apply(CampEvent::Confirm);
        assert_eq!((st.selected(), st.stats().turns()), (VITALS - 1, turns), "nothing there");
    }
}

#[test]
fn arrows_change_the_profile_on_its_own_row_only() {
    let mut st = page(snapshot());
    for i in 0..POWER {
        assert_eq!(st.selected(), i);
        assert_eq!((st.apply(CampEvent::Right), st.apply(CampEvent::Left)), (CampOutcome::None, CampOutcome::None));
        st.apply(CampEvent::Down);
    }
    assert_eq!(st.apply(CampEvent::Left), CampOutcome::Run(CampCommand::SetPowerProfile("low-power".into())));
    st.apply(CampEvent::Confirm);
    assert!(!st.stats().on_card(), "it has no card");
}

#[test]
fn every_moment_of_every_move_can_be_drawn_on_any_machine() {
    let plg = plg();
    let mut long = snapshot();
    long.cpu_model = "AMD Ryzen Threadripper PRO 7995WX 96-Cores".repeat(3);
    long.machine.busiest = Some(("x".repeat(200), 19_000.0));
    let plg = &plg;
    let machines = [snapshot(), silent(), long];
    std::thread::scope(|threads| for s in &machines {
        for start in 0..ROWS {
            threads.spawn(move || {
            for keys in [vec![], vec![CampEvent::Down], vec![CampEvent::Confirm], vec![CampEvent::Confirm, CampEvent::Right], vec![CampEvent::Confirm, CampEvent::Back]] {
                let mut st = page(s.clone());
                st.start_on(start);
                keys.into_iter().for_each(|k| drop(st.apply(k)));
                for age in (0..40).map(|f| f as f32 / 30.0).chain([AT_REST]) {
                    st.stats_mut().age = age;
                    let sc = camp_scene(&st, plg).unwrap();
                    for v in sc.shapes.iter().flat_map(|s| s.vertices.iter()) {
                        assert!(v.pos.iter().chain(&v.uv).all(|p| p.is_finite()), "row {start} at {age}");
                    }
                }
            }
            });
        }
    });
}

#[test]
fn what_a_machine_does_not_tell_is_said_and_not_invented() {
    for i in 0..VITALS {
        let v = vital(&silent(), i);
        assert!(!v.word.is_empty() && v.fill == 0.0 || i < 2, "{}", v.name);
        if v.value.is_none() {
            assert!(v.calm && v.head.is_some() && v.pools.is_empty(), "{}", v.name);
        }
    }
    let none: Vec<&str> = (0..VITALS).map(|i| vital(&silent(), i)).filter(|v| v.value.is_none()).map(|v| v.name).collect();
    assert_eq!(none, ["Heat", "Graphics", "Storage", "Network", "Battery", "Swap"]);
}

#[test]
fn a_part_in_trouble_says_so() {
    let mut s = snapshot();
    (s.cpu_pct, s.mem_pct, s.battery_pct, s.disks[0].pct, s.temp_c) = (90, 95, Some(12), 94, Some(91.0));
    for (i, word) in [(0, "STRAINED"), (1, "STRAINED"), (2, "TOO HOT"), (4, "FULL"), (6, "LOW")] {
        let v = vital(&s, i);
        assert!(v.bad && v.word == word, "{} says {}", v.name, v.word);
        assert!(!vital(&snapshot(), i).bad);
    }
    s.battery_status = "Charging".into();
    assert!(!vital(&s, 6).bad, "it is being helped");
}

#[test]
fn rates_and_sizes_are_short() {
    for (n, t) in [(0, "0 B"), (999, "999 B"), (1023, "1.0 KiB"), (1536, "1.5 KiB"), (20 << 10, "20 KiB"), (1023 << 10, "1.0 MiB"), (5 << 40, "5.0 TiB")] {
        assert_eq!(bytes(n), t);
    }
}

#[test]
fn a_reading_moves_the_lines_from_where_they_were_and_leaves_the_card_open() {
    let mut st = page(snapshot());
    st.apply(CampEvent::Confirm);
    let turns = st.stats().turns();
    let mut later = snapshot();
    later.cpu_pct = 58;
    st.update_snapshot(CampSnapshot::Status(later.clone()));
    assert!(st.stats().on_card() && st.stats().turns() == turns && st.stats().readings() == 1);
    assert!((st.stats().fill(0, 0.58) - 0.18).abs() < 1e-4);
    st.stats_mut().read_age = 0.1;
    let half = st.stats().fill(0, 0.58);
    assert!(half > 0.18 && half < 0.58);
    later.cpu_pct = 10;
    st.update_snapshot(CampSnapshot::Status(later));
    assert!((st.stats().fill(0, 0.10) - half).abs() < 1e-4, "no jump when a reading comes in the middle");
    st.stats_mut().read_age = AT_REST;
    assert!((st.stats().fill(0, 0.10) - 0.10).abs() < 1e-6);
}

#[test]
fn the_names_over_the_card_can_be_clicked() {
    let s = snapshot();
    for now in 0..VITALS {
        let hits: Vec<(i32, bool)> = (0..1000).filter_map(|x| (0..320).find_map(|y| neighbour_at(&s, now, [x as f32, y as f32])).map(|on| (x, on))).collect();
        let before = hits.iter().filter(|h| !h.1).count();
        assert!(before > 80 && hits.len() - before > 80, "card {now}");
        assert!(hits.windows(2).all(|w| w[0].1 <= w[1].1), "the one before is on the left");
    }
    assert_eq!(neighbour_at(&s, 0, [400.0, 500.0]), None);
}

#[test]
fn a_battery_held_below_full_is_not_called_charged() {
    let word = |status: &str, pct| vital(&StatusSnapshot { battery_pct: Some(pct), battery_status: status.into(), ..snapshot() }, 6).word;
    assert_eq!(word("Not charging", 80), "PLUGGED IN");
    assert_eq!(word("Full", 100), "CHARGED");
    assert_eq!(word("Discharging", 60), "IN USE");
}
