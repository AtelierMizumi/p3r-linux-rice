//! Joining, leaving and forgetting networks. No test touches NetworkManager.
use p3r_actions::camp::{parse_warp, read_warp, set_warp, Warp, WarpState, forget_connection, join_wifi, parse_nmcli_wifi_list, read_links, wifi_lock, Scan, Secret, WifiJoin, WifiLock, WRONG_PASSWORD};
use p3r_actions::runner::{ActionError, CmdOutput, CmdRunner};
use std::cell::RefCell;

/// Answers by the first matching beginning of the command line; anything else succeeds without a word.
struct Fake {
    answers: Vec<(&'static str, Result<&'static str, &'static str>)>,
    ran: RefCell<Vec<String>>,
    typed: RefCell<Vec<String>>,
}

impl Fake {
    fn new(answers: &[(&'static str, Result<&'static str, &'static str>)]) -> Self {
        Self { answers: answers.to_vec(), ran: RefCell::default(), typed: RefCell::default() }
    }
    fn ran(&self) -> Vec<String> {
        self.ran.borrow().clone()
    }
}

impl CmdRunner for Fake {
    fn run(&self, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError> {
        let line = format!("{program} {}", args.join(" ")).replace("env LC_ALL=C ", "").replace("env HOME=/nonexistent ", "[no history] ");
        self.ran.borrow_mut().push(line.clone());
        match self.answers.iter().find(|(k, _)| line.starts_with(k)).map(|(_, a)| *a) {
            Some(Err(e)) => Err(ActionError::Failed { program: program.into(), code: Some(4), stderr: e.into() }),
            a => Ok(CmdOutput { status: Some(0), stdout: a.and_then(Result::ok).unwrap_or("").into(), stderr: String::new() }),
        }
    }
    fn run_typing(&self, _secs: u32, input: &str, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError> {
        self.typed.borrow_mut().push(input.into());
        self.run(program, args)
    }
}

const ADDED: (&str, Result<&str, &str>) = ("nmcli connection add", Ok("Connection 'Cafe' (11111111-2222-3333-4444-555555555555) successfully added.\n"));
const ID: &str = "uuid 11111111-2222-3333-4444-555555555555";

fn join(saved: Option<&str>, security: &str, password: Option<&str>) -> WifiJoin {
    WifiJoin { ssid: "Cafe".into(), security: security.into(), saved: saved.map(Into::into), password: password.map(|p| Secret(p.into())) }
}

#[test]
fn a_new_network_is_kept_only_once_it_has_worked_and_its_password_is_on_no_command_line() {
    let r = Fake::new(&[ADDED]);
    join_wifi(&join(None, "WPA2", Some("s3cret pass")), &r).unwrap();
    let ran = r.ran();
    assert_eq!(ran, [
        "nmcli connection add type wifi con-name Cafe ssid Cafe autoconnect no wifi-sec.key-mgmt wpa-psk".to_string(),
        format!("[no history] nmcli connection edit {ID}"),
        format!("nmcli -w 30 connection up {ID}"),
        format!("nmcli connection modify {ID} connection.autoconnect yes"),
    ]);
    assert_eq!(*r.typed.borrow(), ["set wifi-sec.psk s3cret pass\nsave persistent\nquit\n"]);
    assert!(!format!("{:?}", join(None, "WPA2", Some("s3cret pass"))).contains("s3cret"), "nor in a log");
}

#[test]
fn a_new_network_that_fails_leaves_nothing_behind_and_says_why() {
    let r = Fake::new(&[ADDED, ("nmcli -w 30 connection up", Err("Error: Connection activation failed: (7) Secrets were required, but not provided."))]);
    let e = join_wifi(&join(None, "WPA3", Some("wrong-password")), &r).unwrap_err().to_string();
    assert_eq!(e, WRONG_PASSWORD);
    let ran = r.ran();
    assert!(ran[0].ends_with("wifi-sec.key-mgmt sae"), "{}", ran[0]);
    assert_eq!(ran.last().unwrap(), &format!("nmcli connection delete {ID}"));
}

#[test]
fn saved_and_open_networks_need_no_password() {
    let r = Fake::new(&[]);
    join_wifi(&join(Some("u-1"), "WPA2", None), &r).unwrap();
    join_wifi(&join(None, "OPEN", None), &r).unwrap();
    assert_eq!(r.ran(), ["nmcli -w 30 connection up uuid u-1", "nmcli -w 30 device wifi connect Cafe"]);
    // A saved one whose password has changed gets the new one, and is not deleted when that is wrong too.
    let r = Fake::new(&[("nmcli -w 30 connection up", Err("Error: Connection activation failed: The Wi-Fi network could not be found"))]);
    let e = join_wifi(&join(Some("u-1"), "WPA2", Some("new-password")), &r).unwrap_err().to_string();
    assert_eq!(e, "Out of reach.");
    assert_eq!(r.ran(), ["[no history] nmcli connection edit uuid u-1", "nmcli -w 30 connection up uuid u-1"]);
}

#[test]
fn what_nmcli_echoes_of_a_password_reaches_nobody() {
    let r = Fake::new(&[ADDED, ("[no history] nmcli connection edit", Err("nmcli> set wifi-sec.psk s3cret pass")), ("nmcli -w 30 connection up", Err("something new"))]);
    let e = join_wifi(&join(None, "WPA2", Some("s3cret pass")), &r).unwrap_err().to_string();
    assert!(!e.contains("s3cret"), "{e}");
}

#[test]
fn a_password_that_nmcli_would_change_is_refused() {
    let r = Fake::new(&[ADDED]);
    for p in [" lead", "trail ", "two\nlines"] {
        assert!(join_wifi(&join(None, "WPA2", Some(p)), &r).is_err(), "{p:?}");
    }
    assert!(r.ran().is_empty());
}

#[test]
fn a_profile_says_why_it_failed_too() {
    let r = Fake::new(&[("nmcli -w 30 connection up uuid u-1", Err("Error: Timeout expired (30 seconds)"))]);
    let e = p3r_actions::camp::set_connection_active("u-1", true, &r).unwrap_err().to_string();
    assert_eq!(e, "No answer in 30 seconds.");
}

#[test]
fn a_secret_goes_to_the_program_and_not_into_the_error() {
    use p3r_actions::runner::OsRunner;
    assert!(OsRunner.run_typing(5, "s3cret\n", "grep", &["-qx", "s3cret"]).is_ok());
    let e = OsRunner.run_typing(5, "s3cret\n", "sh", &["-c", "cat; cat >&2; exit 3"]).unwrap_err();
    assert!(!format!("{e:?} {e}").contains("s3cret"));
    let t = std::time::Instant::now();
    assert!(OsRunner.run_typing(1, "", "sleep", &["20"]).is_err());
    assert!(t.elapsed().as_secs() < 5);
}

#[test]
fn a_network_says_what_it_takes_to_join_it() {
    for (s, want) in [("OPEN", WifiLock::Open), ("OWE", WifiLock::Open), ("WPA1 WPA2", WifiLock::Password), ("WPA3", WifiLock::Password), ("WPA2 802.1X", WifiLock::Other), ("WEP", WifiLock::Other)] {
        assert_eq!(wifi_lock(s), want, "{s}");
    }
}

#[test]
fn forgetting_deletes_that_very_profile() {
    let r = Fake::new(&[]);
    forget_connection("u-9", &r).unwrap();
    assert_eq!(r.ran(), ["nmcli connection delete uuid u-9"]);
}

#[test]
fn the_reading_knows_saved_networks_by_their_ssid_and_the_address_in_use() {
    let r = Fake::new(&[
        ("nmcli radio wifi", Ok("enabled\n")),
        ("nmcli -t -f UUID,TYPE,DEVICE connection show --active", Ok("u-1:802-11-wireless:wlan0\n")),
        ("nmcli -t -f NAME,UUID,TYPE connection show", Ok("Flat 2:u-1:802-11-wireless\nFlat 2:u-2:vpn\nlo:u-3:loopback\n")),
        ("nmcli -g connection.uuid,802-11-wireless.ssid connection show uuid u-1", Ok("u-1\nHome\\:Net\n\n")),
        ("nmcli -t -f IN-USE,SSID,SIGNAL,SECURITY,FREQ device wifi list --rescan auto", Ok("*:Home\\:Net:80:WPA2:5280 MHz\n:Cafe:50::2437 MHz\n")),
        ("nmcli -g IP4.ADDRESS device show wlan0", Ok("192.168.1.5/24\n")),
        ("nmcli networking connectivity", Ok("portal\n")),
    ]);
    let s = read_links(&r, Scan::Auto);
    assert_eq!((s.wifi_aps[0].saved.as_deref(), s.wifi_aps[1].saved.as_deref()), (Some("u-1"), None));
    assert_eq!((s.wifi_aps[0].band(), s.wifi_aps[1].band()), (Some("5 GHz"), Some("2.4 GHz")));
    assert_eq!((s.address.as_deref(), s.portal), (Some("192.168.1.5"), true));
    assert_eq!(s.connections.iter().map(|c| c.uuid.as_str()).collect::<Vec<_>>(), ["u-1", "u-2"]);
    assert_eq!(s.connections.iter().map(|c| c.active).collect::<Vec<_>>(), [true, false], "two of one name are still two");
}

#[test]
fn an_older_line_without_a_frequency_still_reads() {
    assert_eq!(parse_nmcli_wifi_list("*:Home:80:WPA2\n")[0].band(), None);
}

fn warp(state: WarpState, reason: &str) -> Warp {
    Warp { state, reason: reason.into() }
}

#[test]
fn warp_says_how_it_is_and_why_it_dropped() {
    assert_eq!(parse_warp(r#"{"status":"Connected","reason":"NetworkHealthy"}"#), Some(warp(WarpState::On, "")));
    assert_eq!(parse_warp(r#"{"status":"Connecting","reason":"EstablishingConnection"}"#), Some(warp(WarpState::Connecting, "")));
    assert_eq!(parse_warp(r#"{"status":"Disconnected","reason":"InternalTunnelError"}"#), Some(warp(WarpState::Off, "The tunnel broke")));
    // A reason may carry details.
    assert_eq!(parse_warp(r#"{"status":"Disconnected","reason":{"SettingsChanged":{"a":1}}}"#), Some(warp(WarpState::Off, "Its settings changed")));
    assert_eq!(parse_warp(r#"{"status":"Unable","reason":"Something new"}"#), Some(warp(WarpState::Off, "")));
    assert_eq!(parse_warp("Status update: Connected"), None);
}

#[test]
fn a_machine_without_warp_has_no_line_for_it_and_a_dead_service_is_told() {
    struct Code(i32);
    impl CmdRunner for Code {
        fn run(&self, program: &str, _: &[&str]) -> Result<CmdOutput, ActionError> {
            Err(ActionError::Failed { program: program.into(), code: Some(self.0), stderr: String::new() })
        }
    }
    assert_eq!(read_warp(&Code(127)), None);
    assert_eq!(read_warp(&Code(1)), Some(warp(WarpState::Stopped, "")));
}

#[test]
fn the_tunnel_of_warp_is_no_ordinary_connection() {
    let r = Fake::new(&[
        ("nmcli -t -f NAME,UUID,TYPE connection show", Ok("Home:u-1:802-11-wireless\nCloudflareWARP:u-9:tun\nWork:u-3:tun\n")),
        ("warp-cli -j status", Ok(r#"{"status":"Connected","reason":"NetworkHealthy"}"#)),
    ]);
    let s = read_links(&r, Scan::No);
    assert_eq!(s.connections.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Home", "Work"]);
    assert_eq!(s.warp, Some(warp(WarpState::On, "")));
}

#[test]
fn switching_warp_waits_until_it_is_so_and_never_accepts_its_terms() {
    let now = std::time::Duration::ZERO;
    let r = Fake::new(&[("warp-cli -j status", Ok(r#"{"status":"Connected","reason":"NetworkHealthy"}"#))]);
    set_warp(true, now, &r).unwrap();
    assert_eq!(r.ran(), ["warp-cli connect", "warp-cli -j status"]);
    // It never goes off.
    assert_eq!(set_warp(false, now, &r).unwrap_err().to_string(), "Still connected after 15 seconds.");
    let r = Fake::new(&[("warp-cli connect", Err("Error: Terms of Service were not accepted"))]);
    assert_eq!(set_warp(true, now, &r).unwrap_err().to_string(), "Open the WARP app once and accept its terms.");
    assert!(!r.ran().concat().contains("accept-tos"));
}
