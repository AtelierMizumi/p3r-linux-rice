//! Readings of the Stats page from a made-up /proc and /sys.
use p3r_actions::vitals::{Battery, Machine, Meter, Sample};
use std::path::Path;

fn put(root: &Path, file: &str, text: &str) {
    let p = root.join(file);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn process(root: &Path, pid: u32, name: &str, ticks: u64, pages: u64, shared: u64) {
    put(root, &format!("proc/{pid}/stat"), &format!("{pid} ({name}) S 1 1 1 0 -1 4194304 100 0 0 0 {ticks} 0 0 0 20 0 9 0 100 1000000 {pages} 18446744073709551615"));
    put(root, &format!("proc/{pid}/statm"), &format!("9000 {pages} {shared} 1 0 1 0"));
}

fn first(root: &Path) {
    put(root, "proc/stat", "cpu  100 0 100 800 0 0 0 0 0 0\ncpu0 1 1 1 1\ncpu1 1 1 1 1\nctxt 1\n");
    put(root, "proc/meminfo", "MemTotal: 16384000 kB\nMemAvailable: 8192000 kB\nCached: 4096000 kB\nShmem: 1024000 kB\n");
    put(root, "proc/mounts", "sysfs /sys sysfs rw 0 0\n/dev/nvme0n1p2 / btrfs rw 0 0\n");
    put(root, "proc/swaps", "Filename Type Size Used Priority\n/dev/zram0 partition 8192 0 100\n");
    put(root, "proc/vmstat", "pswpin 100\npswpout 50\n");
    put(root, "proc/diskstats", "259 0 nvme0n1 1 0 2000 0 1 0 4000 0 0 0 0\n259 2 nvme0n1p2 1 0 2000 0 1 0 4000 0 0 0 0\n252 0 dm-0 1 0 2000 0 1 0 4000 0 0 0 0\n");
    process(root, 10, "editor", 100, 50_000, 10_000);
    process(root, 11, "(sd) pam", 5, 100, 50);
    // A cable without traffic, the card in use, and a bridge without hardware.
    for (dev, rx, tx, real) in [("enp1s0", 0, 0, true), ("wlan0", 1000, 500, true), ("docker0", 9_000_000, 9, false)] {
        put(root, &format!("sys/class/net/{dev}/statistics/rx_bytes"), &rx.to_string());
        put(root, &format!("sys/class/net/{dev}/statistics/tx_bytes"), &tx.to_string());
        if real {
            put(root, &format!("sys/class/net/{dev}/device/vendor"), "0x8086\n");
        }
    }
    put(root, "sys/class/drm/card1/gt/gt0/rc6_residency_ms", "1000\n");
    put(root, "sys/class/drm/card1/device/vendor", "0x8086\n");
    put(root, "sys/class/drm/card0/gt/gt0/rc6_residency_ms", "0\n");
    put(root, "sys/class/drm/card0/device/vendor", "0x10de\n");
    for (i, mhz) in [(0, 2_000_000), (1, 3_000_000)] {
        put(root, &format!("sys/devices/system/cpu/cpu{i}/cpufreq/scaling_cur_freq"), &mhz.to_string());
        put(root, &format!("sys/devices/system/cpu/cpu{i}/cpufreq/cpuinfo_max_freq"), "4400000\n");
    }
}

fn second(root: &Path) {
    put(root, "proc/stat", "cpu  150 0 110 1000 40 0 0 0 0 0\ncpu0 1 1 1 1\ncpu1 1 1 1 1\n");
    put(root, "proc/vmstat", "pswpin 612\npswpout 50\n");
    put(root, "proc/diskstats", "259 0 nvme0n1 1 0 4048 0 1 0 4000 0 0 0 0\n259 2 nvme0n1p2 1 0 4048 0 1 0 4000 0 0 0 0\n252 0 dm-0 1 0 9999 0 1 0 4000 0 0 0 0\n");
    process(root, 10, "editor", 140, 50_000, 10_000);
    put(root, "sys/class/net/wlan0/statistics/rx_bytes", "5001000\n");
    put(root, "sys/class/net/wlan0/statistics/tx_bytes", "1000500\n");
    put(root, "sys/class/drm/card1/gt/gt0/rc6_residency_ms", "2500\n");
}

fn machine(change: impl Fn(&Path)) -> Machine {
    let dir = tempfile::tempdir().unwrap();
    first(dir.path());
    change(dir.path());
    let (proc, sys) = (dir.path().join("proc"), dir.path().join("sys"));
    let a = Sample::take(&proc, &sys);
    second(dir.path());
    let b = Sample::take(&proc, &sys);
    Machine::between(&proc, &sys, &a, &b, 2.0)
}

#[test]
fn rates_come_from_two_samples() {
    let m = machine(|_| ());
    assert_eq!(m.cpu_pct, Some(20), "waiting for a disk is not work");
    assert_eq!((m.cores, m.tasks), (2, 2));
    assert_eq!(m.clock_mhz, Some((2500, 4400)));
    // 40 ticks in two seconds are a fifth of one core.
    let (name, pct) = m.busiest.unwrap();
    assert_eq!((name.as_str(), pct.round()), ("editor", 20.0));
    let net = m.net.unwrap();
    assert_eq!((net.device.as_str(), net.down, net.up), ("wlan0", 2_500_000, 500_000));
    assert_eq!((net.received, net.sent), (5_001_000, 1_000_500));
    assert_eq!(m.disk_rate, Some((512 * 1024, 0)), "whole disks only, each byte once");
    assert_eq!(m.gpu_awake_pct, Some(25), "asleep for 1.5 of 2 seconds; the other maker's card is never asked");
    assert_eq!(m.swap_rate, Some((1024 * 1024, 0)));
    assert_eq!(m.swap_device.as_deref(), Some("zram0"));
    assert_eq!((m.disk_device.as_deref(), m.disk_fs.as_deref()), (Some("nvme0n1p2"), Some("btrfs")));
}

#[test]
fn memory_of_a_program_leaves_out_what_it_shares() {
    let m = machine(|r| {
        process(r, 20, "browser", 0, 30_000, 5_000);
        process(r, 21, "browser", 0, 30_000, 5_000);
    });
    assert_eq!(m.biggest, Some(("browser".into(), 50_000 * 4 / 1024)));
    assert_eq!((m.cached_mib, m.available_mib, m.shared_mib), (4000, 8000, 1000));
}

#[test]
fn heat_names_the_hottest_part_and_lets_a_sleeping_card_sleep() {
    let m = machine(|r| {
        for (h, name, temp, label) in [("hwmon0", "coretemp", 61_000, "Package id 0"), ("hwmon1", "nvme", 66_850, "Composite"), ("hwmon2", "nouveau", 90_000, "GPU")] {
            put(r, &format!("sys/class/hwmon/{h}/name"), name);
            put(r, &format!("sys/class/hwmon/{h}/temp1_input"), &temp.to_string());
            put(r, &format!("sys/class/hwmon/{h}/temp1_label"), label);
        }
        put(r, "sys/class/hwmon/hwmon0/temp1_crit", "100000");
        put(r, "sys/class/hwmon/hwmon0/temp2_input", "59000");
        put(r, "sys/class/hwmon/hwmon2/device/power/runtime_status", "suspended\n");
        put(r, "sys/class/hwmon/hwmon3/name", "acer");
        put(r, "sys/class/hwmon/hwmon3/fan1_input", "2400");
        put(r, "sys/class/hwmon/hwmon3/fan2_input", "0");
    });
    assert_eq!((m.package_c, m.crit_c), (Some(61.0), Some(100.0)));
    assert_eq!(m.hottest, Some(("NVMe drive".into(), 66.85)));
    assert_eq!(m.fans, vec![2400, 0]);
}

#[test]
fn a_battery_says_how_long_and_how_worn() {
    let bat = |status: &str| {
        let status = status.to_string();
        machine(move |r| {
            for (f, v) in [("capacity", "50"), ("status", status.as_str()), ("charge_now", "2000000"), ("charge_full", "4000000"), ("charge_full_design", "5000000"), ("current_now", "1000000"), ("voltage_now", "15000000"), ("cycle_count", "120")] {
                put(r, &format!("sys/class/power_supply/BAT1/{f}"), v);
            }
        })
        .battery
        .unwrap()
    };
    assert_eq!(bat("Discharging"), Battery { now_wh: 30.0, full_wh: 60.0, design_wh: 75.0, watts: Some(15.0), cycles: Some(120), minutes: Some(120) });
    assert_eq!(bat("Charging").minutes, Some(120));
    assert_eq!(bat("Full").minutes, None);
}

#[test]
fn the_identifier_of_an_encrypted_disk_is_not_shown() {
    let m = machine(|r| put(r, "proc/mounts", "/dev/mapper/luks-1234-abcd / btrfs rw 0 0\n"));
    assert_eq!(m.disk_device.as_deref(), Some("encrypted disk"));
}

#[test]
fn an_empty_machine_has_no_readings_and_no_made_up_ones() {
    let dir = tempfile::tempdir().unwrap();
    let s = Sample::take(dir.path(), dir.path());
    let m = Machine::between(dir.path(), dir.path(), &s, &s, 0.0);
    assert_eq!(m, Machine::default());
}

#[test]
fn the_meter_measures_since_it_was_last_read() {
    let dir = tempfile::tempdir().unwrap();
    first(dir.path());
    let mut meter = Meter::new(&dir.path().join("proc"), &dir.path().join("sys"));
    second(dir.path());
    assert_eq!(meter.read().cpu_pct, Some(20));
    assert_eq!(meter.read().cpu_pct, None, "no time has passed on the counters");
}
