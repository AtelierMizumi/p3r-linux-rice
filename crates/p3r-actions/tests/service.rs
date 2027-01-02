//! One service of the user, as systemd tells it.
use p3r_actions::camp::parse_pacman_upgraded;
use p3r_actions::service::{carries_session, parse_service, ServiceFacts};

const RUNS: &str = "Description=PipeWire Multimedia Service\nActiveState=active\nSubState=running\nUnitFileState=disabled\nActiveEnterTimestamp=@1000\nMainPID=4069\nResult=success\nNRestarts=2\nMemoryCurrent=96825344\nCPUUsageNSec=698407830000\nTasksCurrent=2\n";

#[test]
fn a_running_service_is_read() {
    let f = parse_service(RUNS, 4600).unwrap();
    assert_eq!(f, ServiceFacts { active: true, failed: false, state: "running".into(), since_s: Some(3600), pid: Some(4069), memory: Some(96825344), cpu_s: Some(698), tasks: Some(2), restarts: 2, starts: "disabled".into(), result: "success".into() });
}

#[test]
fn what_is_not_set_is_not_a_number() {
    let t = "ActiveState=failed\nSubState=failed\nUnitFileState=\nActiveEnterTimestamp=\nMainPID=0\nResult=exit-code\nNRestarts=5\nMemoryCurrent=[not set]\nCPUUsageNSec=18446744073709551615\nTasksCurrent=[not set]\n";
    let f = parse_service(t, 10).unwrap();
    assert!(f.failed && !f.active);
    assert_eq!((f.since_s, f.pid, f.memory, f.cpu_s, f.tasks, f.restarts, f.result.as_str()), (None, None, None, None, None, 5, "exit-code"));
    assert_eq!(parse_service("", 10), None);
}

#[test]
fn what_the_session_stands_on_is_known() {
    for unit in ["niri.service", "dbus.service", "dbus-broker.service", "p3r-daemon.service", "plasma-kwin_wayland.service"] {
        assert!(carries_session(unit), "{unit}");
    }
    for unit in ["pipewire.service", "niri-helper.service", "app-dbus-viewer.service"] {
        assert!(!carries_session(unit), "{unit}");
    }
}

#[test]
fn only_the_packages_of_the_last_upgrade_are_listed() {
    let log = "[2026-12-01T10:00:00+0700] [PACMAN] starting full system upgrade\n\
        [2026-12-01T10:01:00+0700] [ALPM] upgraded old (1-1 -> 2-1)\n\
        [2026-12-20T10:00:00+0700] [PACMAN] starting full system upgrade\n\
        [2026-12-20T10:01:00+0700] [ALPM] upgraded linux (7.3-1 -> 7.4-1)\n\
        [2026-12-20T10:01:01+0700] [ALPM] installed tree (2-1)\n\
        [2026-12-20T10:01:02+0700] [ALPM] upgraded mesa (1:26.1-1 -> 1:26.2-1)\n\
        [2026-12-20T10:02:00+0700] [ALPM] transaction completed\n\
        [2026-12-21T10:01:02+0700] [ALPM] transaction started\n\
        [2026-12-21T10:01:02+0700] [ALPM] upgraded later (1-1 -> 1-2)\n";
    let got = parse_pacman_upgraded(log);
    let got: Vec<_> = got.iter().map(|u| (u.name.as_str(), u.from.as_str(), u.to.as_str())).collect();
    assert_eq!(got, [("linux", "7.3-1", "7.4-1"), ("mesa", "1:26.1-1", "1:26.2-1")]);
    assert!(parse_pacman_upgraded("nothing").is_empty());
}
