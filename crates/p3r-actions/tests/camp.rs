use p3r_actions::camp::{
    load_quest_tasks, moon_phase_for, parse_bluetooth_devices, parse_cliphist_list,
    parse_df_bytes, parse_loadavg, parse_meminfo, parse_swap, item_folders, parse_niri_windows, parse_niri_workspaces,
    parse_nmcli_wifi_list, parse_os_release, parse_pacman_last_upgrade, parse_recently_used_xbel,
    parse_systemd_user_units, parse_uptime, parse_wpctl_sinks, read_calendar, read_commu,
    read_equip, set_default_sink, reachable_files, set_sink_volume, toggle_sink_mute, read_items, read_persona, read_quests, read_status, save_quest_tasks,
    shift_days, shift_month, weekday_mon0, CalendarDate, QuestTask, RecentFile,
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
fn recent_files_on_a_drive_that_is_not_mounted_are_never_touched() {
    // The unplugged drive has only its autofs trap; the mounted ones have the real file system on top of theirs.
    let mountinfo = "\
24 1 0:22 / / rw shared:1 - btrfs /dev/dm-0 rw
90 24 0:50 / /mnt/Gone rw shared:2 - autofs systemd-1 rw,direct
91 24 0:51 / /mnt/Here rw shared:3 - autofs systemd-1 rw,direct
92 91 8:1 / /mnt/Here rw shared:4 - fuseblk /dev/sda1 rw
93 24 0:52 / /mnt/My\\040Disk rw - autofs systemd-1 rw,direct
";
    let file = |path: &str| RecentFile { name: String::new(), path: path.into(), folder: String::new(), size: None };
    let paths = ["/home/u/a", "/mnt/Gone/b", "/mnt/Here/c", "/mnt/My Disk/d", "/mnt/Gone2/e", "/home/u/deleted"];
    let mut touched = vec![];
    let kept = reachable_files(paths.map(file).to_vec(), mountinfo, |p| {
        touched.push(p.to_str().unwrap().to_string());
        !p.ends_with("deleted")
    });
    assert_eq!(touched, ["/home/u/a", "/mnt/Here/c", "/mnt/Gone2/e", "/home/u/deleted"], "one look at an unplugged drive costs five seconds");
    assert_eq!(kept.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["/home/u/a", "/mnt/Here/c", "/mnt/Gone2/e"]);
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
    let bt = parse_bluetooth_devices(all_bt, all_bt, conn_bt);
    assert_eq!(bt.len(), 2);
    assert!(bt[0].connected);
    assert!(!bt[1].connected);
}

#[test]
fn a_device_that_is_only_near_is_never_called_paired() {
    let all = "Device AA:00:00:00:00:01 NEIGHBOUR-PC\nDevice AA:00:00:00:00:02 Phone\nDevice AA:00:00:00:00:03 Keyboard\nDevice AA:00:00:00:00:04 AA-00-00-00-00-04\n";
    let paired = "Device AA:00:00:00:00:02 Phone\nDevice AA:00:00:00:00:03 Keyboard\n";
    let bt = parse_bluetooth_devices(all, paired, "Device AA:00:00:00:00:03 Keyboard\n");
    let seen: Vec<_> = bt.iter().map(|b| (b.name.as_str(), b.paired, b.connected)).collect();
    assert_eq!(seen, [("Keyboard", true, true), ("Phone", true, false), ("NEIGHBOUR-PC", false, false)], "in use first, then the owner's, then the rest; nameless ones left out");
}

#[test]
fn the_battery_of_a_connected_device_is_read() {
    let r = MapRunner::new(&[
        ("bluetoothctl devices", Ok("Device AA:00:00:00:00:03 Keyboard\n")),
        ("bluetoothctl devices Paired", Ok("Device AA:00:00:00:00:03 Keyboard\n")),
        ("bluetoothctl devices Connected", Ok("Device AA:00:00:00:00:03 Keyboard\n")),
        ("bluetoothctl info AA:00:00:00:00:03", Ok("\tIcon: input-keyboard\n\tConnected: yes\n\tBattery Percentage: 0x64 (100)\n")),
    ]);
    let d = p3r_actions::camp::read_bluetooth(&r).remove(0);
    assert_eq!((d.battery, d.sort.as_str()), (Some(100), "input-keyboard"));
}

#[test]
fn a_failed_connection_says_what_to_do_and_names_no_program() {
    let r = MapRunner::new(&[("bluetoothctl connect AA:00:00:00:00:02", Err(ActionError::Failed { program: "bluetoothctl".into(), code: Some(1), stderr: "Failed to connect: org.bluez.Error.Failed br-connection-page-timeout".into() }))]);
    let e = p3r_actions::camp::set_bluetooth_connected("AA:00:00:00:00:02", true, &r).unwrap_err().to_string();
    assert_eq!(e, "No answer. Is the device on and near?");
}

#[test]
fn a_command_that_hangs_is_cut_off() {
    use p3r_actions::runner::{CmdRunner, OsRunner};
    let t = std::time::Instant::now();
    assert!(OsRunner.run_within(1, "sleep", &["20"]).is_err());
    assert!(t.elapsed().as_secs() < 5);
    assert_eq!(OsRunner.run_within(5, "echo", &["hi"]).unwrap().stdout, "hi\n");
}

/// Trimmed from `pactl --format=json list sinks` on the owner's machine.
const PACTL_SINKS: &str = r#"[
 {"index":57,"name":"ath_eq","description":"ATH-M40x Neutral EQ (JM80E)","mute":false,"volume":{"front-left":{"value_percent":"50%"},"front-right":{"value_percent":"50%"}},"properties":{"object.id":"57"}},
 {"index":70,"name":"hdmi","description":"GA107 High Definition Audio Controller Digital Stereo (HDMI) [VY249HGR]","mute":true,"volume":{"front-left":{"value_percent":"55%"}},"properties":{"object.id":"69"}},
 {"index":82,"name":"spk","description":"600/700 Series Chipset On-Package HD Audio Speaker","mute":false,"volume":{"mono":{"value_percent":"40%"}},"properties":{"object.id":"81"}}]"#;

#[test]
fn every_output_is_listed_equalizers_too_under_a_name_people_know() {
    let r = MapRunner::new(&[
        ("wpctl get-volume @DEFAULT_AUDIO_SINK@", Ok("Volume: 0.55 [MUTED]\n")),
        ("wpctl status", Ok("Sinks:\n * 69. HDMI [vol: 0.55 MUTED]\nSources:\n")),
        ("env LC_ALL=C pactl --format=json list sinks", Ok(PACTL_SINKS)),
        ("env LC_ALL=C pactl get-default-sink", Ok("hdmi\n")),
    ]);
    let s = read_equip(&r);
    let got: Vec<_> = s.sinks.iter().map(|k| (k.id, k.name.as_str(), k.volume_pct, k.muted, k.is_default)).collect();
    assert_eq!(got, [
        (57, "ATH-M40x Neutral EQ (JM80E)", Some(50), false, false),
        (69, "HDMI (VY249HGR)", Some(55), true, true),
        (81, "Laptop speakers", Some(40), false, false),
    ]);
    assert_eq!(s.audio.unwrap().sink_name, "HDMI (VY249HGR)");
}

/// Trimmed from `pactl --format=json list sources` on the owner's machine.
const PACTL_SOURCES: &str = r#"[
 {"index":53,"name":"clean","description":"ES9280 Mic [RNNoise + Boost]","mute":false,"monitor_source":"","volume":{"mono":{"value_percent":"87%"}},"properties":{"object.id":"52"}},
 {"index":54,"name":"ath_eq.monitor","description":"Monitor of ATH-M40x Neutral EQ (JM80E)","mute":false,"monitor_source":"ath_eq","volume":{"mono":{"value_percent":"100%"}},"properties":{"object.id":"53","device.class":"monitor"}},
 {"index":79,"name":"jack","description":"600/700 Series Chipset On-Package HD Audio Stereo Microphone","mute":true,"monitor_source":"","volume":{"mono":{"value_percent":"100%"}},"properties":{"object.id":"78"}},
 {"index":80,"name":"dmic","description":"600/700 Series Chipset On-Package HD Audio Digital Microphone","mute":false,"monitor_source":"","volume":{"mono":{"value_percent":"74%"}},"properties":{"object.id":"79"}}]"#;

#[test]
fn microphones_are_listed_without_the_echoes_of_the_outputs() {
    let r = MapRunner::new(&[
        ("wpctl get-volume @DEFAULT_AUDIO_SINK@", Ok("Volume: 0.55\n")),
        ("env LC_ALL=C pactl --format=json list sources", Ok(PACTL_SOURCES)),
        ("env LC_ALL=C pactl get-default-source", Ok("clean\n")),
    ]);
    let got: Vec<_> = read_equip(&r).mics.iter().map(|k| (k.id, k.name.clone(), k.volume_pct, k.muted, k.is_default)).collect();
    assert_eq!(got, [
        (52, "ES9280 Mic [RNNoise + Boost]".to_string(), Some(87), false, true),
        (78, "Headset jack microphone".to_string(), Some(100), true, false),
        (79, "Laptop microphone".to_string(), Some(74), false, false),
    ]);
}

#[test]
fn choosing_a_microphone_does_not_open_a_muted_one() {
    let r = MapRunner::new(&[("wpctl set-default 78", Ok(""))]);
    p3r_actions::camp::set_default_mic(78, &r).unwrap();
}

#[test]
fn a_chosen_output_can_be_heard_and_each_output_has_its_own_volume() {
    let r = MapRunner::new(&[
        ("wpctl set-default 57", Ok("")),
        ("wpctl set-mute 57 0", Ok("")),
        ("wpctl set-mute 57 toggle", Ok("")),
        ("wpctl set-volume 57 45%", Ok("")),
    ]);
    set_default_sink(57, &r).unwrap();
    set_sink_volume(57, 45, &r).unwrap();
    toggle_sink_mute(57, &r).unwrap();
    let no_unmute = MapRunner::new(&[("wpctl set-default 57", Ok(""))]);
    assert!(set_default_sink(57, &no_unmute).is_err(), "choosing an output also unmutes it");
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
    assert_eq!((snap.net_bytes, snap.gpu_mhz), (Some((3000, 1000)), Some((650, 1300))));
    assert_eq!((snap.swap_used_mib, snap.swap_total_mib), (0, 0), "no swap");

    // A second later only the quick readings are taken again; df and the power service are not asked.
    let mut again = snap.clone();
    std::fs::write(proc.join("loadavg"), "1.00 1.50 1.00 1/200 99\n").unwrap();
    std::fs::write(bat.join("capacity"), "76\n").unwrap();
    again.read_again(&mut p3r_actions::vitals::Meter::new(&proc, &sys));
    assert_eq!((again.cpu_pct, again.battery_pct), (50, Some(76)));
    assert_eq!((&again.disks, &again.power), (&snap.disks, &snap.power));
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
        ("bluetoothctl devices Paired", Ok("Device AA:BB:CC:11:22:33 Headset\n")),
        ("bluetoothctl devices Connected", Ok("Device AA:BB:CC:11:22:33 Headset\n")),
        ("nmcli radio wifi", Ok("enabled\n")),
        ("nmcli -t -f UUID,TYPE,DEVICE connection show --active", Ok("u-1:802-11-wireless:wlan0\n")),
        ("nmcli -t -f NAME,UUID,TYPE connection show", Ok("Home:u-1:802-11-wireless\ndocker0:u-2:bridge\nlo:u-3:loopback\nWork:u-4:vpn\n")),
        ("nmcli -t -f IN-USE,SSID,SIGNAL,SECURITY,FREQ device wifi list --rescan no", Ok("*:Home:80:WPA2:5280 MHz\n")),
    ]);
    let cm = read_commu(&c_runner, false);
    assert_eq!(cm.wifi_enabled, Some(true));
    assert_eq!(cm.connections.len(), 2);
    assert!(cm.bluetooth.len() == 1 && cm.bluetooth[0].connected);
}

#[test]
fn the_calendar_shows_google_and_the_task_list_of_the_other_rice() {
    use p3r_actions::camp::{add_shared_tasks, CalendarDate, CalendarSnapshot, QuestSnapshot, QuestTask, SharedDays};
    let dir = tempfile::tempdir().unwrap();
    let shared = SharedDays { dir: dir.path().into() };
    let today = CalendarDate { year: 2026, month: 12, day: 27 };
    let read = || {
        let mut c = CalendarSnapshot { today, notes: vec![], synced: None };
        shared.fill(&mut c);
        c
    };
    assert_eq!((read().notes.len(), read().synced, shared.is_old()), (0, None, true));

    let put = |n: &str, t: &str| std::fs::write(dir.path().join(n), t).unwrap();
    put("gcal-events.json", r#"{"updatedAt":"2026-12-27T01:50:00+07:00","events":[
        {"id":"g1","title":"Exam","date":"2026-12-27","time":"14:00","note":"Room 5","kind":"event","done":false},
        {"id":"g2","title":"Early","date":"2026-12-27","time":"08:00","note":"","kind":"event","done":false},
        {"id":"g3","title":"Broken","date":"2026-02-30","time":"","note":"","kind":"event","done":false}]}"#);
    put("calendarcard.json", r#"{"x":5,"events":[{"id":"e1","title":"Report","date":"2026-12-20","time":"","note":"","kind":"deadline","done":false}]}"#);
    put("todo.json", r#"{"size":"2x2","items":[{"title":"Water","done":false},{"title":"Old","done":true}]}"#);
    let c = read();
    assert_eq!(c.synced.as_deref(), Some("12/27 01:50"));
    assert!(!shared.is_old());
    let on = |c: &CalendarSnapshot, day| c.on(CalendarDate { day, ..today }).iter().map(|n| n.title.clone()).collect::<Vec<_>>();
    assert_eq!(on(&c, 27), ["Early", "Exam", "Report", "Water", "Old"], "by time, then what is still to be done");
    assert_eq!(on(&c, 20), ["Report"]);
    assert!(on(&c, 28).is_empty());

    // Ticked here, ticked there; nothing else in the files changes.
    shared.toggle("card:e1").unwrap();
    shared.toggle("todo:0:Water").unwrap();
    assert_eq!(on(&read(), 27), ["Early", "Exam", "Water", "Old"], "an overdue one that is done is over");
    assert!(shared.tasks()[0].done);
    let raw = std::fs::read_to_string(dir.path().join("todo.json")).unwrap();
    assert!(raw.contains("2x2") && raw.contains("Old"));
    assert!(shared.toggle("todo:0:Other").is_err(), "the list changed meanwhile");

    // Removed here, removed there.
    assert!(shared.remove("todo:1:Other").is_err());
    shared.remove("todo:1:Old").unwrap();
    assert_eq!(shared.tasks().iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Water"]);
    assert!(std::fs::read_to_string(dir.path().join("todo.json")).unwrap().contains("2x2"));
    put("todo.json", r#"{"items":[{"title":"Water","done":true},{"title":"Old","done":true}]}"#);

    let example = QuestTask { id: "x".into(), title: "Example".into(), detail: String::new(), done: false };
    let mut q = QuestSnapshot { tasks: vec![example.clone()], ..Default::default() };
    add_shared_tasks(&mut q, false, true, shared.tasks());
    assert_eq!(q.tasks.len(), 2);
    let mut q = QuestSnapshot { tasks: vec![example], ..Default::default() };
    add_shared_tasks(&mut q, true, true, shared.tasks());
    assert_eq!((q.tasks.len(), q.tasks[2].title.as_str()), (3, "Example"));
}

#[test]
fn a_list_emptied_by_its_owner_stays_empty() {
    use p3r_actions::camp::{load_quest_tasks, remove_quest_task, SharedDays};
    let dir = tempfile::tempdir().unwrap();
    let own = dir.path().join("quests.json");
    std::fs::write(&own, r#"[{"id":"a","title":"One","done":true}]"#).unwrap();
    remove_quest_task(&own, "a").unwrap();
    assert!(load_quest_tasks(&own).is_empty(), "the examples do not come back");
    let shared = SharedDays { dir: dir.path().into() };
    assert!(!shared.has_task_list());
    std::fs::write(dir.path().join("todo.json"), r#"{"items":[{"title":"Last","done":true}]}"#).unwrap();
    shared.remove("todo:0:Last").unwrap();
    assert!(shared.tasks().is_empty() && shared.has_task_list());
}

/// Writes down what it was asked, and answers with one window.
struct Listener(std::cell::RefCell<Vec<String>>);

impl CmdRunner for Listener {
    fn run(&self, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError> {
        self.0.borrow_mut().push(format!("{program} {}", args.join(" ")));
        Ok(CmdOutput { stdout: r#"[{"id":7,"title":"t","app_id":"kitty","workspace_id":1,"is_focused":false}]"#.into(), stderr: String::new(), status: Some(0) })
    }
}

#[test]
fn what_is_done_to_a_window_names_it_and_goes_to_it_where_that_is_to_be_seen() {
    use p3r_actions::camp::{act_on_window, WindowAct};
    let asked = |id, act| {
        let l = Listener(Default::default());
        let r = act_on_window(id, act, &l);
        (r.is_ok(), l.0.into_inner().into_iter().filter(|c| c.contains(" action ")).map(|c| c.replace("niri msg action ", "")).collect::<Vec<_>>())
    };
    let focus = "focus-window --id 7";
    for (act, does) in [
        (WindowAct::Bring(2), vec!["move-window-to-workspace --window-id 7 --focus false 2", focus]),
        (WindowAct::SendTo(5), vec!["move-window-to-workspace --window-id 7 --focus false 5"]),
        (WindowAct::FullScreen, vec!["fullscreen-window --id 7", focus]),
        (WindowAct::Float, vec!["toggle-window-floating --id 7", focus]),
        (WindowAct::Centre, vec!["center-window --id 7", focus]),
        (WindowAct::Picture, vec!["screenshot-window --id 7"]),
    ] {
        assert_eq!(asked(7, act), (true, does.iter().map(|s| s.to_string()).collect()), "{act:?}");
    }
    assert_eq!(asked(8, WindowAct::Centre), (false, vec![]), "it is gone already");
}

#[test]
fn a_window_that_does_not_close_is_told_of() {
    use p3r_actions::camp::close_window;
    use std::time::Duration;
    /// The window goes after so many looks at the list.
    struct Goes(std::cell::Cell<u32>);
    impl CmdRunner for Goes {
        fn run(&self, _: &str, args: &[&str]) -> Result<CmdOutput, ActionError> {
            let listed = self.0.get() > 0;
            if args.contains(&"windows") {
                self.0.set(self.0.get().saturating_sub(1));
            }
            let stdout = if listed { r#"[{"id":7,"title":"t","app_id":"kitty","workspace_id":1,"is_focused":false}]"# } else { "[]" };
            Ok(CmdOutput { stdout: stdout.into(), stderr: String::new(), status: Some(0) })
        }
    }
    assert!(close_window(7, Duration::from_secs(5), &Goes(3.into())).is_ok());
    let stays = close_window(7, Duration::ZERO, &Goes(99.into())).unwrap_err().to_string();
    assert!(stays.contains("still open") && stays.contains("Go there"), "{stays}");
    assert!(close_window(7, Duration::ZERO, &Goes(0.into())).is_err(), "it was gone before");
}
