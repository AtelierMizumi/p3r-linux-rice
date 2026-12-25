use p3r_actions::camp::{
    load_quest_tasks, moon_phase_for, parse_bluetooth_devices, parse_cliphist_list,
    parse_df_bytes, parse_loadavg, parse_meminfo, parse_swap, item_folders, parse_niri_windows, parse_niri_workspaces,
    parse_nmcli_wifi_list, parse_os_release, parse_pacman_last_upgrade, parse_recently_used_xbel,
    parse_systemd_user_units, parse_uptime, parse_wpctl_sinks, read_calendar, read_commu,
    read_equip, read_items, read_persona, read_quests, read_status, save_quest_tasks,
    shift_days, shift_month, weekday_mon0, CalendarDate, QuestTask,
};
use p3r_actions::runner::{ActionError, CmdOutput, CmdRunner};
use std::collections::BTreeMap;

struct MapRunner {
    responses: BTreeMap<String, Result<String, ActionError>>,
}

impl MapRunner {
    fn new(pairs: &[(&str, Result<&str, ActionError>)]) -> Self {
        let mut responses = BTreeMap::new();
        for (k, v) in pairs {
            responses.insert((*k).to_string(), v.clone().map(str::to_string));
        }
        Self { responses }
    }
}

impl CmdRunner for MapRunner {
    fn run(&self, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError> {
        let key = if args.is_empty() {
            program.to_string()
        } else {
            format!("{program} {}", args.join(" "))
        };
        let res = self.responses.get(&key).ok_or_else(|| ActionError::Spawn {
            program: program.into(),
            message: format!("unmocked command: {key}"),
        })?;
        res.clone().map(|stdout| CmdOutput {
            status: Some(0),
            stdout,
            stderr: String::new(),
        })
    }
}

#[test]
fn parses_cliphist_and_xbel_recent_files_cleanly() {
    let raw = "101\thello\tworld\n102\t  second   item\n103\t\n";
    let entries = parse_cliphist_list(raw);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].id, "101");
    assert_eq!(entries[0].preview, "hello world");
    assert_eq!(entries[1].id, "102");
    assert_eq!(entries[1].preview, "second item");

    let xbel = r#"<?xml version="1.0" encoding="UTF-8"?>
<xbel version="1.0">
  <bookmark href="file:///home/u/Docs/old%20file.pdf" modified="2026-12-01T10:00:00Z"/>
  <bookmark href="file:///home/u/Downloads/report%20v2.txt" modified="2026-12-08T12:00:00Z"/>
  <bookmark href="https://example.com/ignored"/>
</xbel>"#;
    let files = parse_recently_used_xbel(xbel);
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].name, "report v2.txt");
    assert_eq!(files[0].path, "/home/u/Downloads/report v2.txt");
    assert_eq!(files[1].name, "old file.pdf");
}

#[test]
fn parses_wpctl_sinks_and_bluetooth_devices() {
    let status = r#"Audio
 ├─ Devices:
 │      44. Built-in Audio
 ├─ Sinks:
 │  *   48. Tiger Lake-LP Smart Sound Audio   [vol: 0.55]
 │      61. Sony WH-1000XM5                   [vol: 0.72 MUTED]
 └─ Sources:"#;
    let sinks = parse_wpctl_sinks(status);
    assert_eq!(sinks.len(), 2);
    assert_eq!(sinks[0].id, 48);
    assert!(sinks[0].is_default);
    assert_eq!(sinks[0].volume_pct, Some(55));
    assert!(!sinks[0].muted);
    assert_eq!(sinks[1].id, 61);
    assert!(!sinks[1].is_default);
    assert_eq!(sinks[1].volume_pct, Some(72));
    assert!(sinks[1].muted);

    let all_bt = "Device AA:BB:CC:11:22:33 Sony WH-1000XM5\nDevice 11:22:33:44:55:66 Keychron K2\n";
    let conn_bt = "Device AA:BB:CC:11:22:33 Sony WH-1000XM5\n";
    let bt = parse_bluetooth_devices(all_bt, conn_bt);
    assert_eq!(bt.len(), 2);
    assert!(bt[0].connected);
    assert!(!bt[1].connected);
}

#[test]
fn parses_niri_windows_and_workspaces() {
    let win_json = r#"[
      {"id": 10, "title": "Alacritty", "app_id": "kitty", "workspace_id": 2, "is_focused": true,
       "layout": {"pos_in_scrolling_layout": [2, 1], "tile_size": [952.0, 1008.0]}},
      {"id": 11, "title": "Docs", "app_id": "firefox", "workspace_id": 1, "is_focused": false}
    ]"#;
    let ws_json = r#"[
      {"id": 1, "idx": 1, "name": "web", "output": "eDP-1", "is_active": true, "is_focused": false},
      {"id": 2, "idx": 2, "name": null, "output": "eDP-1", "is_active": true, "is_focused": true}
    ]"#;
    let wins = parse_niri_windows(win_json).unwrap();
    assert_eq!(wins.len(), 2);
    assert!(wins[0].is_focused);
    assert_eq!((wins[0].place, wins[0].size), (Some((2, 1)), (952, 1008)));
    assert_eq!((wins[1].place, wins[1].size), (None, (0, 0)));
    let wss = parse_niri_workspaces(ws_json, &wins).unwrap();
    assert_eq!(wss.len(), 2);
    assert_eq!(wss[0].idx, 1);
    assert_eq!(wss[0].window_count, 1);
    assert_eq!(wss[1].idx, 2);
    assert!(wss[1].is_focused);
    assert_eq!(wss[1].window_count, 1);
}

#[test]
fn parses_status_vitals_and_reads_safe_sysfs_without_nvidia() {
    assert_eq!(parse_meminfo("MemTotal:       16384000 kB\nMemAvailable:    8192000 kB\n"), (8000, 16000, 50));
    assert_eq!(parse_loadavg("1.60 0.80 0.40 2/400 1234\n", 8), ([1.60, 0.80, 0.40], 20));
    assert_eq!(parse_uptime("7505.42 123.00\n"), "2h 05m");
    assert_eq!(parse_os_release("PRETTY_NAME=\"Arch Linux\"\n"), "Arch Linux");
    let df = parse_df_bytes("Mounted on Used Size\n/ 53687091200 107374182400\n");
    assert_eq!(df.len(), 1);
    assert_eq!(df[0].mount, "/");
    assert_eq!(df[0].pct, 50);

    let dir = tempfile::tempdir().unwrap();
    let proc = dir.path().join("proc");
    let sys = dir.path().join("sys");
    std::fs::create_dir_all(&proc).unwrap();
    std::fs::write(proc.join("meminfo"), "MemTotal: 16384000 kB\nMemAvailable: 4096000 kB\n").unwrap();
    std::fs::write(proc.join("loadavg"), "2.00 1.50 1.00 1/200 99\n").unwrap();
    std::fs::write(proc.join("uptime"), "3661.0 100.0\n").unwrap();
    std::fs::write(proc.join("cpuinfo"), "processor\t: 0\nmodel name\t: 12th Gen Intel Core i5\nprocessor\t: 1\nmodel name\t: 12th Gen Intel Core i5\n").unwrap();
    std::fs::write(proc.join("osrelease"), "6.12.1-cachyos\n").unwrap();

    let bat = sys.join("class/power_supply/BAT0");
    let tz = sys.join("class/thermal/thermal_zone0");
    let acpi = sys.join("firmware/acpi");
    std::fs::create_dir_all(&bat).unwrap();
    std::fs::create_dir_all(&tz).unwrap();
    std::fs::create_dir_all(&acpi).unwrap();
    std::fs::write(bat.join("capacity"), "77\n").unwrap();
    std::fs::write(bat.join("status"), "Discharging\n").unwrap();
    std::fs::write(tz.join("temp"), "49500\n").unwrap();
    std::fs::write(acpi.join("platform_profile"), "balanced\n").unwrap();
    std::fs::write(acpi.join("platform_profile_choices"), "low-power balanced performance\n").unwrap();

    // A cable, a container bridge without hardware, the Intel card and a card without Intel's files.
    for (dev, real) in [("enp1s0", true), ("docker0", false)] {
        let d = sys.join("class/net").join(dev);
        std::fs::create_dir_all(d.join("statistics")).unwrap();
        if real { std::fs::create_dir(d.join("device")).unwrap(); }
        std::fs::write(d.join("statistics/rx_bytes"), "3000\n").unwrap();
        std::fs::write(d.join("statistics/tx_bytes"), "1000\n").unwrap();
    }
    std::fs::create_dir_all(sys.join("class/drm/card0")).unwrap();
    let card = sys.join("class/drm/card1");
    std::fs::create_dir_all(&card).unwrap();
    std::fs::write(card.join("gt_act_freq_mhz"), "650\n").unwrap();
    std::fs::write(card.join("gt_max_freq_mhz"), "1300\n").unwrap();

    let os_rel = dir.path().join("os-release");
    std::fs::write(&os_rel, "PRETTY_NAME=\"Arch Linux\"\n").unwrap();

    let runner = MapRunner::new(&[(
        "df -B1 --output=target,used,size / /home",
        Ok("Mounted on Used Size\n/ 10737418240 21474836480\n"),
    )]);
    let snap = read_status(&proc, &sys, &os_rel, &runner);
    assert_eq!(snap.cpu_model, "12th Gen Intel Core i5");
    assert_eq!(snap.cpu_pct, 100);
    assert_eq!(snap.mem_pct, 75);
    assert_eq!(snap.battery_pct, Some(77));
    assert_eq!(snap.temp_c, Some(49.5));
    assert_eq!(snap.uptime, "1h 01m");
    assert_eq!(snap.os_name, "Arch Linux");
    assert!(snap.gpu_note.contains("Intel"));
    assert_eq!((snap.net_bytes, snap.gpu_mhz), (Some((3000, 1000)), Some((650, 1300))));
    assert_eq!((snap.swap_used_mib, snap.swap_total_mib), (0, 0), "no swap");
    assert_eq!(parse_swap("SwapTotal: 4096000 kB\nSwapFree: 1024000 kB\n"), (3000, 4000));
}

#[test]
fn parses_quests_services_pacman_and_commu_wifi() {
    let dir = tempfile::tempdir().unwrap();
    let tasks_path = dir.path().join("quests.json");
    assert_eq!(load_quest_tasks(&tasks_path).len(), 4);
    let custom = vec![QuestTask {
        id: "q1".into(),
        title: "Verify Intel only".into(),
        detail: "dGPU idle".into(),
        done: true,
    }];
    save_quest_tasks(&tasks_path, &custom).unwrap();
    assert_eq!(load_quest_tasks(&tasks_path), custom);

    let units = "pipewire.service loaded active running PipeWire\nbroken.service loaded failed failed Broken\n";
    let svcs = parse_systemd_user_units(units);
    assert_eq!(svcs[0].unit, "broken.service");
    assert_eq!(svcs[1].unit, "pipewire.service");

    let pac = "[2026-12-01T10:00:00+0700] [PACMAN] starting full system upgrade\n[2026-12-07T22:15:00+0700] [PACMAN] starting full system upgrade\n";
    assert_eq!(parse_pacman_last_upgrade(pac).as_deref(), Some("2026-12-07 22:15"));

    let pac_log = dir.path().join("pacman.log");
    std::fs::write(&pac_log, pac).unwrap();
    let q_runner = MapRunner::new(&[
        ("systemctl --user list-units --type=service --all --no-pager --no-legend", Ok(units)),
        ("pacman -Qq", Ok("kitty\nniri\n")),
    ]);
    let qsnap = read_quests(&tasks_path, &pac_log, &q_runner);
    assert_eq!(qsnap.package_count, Some(2));
    assert_eq!(qsnap.services.len(), 2);

    let aps = parse_nmcli_wifi_list("*:Cafe\\:WiFi:82:WPA2\n:Cafe\\:WiFi:40:WPA2\n:OtherNet:55:WPA3\n");
    assert_eq!(aps.len(), 2);
    assert!(aps[0].in_use);
    assert_eq!(aps[0].ssid, "Cafe:WiFi");
    assert_eq!(aps[0].signal, 82);
}

#[test]
fn pure_calendar_math_and_moon_phase_and_runners() {
    assert_eq!(weekday_mon0(CalendarDate { year: 2026, month: 12, day: 8 }), 1); // Tuesday
    assert_eq!(shift_month(2026, 1, -1), (2025, 12));
    assert_eq!(shift_month(2026, 12, 1), (2027, 1));
    assert_eq!(
        shift_days(CalendarDate { year: 2024, month: 2, day: 28 }, 2),
        CalendarDate { year: 2024, month: 3, day: 1 }
    );
    let moon = moon_phase_for(CalendarDate { year: 2026, month: 12, day: 8 });
    // Full moon 24 December 2026.
    let name = |day| moon_phase_for(CalendarDate { year: 2026, month: 12, day }).name;
    assert_eq!([23, 24, 25].map(name), ["Waxing Gibbous", "FULL MOON", "Waning Gibbous"]);
    assert!(moon.age_days >= 0.0 && moon.age_days < 29.6);
    assert!(moon.illumination_pct <= 100);
    assert!(moon.days_to_full_moon <= 29);

    let dir = tempfile::tempdir().unwrap();
    let notes_path = dir.path().join("calendar.json");
    std::fs::write(&notes_path, r#"[{"date":"2026-12-08","title":"P3R M10","category":"Build"}]"#).unwrap();
    let runner = MapRunner::new(&[("date +%Y-%m-%d", Ok("2026-12-08\n"))]);
    let csnap = read_calendar(&notes_path, &runner);
    assert_eq!(csnap.today, CalendarDate { year: 2026, month: 12, day: 8 });
    assert_eq!(csnap.notes.len(), 1);

    // Quick smoke for read_items, read_equip, read_persona, read_commu with MapRunner.
    let item_runner = MapRunner::new(&[("cliphist list", Ok("1\tcopy\n"))]);
    let folders = item_folders(dir.path(), "XDG_DOWNLOAD_DIR=\"$HOME/Tải về\"\nXDG_DOCUMENTS_DIR=\"$HOME/\"\n");
    assert_eq!(folders.clone().map(|f| f.strip_prefix(dir.path()).unwrap().to_str().unwrap().to_string()), ["Tải về", "Pictures", "Pictures/Screenshots", "Documents"]);
    std::fs::create_dir_all(&folders[0]).unwrap();
    for (name, age) in [("old.zip", 100), ("new.pdf", 0), (".hidden", 50)] {
        let f = std::fs::File::create(folders[0].join(name)).unwrap();
        f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(age)).unwrap();
    }
    let isnap = read_items(&item_runner, None, &[], &folders);
    assert_eq!(isnap.clipboard.len(), 1);
    assert_eq!(isnap.folders[0].iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["new.pdf", "old.zip"]);
    assert!(isnap.folders[1..].iter().all(Vec::is_empty), "folders that do not exist are empty");

    let eq_runner = MapRunner::new(&[
        ("wpctl get-volume @DEFAULT_AUDIO_SINK@", Ok("Volume: 0.50\n")),
        ("wpctl inspect @DEFAULT_AUDIO_SINK@", Ok("node.description = \"Speakers\"\n")),
        ("wpctl status", Ok("Sinks:\n * 42. Speakers [vol: 0.50]\nSources:\n")),
        ("brightnessctl get", Ok("50\n")),
        ("brightnessctl max", Ok("100\n")),
        ("niri msg --json outputs", Ok(r#"{"eDP-1":{"logical":{"width":1920,"height":1080}}}"#)),
        ("bluetoothctl devices", Ok("")),
        ("bluetoothctl devices Connected", Ok("")),
    ]);
    let esnap = read_equip(&eq_runner);
    assert!(esnap.audio.is_ok());
    assert_eq!(esnap.sinks.len(), 1);

    let p_runner = MapRunner::new(&[
        ("niri msg --json windows", Ok("[]")),
        ("niri msg --json workspaces", Ok("[]")),
    ]);
    assert!(read_persona(&p_runner).is_ok());

    let c_runner = MapRunner::new(&[
        ("bluetoothctl devices", Ok("Device AA:BB:CC:11:22:33 Headset\n")),
        ("bluetoothctl devices Connected", Ok("Device AA:BB:CC:11:22:33 Headset\n")),
        ("nmcli radio wifi", Ok("enabled\n")),
        ("nmcli -t -f NAME,TYPE,DEVICE connection show --active", Ok("Home:802-11-wireless:wlan0\n")),
        ("nmcli -t -f NAME,TYPE connection show", Ok("Home:802-11-wireless\ndocker0:bridge\nlo:loopback\nWork:vpn\n")),
        ("nmcli -t -f IN-USE,SSID,SIGNAL,SECURITY device wifi list --rescan no", Ok("*:Home:80:WPA2\n")),
    ]);
    let cm = read_commu(&c_runner, false);
    assert_eq!(cm.wifi_enabled, Some(true));
    assert_eq!(cm.connections.len(), 2);
    assert!(cm.bluetooth.len() == 1 && cm.bluetooth[0].connected);
}
