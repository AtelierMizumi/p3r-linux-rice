use p3r_actions::runner::{ActionError, CmdOutput, CmdRunner, OsRunner};
use p3r_actions::settings::{
    read_audio, read_display, read_input, read_network, read_power,
    set_brightness, set_power_profile, set_volume, set_wifi, toggle_mute,
};
use p3r_actions::system::{run_power_action, PowerAction};
use std::collections::VecDeque;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

static ENV: Mutex<()> = Mutex::new(());

fn lock_env() -> MutexGuard<'static, ()> {
    ENV.lock().unwrap_or_else(|e| e.into_inner())
}

type RecordedCall = (String, Vec<String>);

struct FakeRunner {
    calls: Mutex<Vec<RecordedCall>>,
    responses: Mutex<VecDeque<Result<CmdOutput, ActionError>>>,
}

impl FakeRunner {
    fn new(responses: Vec<Result<CmdOutput, ActionError>>) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            responses: Mutex::new(responses.into()),
        }
    }

    fn ok(stdout: &str) -> Result<CmdOutput, ActionError> {
        Ok(CmdOutput {
            status: Some(0),
            stdout: stdout.to_string(),
            stderr: String::new(),
        })
    }

    fn calls(&self) -> Vec<RecordedCall> {
        self.calls.lock().unwrap().clone()
    }
}

impl CmdRunner for FakeRunner {
    fn run(&self, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError> {
        self.calls.lock().unwrap().push((
            program.to_string(),
            args.iter().map(|s| (*s).to_string()).collect(),
        ));
        self.responses
            .lock()
            .unwrap()
            .pop_front()
            .expect("FakeRunner ran out of scripted responses")
    }
}

fn stub(dir: &Path, name: &str, body: &str) -> String {
    let p = dir.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p.display().to_string()
}

#[test]
fn power_actions_invoke_expected_commands_and_report_failures() {
    let runner = FakeRunner::new(vec![
        FakeRunner::ok(""),
        FakeRunner::ok(""),
        FakeRunner::ok(""),
        FakeRunner::ok(""),
        Err(ActionError::Failed {
            program: "systemctl".into(),
            code: Some(1),
            stderr: "Access denied".into(),
        }),
    ]);

    run_power_action(PowerAction::Lock, &runner).unwrap();
    run_power_action(PowerAction::Sleep, &runner).unwrap();
    run_power_action(PowerAction::Restart, &runner).unwrap();
    run_power_action(PowerAction::LogOut, &runner).unwrap();

    let off = FakeRunner::new(vec![FakeRunner::ok("")]);
    run_power_action(PowerAction::ShutDown, &off).unwrap();
    assert_eq!(off.calls(), [("systemctl".to_string(), vec!["poweroff".to_string()])]);

    let err = run_power_action(PowerAction::Sleep, &runner).unwrap_err();
    assert!(matches!(err, ActionError::Failed { .. }), "{err}");
    let msg = err.to_string();
    assert!(msg.contains("systemctl"), "{msg}");
    assert!(msg.contains("Access denied"), "{msg}");

    let calls = runner.calls();
    assert_eq!(
        calls[0],
        ("loginctl".into(), vec!["lock-session".into()])
    );
    assert_eq!(calls[1], ("systemctl".into(), vec!["suspend".into()]));
    assert_eq!(calls[2], ("systemctl".into(), vec!["reboot".into()]));
    assert_eq!(
        calls[3],
        (
            "niri".into(),
            vec![
                "msg".into(),
                "action".into(),
                "quit".into(),
                "--skip-confirmation".into()
            ]
        )
    );
    for (prog, args) in &calls {
        assert_ne!(prog, "sudo");
        assert!(!args.iter().any(|a| a == "sudo"));
    }
}

#[test]
fn wpctl_parses_volume_and_muted_and_rejects_garbage() {
    let runner = FakeRunner::new(vec![
        FakeRunner::ok("Volume: 0.65\n"),
        FakeRunner::ok("id 58, type PipeWire:Interface:Node\n  * node.description = \"Desk Speakers\"\n"),
        FakeRunner::ok("Volume: 0.42 [MUTED]\n"),
        Err(ActionError::Failed {
            program: "wpctl".into(),
            code: Some(1),
            stderr: "inspect failed".into(),
        }),
        FakeRunner::ok(""),
        FakeRunner::ok("Volume: NaN\n"),
        FakeRunner::ok("Volume: -0.5\n"),
        FakeRunner::ok("Volume: -0.0\n"),
        FakeRunner::ok("not-volume\n"),
        FakeRunner::ok(""),
        FakeRunner::ok(""),
    ]);

    let a1 = read_audio(&runner).unwrap();
    assert_eq!(a1.volume_pct, 65);
    assert!(!a1.muted);
    assert_eq!(a1.sink_name, "Desk Speakers");

    let a2 = read_audio(&runner).unwrap();
    assert_eq!(a2.volume_pct, 42);
    assert!(a2.muted);
    assert_eq!(a2.sink_name, "Default Audio Sink");

    for case in ["empty", "NaN", "negative", "negative zero", "prefix"] {
        let err = read_audio(&runner).unwrap_err();
        assert!(
            matches!(err, ActionError::Parse(_)),
            "expected Parse error for {case}, got {err:?}"
        );
    }

    set_volume(200, &runner).unwrap();
    toggle_mute(&runner).unwrap();

    let calls = runner.calls();
    assert_eq!(
        calls[calls.len() - 2],
        (
            "wpctl".into(),
            vec!["set-volume".into(), "@DEFAULT_AUDIO_SINK@".into(), "150%".into()]
        )
    );
    assert_eq!(
        calls[calls.len() - 1],
        (
            "wpctl".into(),
            vec!["set-mute".into(), "@DEFAULT_AUDIO_SINK@".into(), "toggle".into()]
        )
    );
}

#[test]
fn brightness_handles_zero_max_without_panicking_and_clamps_set() {
    let u64_max = u64::MAX.to_string();
    let u64_half = (u64::MAX / 2).to_string();
    let runner = FakeRunner::new(vec![
        FakeRunner::ok("0\n"),
        FakeRunner::ok("0\n"),
        FakeRunner::ok("128\n"),
        FakeRunner::ok("255\n"),
        FakeRunner::ok(
            r#"{"eDP-1":{"name":"eDP-1","modes":[{"width":1920,"height":1080,"refresh_rate":60000}],"current_mode":0,"logical":{"width":1920,"height":1080}}}"#,
        ),
        FakeRunner::ok(&format!("{u64_max}\n")),
        FakeRunner::ok(&format!("{u64_max}\n")),
        FakeRunner::ok("{}"),
        FakeRunner::ok(&format!("{u64_half}\n")),
        FakeRunner::ok(&format!("{u64_max}\n")),
        FakeRunner::ok("{}"),
        FakeRunner::ok(""),
        FakeRunner::ok(""),
    ]);

    let zero_res = read_display(&runner);
    assert!(
        matches!(zero_res, Err(ActionError::Parse(_))),
        "max==0 should return Parse error without panicking, got {zero_res:?}"
    );

    let ok_res = read_display(&runner).unwrap();
    assert_eq!(ok_res.brightness_pct, Some(50));
    assert_eq!(ok_res.outputs.len(), 1);
    assert!(ok_res.outputs[0].contains("eDP-1"), "{:?}", ok_res.outputs);
    assert!(ok_res.outputs[0].contains("1920x1080"), "{:?}", ok_res.outputs);

    let max_res = read_display(&runner).unwrap();
    assert_eq!(max_res.brightness_pct, Some(100));

    let half_res = read_display(&runner).unwrap();
    assert_eq!(half_res.brightness_pct, Some(50));

    set_brightness(0, &runner).unwrap();
    set_brightness(250, &runner).unwrap();

    let calls = runner.calls();
    assert_eq!(
        calls[calls.len() - 2],
        ("brightnessctl".into(), vec!["set".into(), "1%".into()])
    );
    assert_eq!(
        calls[calls.len() - 1],
        ("brightnessctl".into(), vec!["set".into(), "100%".into()])
    );
}

#[test]
fn nmcli_parses_wifi_and_escaped_colons_and_utf8_ssids() {
    let runner = FakeRunner::new(vec![
        FakeRunner::ok("enabled\n"),
        FakeRunner::ok("My\\:WiFi\\:Tiếng Việt:802-11-wireless:wlan0\nCorp\\\\Net:ethernet:eth0\n"),
        FakeRunner::ok("disabled\n"),
        FakeRunner::ok(""),
        FakeRunner::ok(""),
        FakeRunner::ok(""),
    ]);

    let net1 = read_network(&runner).unwrap();
    assert_eq!(net1.wifi_enabled, Some(true));
    assert_eq!(net1.active_connections.len(), 2);
    assert!(
        net1.active_connections[0].contains("My:WiFi:Tiếng Việt"),
        "{:?}",
        net1.active_connections
    );
    assert!(
        !net1.active_connections[0].contains("\\:"),
        "{:?}",
        net1.active_connections
    );
    assert!(
        net1.active_connections[1].contains("Corp\\Net"),
        "{:?}",
        net1.active_connections
    );

    let net2 = read_network(&runner).unwrap();
    assert_eq!(net2.wifi_enabled, Some(false));
    assert!(net2.active_connections.is_empty());

    set_wifi(true, &runner).unwrap();
    set_wifi(false, &runner).unwrap();

    let calls = runner.calls();
    assert_eq!(
        calls[calls.len() - 2],
        ("nmcli".into(), vec!["radio".into(), "wifi".into(), "on".into()])
    );
    assert_eq!(
        calls[calls.len() - 1],
        ("nmcli".into(), vec!["radio".into(), "wifi".into(), "off".into()])
    );
}

/// A machine without the power profile service.
struct NoService;

impl CmdRunner for NoService {
    fn run(&self, program: &str, _: &[&str]) -> Result<CmdOutput, ActionError> {
        Err(ActionError::Spawn { program: program.into(), message: "not found".into() })
    }
}

#[test]
fn power_profiles_go_through_the_service_which_may_write_what_we_may_not() {
    const ANSWER: &str = r#"{"type":"a{sv}","data":[{"ActiveProfile":{"type":"s","data":"balanced"},"Profiles":{"type":"aa{sv}","data":[{"Profile":{"type":"s","data":"power-saver"}},{"Profile":{"type":"s","data":"balanced"}},{"Profile":{"type":"s","data":"performance"}}]}}]}"#;
    let sysfs = tempfile::tempdir().unwrap();
    let acpi = sysfs.path().join("firmware/acpi");
    std::fs::create_dir_all(&acpi).unwrap();
    std::fs::write(acpi.join("platform_profile"), "quiet\n").unwrap();
    std::fs::write(acpi.join("platform_profile_choices"), "low-power quiet\n").unwrap();

    let r = FakeRunner::new(vec![FakeRunner::ok(ANSWER), FakeRunner::ok(ANSWER), FakeRunner::ok("")]);
    let p = read_power(sysfs.path(), &r).unwrap();
    assert_eq!((p.profile.as_deref(), p.choices), (Some("balanced"), vec!["power-saver".to_string(), "balanced".into(), "performance".into()]));
    set_power_profile(sysfs.path(), &r, "performance").unwrap();
    let last = r.calls().pop().unwrap();
    assert_eq!((last.0.as_str(), last.1[1].as_str(), last.1.last().unwrap().as_str()), ("busctl", "set-property", "performance"));
    assert_eq!(std::fs::read_to_string(acpi.join("platform_profile")).unwrap(), "quiet\n", "the file is left to the service");

    let r = FakeRunner::new(vec![FakeRunner::ok(ANSWER)]);
    assert!(set_power_profile(sysfs.path(), &r, "turbo").is_err());
    assert_eq!(r.calls().len(), 1, "an unknown one is not even sent");
}

#[test]
fn power_profile_rejects_unknown_choice_and_surfaces_permission_error() {
    let sysfs = tempfile::tempdir().unwrap();
    let acpi = sysfs.path().join("firmware/acpi");
    let bat = sysfs.path().join("class/power_supply/BAT0");
    std::fs::create_dir_all(&acpi).unwrap();
    std::fs::create_dir_all(&bat).unwrap();

    let profile_path = acpi.join("platform_profile");
    let choices_path = acpi.join("platform_profile_choices");
    std::fs::write(&profile_path, "balanced\n").unwrap();
    std::fs::write(&choices_path, "low-power balanced performance\n").unwrap();
    std::fs::write(bat.join("capacity"), "84\n").unwrap();
    std::fs::write(bat.join("status"), "Discharging\n").unwrap();

    let state = read_power(sysfs.path(), &NoService).unwrap();
    assert_eq!(state.profile.as_deref(), Some("balanced"));
    assert_eq!(state.choices, vec!["low-power", "balanced", "performance"]);
    assert_eq!(state.battery_summary.as_deref(), Some("84% (Discharging)"));

    let unknown_err = set_power_profile(sysfs.path(), &NoService, "turbo-ultra").unwrap_err();
    assert!(
        matches!(unknown_err, ActionError::Unavailable(_) | ActionError::Parse(_)),
        "{unknown_err:?}"
    );

    set_power_profile(sysfs.path(), &NoService, "performance").unwrap();
    assert_eq!(std::fs::read_to_string(&profile_path).unwrap().trim(), "performance");

    if !rustix::process::getuid().is_root() {
        std::fs::set_permissions(&profile_path, std::fs::Permissions::from_mode(0o444)).unwrap();
        let perm_err = set_power_profile(sysfs.path(), &NoService, "low-power").unwrap_err();
        assert!(matches!(perm_err, ActionError::Io(_)), "{perm_err:?}");
        let msg = perm_err.to_string();
        assert!(
            msg.contains(&profile_path.display().to_string()),
            "error should name profile path: {msg}"
        );
        // Restore writable perm so TempDir cleanup is clean.
        let _ = std::fs::set_permissions(&profile_path, std::fs::Permissions::from_mode(0o644));
    }
}

#[test]
fn os_runner_strips_daemon_vulkan_restriction_and_private_env() {
    let _g = lock_env();
    let d = tempfile::tempdir().unwrap();
    let script = stub(
        d.path(),
        "print_env.sh",
        "printf '%s|%s|%s|%s|%s' \"${P3R_APPS_DIR:-unset}\" \"${P3R_RECENTS:-unset}\" \"${P3R_PACK:-unset}\" \"${VK_DRIVER_FILES:-unset}\" \"${P3R_DRIVER_RESTRICTED:-unset}\"",
    );

    std::env::set_var("P3R_APPS_DIR", "/a");
    std::env::set_var("P3R_RECENTS", "/r");
    std::env::set_var("P3R_PACK", "/p");
    std::env::set_var("VK_DRIVER_FILES", "/intel.json");
    std::env::set_var("P3R_DRIVER_RESTRICTED", "/intel.json");

    let runner = OsRunner;
    let out = runner.run(&script, &[]).unwrap();
    assert_eq!(out.stdout, "unset|unset|unset|unset|unset");

    // User-chosen VK_DRIVER_FILES without matching restriction marker must be preserved.
    std::env::set_var("VK_DRIVER_FILES", "/user.json");
    std::env::remove_var("P3R_DRIVER_RESTRICTED");
    let out2 = runner.run(&script, &[]).unwrap();
    assert_eq!(out2.stdout, "unset|unset|unset|/user.json|unset");

    for k in [
        "P3R_APPS_DIR",
        "P3R_RECENTS",
        "P3R_PACK",
        "VK_DRIVER_FILES",
        "P3R_DRIVER_RESTRICTED",
    ] {
        std::env::remove_var(k);
    }

    let missing = runner.run("/definitely/missing/p3r-binary", &[]).unwrap_err();
    assert!(matches!(missing, ActionError::Spawn { .. }), "{missing:?}");

    let fail_script = stub(
        d.path(),
        "fail.sh",
        "printf 'line1\\n\\tline2 ' >&2; i=0; while [ $i -lt 180 ]; do printf 'ế' >&2; i=$((i+1)); done; exit 7",
    );
    let failed = runner.run(&fail_script, &[]).unwrap_err();
    match failed {
        ActionError::Failed { code, stderr, .. } => {
            assert_eq!(code, Some(7));
            assert!(!stderr.contains('\n') && !stderr.contains('\t'));
            assert!(stderr.contains("line1 line2"), "{stderr:?}");
            assert!(stderr.ends_with('…'), "{stderr:?}");
            assert_eq!(stderr.chars().count(), 161, "{stderr:?}");
            assert!(stderr.contains('ế'), "{stderr:?}");
        }
        other => panic!("expected Failed, got {other:?}"),
    }
}

#[test]
fn input_and_snapshot_aggregate_backend_results() {
    let sysfs = tempfile::tempdir().unwrap();
    let runner = FakeRunner::new(vec![
        // audio
        FakeRunner::ok("Volume: 0.75\n"),
        FakeRunner::ok("  * node.nick = \"Headphones\"\n"),
        // display
        Err(ActionError::Failed {
            program: "brightnessctl".into(),
            code: Some(1),
            stderr: "no backlight".into(),
        }),
        FakeRunner::ok(r#"{"DP-1":{"name":"DP-1","logical":{"width":2560,"height":1440}}}"#),
        // network
        FakeRunner::ok("disabled\n"),
        FakeRunner::ok(""),
        // power: no such service
        Err(ActionError::Unavailable("busctl".into())),
        // input (fcitx5 missing -> best-effort "not running", niri keyboard-layouts)
        Err(ActionError::Spawn {
            program: "fcitx5-remote".into(),
            message: "not found".into(),
        }),
        FakeRunner::ok(r#"{"names":["English (US)","Vietnamese"],"current_idx":1}"#),
    ]);

    let audio = read_audio(&runner).unwrap();
    let display = read_display(&runner).unwrap();
    let network = read_network(&runner).unwrap();
    let power = read_power(sysfs.path(), &runner).unwrap();
    let input = read_input(&runner).unwrap();
    assert_eq!(audio.volume_pct, 75);
    assert_eq!(audio.sink_name, "Headphones");
    assert_eq!(display.brightness_pct, None);
    assert_eq!(display.outputs, vec!["DP-1 (2560x1440)"]);
    assert_eq!(network.wifi_enabled, Some(false));
    assert_eq!(power.profile, None);
    assert_eq!(input.ime_status, "not running");
    assert_eq!(input.keyboard_layout, "Vietnamese");

    // Verify direct read_input for 0/1/2 codes as well
    let r2 = FakeRunner::new(vec![
        FakeRunner::ok("2\n"),
        FakeRunner::ok(r#"{"names":["English (US)"],"current_idx":0}"#),
    ]);
    let inp = read_input(&r2).unwrap();
    assert_eq!(inp.ime_status, "active");
    assert_eq!(inp.keyboard_layout, "English (US)");
}

#[test]
fn focusing_a_window_that_is_gone_is_an_error() {
    // niri answers 0 for an unknown id, so the list has to be asked first.
    let list = r#"[{"id":7,"title":"Docs","app_id":"firefox","workspace_id":1,"is_focused":false}]"#;
    let gone = FakeRunner::new(vec![FakeRunner::ok(list)]);
    let err = p3r_actions::camp::focus_niri_window(42, &gone).unwrap_err();
    assert_eq!(err.to_string(), "That window is already closed");
    assert_eq!(gone.calls().len(), 1, "no focus request for a closed window");

    let open = FakeRunner::new(vec![FakeRunner::ok(list), FakeRunner::ok("")]);
    p3r_actions::camp::focus_niri_window(7, &open).unwrap();
    assert_eq!(open.calls()[1].1, ["msg", "action", "focus-window", "--id", "7"]);
}
