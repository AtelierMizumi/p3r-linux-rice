//! Social Link through a real compositor, with a stub in place of `nmcli`: no network of this machine is touched.
//! Run with: P3R_REQUIRE_WAYLAND=1 scripts/in-nested-niri.sh -- cargo test -p p3r-daemon --test nested_links
mod common;
use common::{key, Daemon, VirtualKeyboard};
use serde_json::json;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

const DIGIT_7: u32 = 8;
const TAB: u32 = 15;

/// "Home" is in use, "Cafe" is new and takes 2 s to join. A search takes 1 s and only then "Cafe" is there.
const NMCLI: &str = r#"#!/bin/sh
cd "$(dirname "$0")"
echo "$*" >> log
on=$(cat on 2>/dev/null || echo Home)
case "$*" in
  *"radio wifi") echo enabled ;;
  *"connection show --active") [ "$on" = Home ] && echo "u-1:802-11-wireless:wlan0" || echo "11111111-2222-3333-4444-555555555555:802-11-wireless:wlan0" ;;
  *"NAME,UUID,TYPE connection show") echo "Home:u-1:802-11-wireless"; [ -e saved ] && echo "Cafe:11111111-2222-3333-4444-555555555555:802-11-wireless" ;;
  *"-g connection.uuid"*) printf 'u-1\nHome\n\n'; [ -e saved ] && printf '11111111-2222-3333-4444-555555555555\nCafe\n\n' ;;
  *"wifi list --rescan"*)
    case "$*" in *no) ;; *) sleep 1; touch seen ;; esac
    [ "$on" = Home ] && echo "*:Home:80:WPA2:5280 MHz" || echo ":Home:80:WPA2:5280 MHz"
    [ -e seen ] && { [ "$on" = Cafe ] && echo "*:Cafe:60:WPA2:2437 MHz" || echo ":Cafe:60:WPA2:2437 MHz"; } ;;
  *"IP4.ADDRESS"*) echo 10.0.0.9/24 ;;
  *"connection add"*) touch saved; echo "Connection 'Cafe' (11111111-2222-3333-4444-555555555555) successfully added." ;;
  *"connection edit"*) cat > typed ;;
  *"connection up"*) sleep 2; echo Cafe > on ;;
esac
exit 0
"#;

#[test]
fn a_new_network_is_joined_from_the_keyboard() {
    if std::env::var("P3R_REQUIRE_WAYLAND").as_deref() != Ok("1") {
        eprintln!("skipped: set P3R_REQUIRE_WAYLAND=1 and run under scripts/in-nested-niri.sh");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let (bin, apps) = (tmp.path().join("bin"), tmp.path().join("applications"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&apps).unwrap();
    for (name, body) in [("nmcli", NMCLI), ("bluetoothctl", "#!/bin/sh\n"), ("warp-cli", "#!/bin/sh\nexit 127\n")] {
        std::fs::write(bin.join(name), body).unwrap();
        std::fs::set_permissions(bin.join(name), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let read = |f: &str| std::fs::read_to_string(bin.join(f)).unwrap_or_default();
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let mut kb = VirtualKeyboard::connect();
    let d = Daemon::start_with_env(&apps, &tmp.path().join("recents"), &[("PATH", &path)]);
    let secs = Duration::from_secs;
    d.ctl("toggle");
    d.wait_stat("focus", json!(true));
    kb.tap(DIGIT_7);
    d.wait_stat("screen", json!("commu"));
    // Nobody asks for this search and nothing but the page itself wakes the menu for it.
    d.wait_for("the search on opening", secs(5), |_| read("log").contains("--rescan auto"));
    std::thread::sleep(secs(2));
    kb.tap(TAB);
    kb.tap(key::DOWN);
    kb.tap(key::ENTER);
    for _ in 0..4 {
        kb.tap(key::A);
        kb.tap(key::B);
    }
    kb.tap(key::ENTER);
    d.wait_for("the password", secs(5), |_| read("typed").contains("abababab"));
    assert_eq!(read("typed"), "set wifi-sec.psk abababab\nsave persistent\nquit\n");
    // Pressed again while it connects: nothing may start twice.
    kb.tap(key::ENTER);
    d.wait_for("the network kept", secs(8), |_| read("log").contains("connection.autoconnect yes"));
    let before = read("log").matches("wifi list").count();
    d.wait_for("the page to read again", secs(9), |_| read("log").matches("wifi list").count() > before + 1);
    let log = read("log");
    assert_eq!(log.matches("connection up").count(), 1);
    assert!(!log.contains("abababab"), "the password is on a command line");
    assert!(!log.contains("connection down"));
    d.ctl("toggle");
    d.wait_stat("visible", json!(false));
    let closed = read("log").matches("wifi list").count();
    std::thread::sleep(secs(6));
    assert!(read("log").matches("wifi list").count() <= closed + 1, "a closed menu asks for nothing");
}
