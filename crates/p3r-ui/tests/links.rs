//! Social Link: what the page says while a network is joined, and typing a password.
use p3r_actions::camp::{CommuSnapshot, SavedConnection, Warp, WarpState, WifiAp, WRONG_PASSWORD};
use p3r_actions::settings::MotionMode;
use p3r_data::Plg;
use p3r_ui::{camp_scene, CampCommand, CampEvent, CampOutcome, CampScreenKind, CampSnapshot, CampState};

fn ap(ssid: &str, signal: u8, security: &str, saved: Option<&str>) -> WifiAp {
    WifiAp { ssid: ssid.into(), signal, security: security.into(), saved: saved.map(Into::into), freq_mhz: 5280, ..Default::default() }
}

fn snap(in_use: Option<&str>) -> CommuSnapshot {
    let mut aps = vec![ap("Home", 80, "WPA2", Some("u-1")), ap("Phone", 70, "WPA2", Some("u-2")), ap("Cafe", 60, "WPA2", None), ap("Airport", 50, "OPEN", None), ap("Campus", 40, "WPA2 802.1X", None)];
    for a in &mut aps {
        a.in_use = Some(a.ssid.as_str()) == in_use;
    }
    aps.sort_by_key(|a| !a.in_use);
    let con = |n: &str, u: &str| SavedConnection { name: n.into(), conn_type: "802-11-wireless".into(), device: String::new(), active: in_use == Some(n), uuid: u.into() };
    CommuSnapshot { wifi_enabled: Some(true), connections: vec![con("Home", "u-1"), con("Phone", "u-2")], wifi_aps: aps, address: in_use.map(|_| "192.168.1.5".into()), ..Default::default() }
}

/// The Wi-Fi page with the cursor on `ssid`.
fn page(in_use: Option<&str>, ssid: &str) -> CampState {
    let s = snap(in_use);
    let at = s.wifi_aps.iter().position(|a| a.ssid == ssid).unwrap();
    let mut st = CampState::new(CampScreenKind::Commu, CampSnapshot::Commu(s), MotionMode::Balanced);
    st.apply(CampEvent::SelectTab(1));
    st.apply(CampEvent::SelectRow(at));
    st
}

fn texts(st: &CampState, role: &str) -> Vec<String> {
    let plg = Plg::from_json(include_bytes!("fixtures/small_plg.json")).unwrap();
    camp_scene(st, &plg).unwrap().texts.into_iter().filter(|t| t.role == role).map(|t| t.text).collect()
}
fn now_line(st: &CampState) -> String {
    texts(st, "link_now").concat()
}
/// The line on the card of `ssid`.
fn card(st: &CampState, ssid: &str) -> String {
    let i = texts(st, "camp_row_left").iter().position(|t| t == ssid).unwrap_or_else(|| panic!("{ssid} is not shown"));
    texts(st, "card_sub_centre")[i].clone()
}

fn run(o: CampOutcome) -> CampCommand {
    match o {
        CampOutcome::Run(c) => c,
        o => panic!("{o:?}"),
    }
}

#[test]
fn the_page_says_that_it_connects_and_then_that_it_is_connected() {
    let mut st = page(Some("Home"), "Phone");
    assert_eq!(now_line(&st), "Home, 192.168.1.5");
    assert_eq!((card(&st, "Home"), card(&st, "Phone")), ("Connected, 5 GHz".into(), "Saved, WPA2".into()));
    let cmd = run(st.apply(CampEvent::Confirm));
    st.set_busy(Some(cmd.clone()));
    assert_eq!((now_line(&st), card(&st, "Phone")), ("Connecting to Phone…".into(), "Connecting…".into()));
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::None, "one at a time");
    st.set_busy(None);
    st.finish(&cmd, &Ok(()));
    st.update_live(CampSnapshot::Commu(snap(Some("Phone"))));
    assert_eq!((now_line(&st), card(&st, "Phone"), card(&st, "Home")), ("Connected to Phone, 192.168.1.5".into(), "Connected, 5 GHz".into(), "Saved, WPA2".into()));
}

#[test]
fn a_failure_stays_on_the_card_and_a_wrong_password_can_be_typed_again() {
    let mut st = page(Some("Home"), "Phone");
    let cmd = run(st.apply(CampEvent::Confirm));
    st.finish(&cmd, &Err("Out of reach.".into()));
    assert_eq!((now_line(&st), card(&st, "Phone")), ("Phone: Out of reach.".into(), "Out of reach.".into()));
    assert!(matches!(run(st.apply(CampEvent::Confirm)), CampCommand::ConnectWifi(_)), "tried again");
    st.finish(&cmd, &Err(WRONG_PASSWORD.into()));
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::None);
    assert!(st.typing());
}

#[test]
fn a_new_network_asks_for_its_password_and_hides_it() {
    let mut st = page(Some("Home"), "Cafe");
    assert_eq!(card(&st, "Cafe"), "WPA2, needs a password");
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::None);
    assert!(st.typing());
    st.type_text("short");
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::None, "too short to be one");
    st.type_text(" one");
    assert_eq!(card(&st, "Cafe"), "•••••••••");
    st.erase(false);
    st.show_password();
    assert_eq!(card(&st, "Cafe"), "short on");
    let CampCommand::ConnectWifi(j) = run(st.apply(CampEvent::Confirm)) else { panic!() };
    assert_eq!((j.ssid.as_str(), j.saved, j.password.unwrap().0.as_str()), ("Cafe", None, "short on"));
    assert!(!st.typing());

    st.apply(CampEvent::Confirm);
    assert_eq!(st.apply(CampEvent::Back), CampOutcome::None, "Escape closes the field first");
    assert!(!st.typing());
    assert_eq!(st.apply(CampEvent::Back), CampOutcome::Back);
}

#[test]
fn an_open_network_connects_at_once_and_a_company_login_says_that_it_cannot() {
    let mut st = page(None, "Airport");
    assert_eq!(now_line(&st), "Not connected");
    assert!(matches!(run(st.apply(CampEvent::Confirm)), CampCommand::ConnectWifi(_)));
    let mut st = page(None, "Campus");
    assert_eq!((st.apply(CampEvent::Confirm), st.typing()), (CampOutcome::None, false));
    assert_eq!(card(&st, "Campus"), "Needs a login this menu cannot give");
}

#[test]
fn leaving_and_forgetting_ask_once_more() {
    let mut st = page(Some("Home"), "Home");
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::None);
    assert_eq!(card(&st, "Home"), "Enter again disconnects");
    st.apply(CampEvent::Down);
    st.apply(CampEvent::Up);
    assert_eq!(card(&st, "Home"), "Connected, 5 GHz", "moving away takes the question back");
    st.apply(CampEvent::Confirm);
    assert_eq!(run(st.apply(CampEvent::Confirm)), CampCommand::SetConnectionActive { name: "Home".into(), uuid: "u-1".into(), up: false });

    let mut st = page(Some("Home"), "Phone");
    assert_eq!(st.apply(CampEvent::Delete), CampOutcome::None);
    assert_eq!(card(&st, "Phone"), "Del again forgets it");
    assert_eq!(run(st.apply(CampEvent::Delete)), CampCommand::Forget { name: "Phone".into(), uuid: "u-2".into() });
    let mut st = page(Some("Home"), "Cafe");
    st.apply(CampEvent::Delete);
    assert_eq!(card(&st, "Cafe"), "WPA2, needs a password", "nothing is saved that could be forgotten");
}

#[test]
fn a_live_reading_moves_neither_the_cursor_nor_the_rows() {
    let mut st = page(Some("Home"), "Cafe");
    let mut s = snap(Some("Home"));
    s.wifi_aps[3].signal = 95; // Airport is now the strongest and the scan sorts it up
    s.wifi_aps.swap(1, 3);
    s.wifi_aps.push(ap("New", 99, "OPEN", None));
    st.update_live(CampSnapshot::Commu(s));
    let CampSnapshot::Commu(c) = st.snapshot() else { panic!() };
    assert_eq!(c.wifi_aps.iter().map(|a| a.ssid.as_str()).collect::<Vec<_>>(), ["Home", "Phone", "Cafe", "Airport", "Campus", "New"]);
    assert_eq!((st.selected(), c.wifi_aps[3].signal), (2, 95));
    // Not even the network joined moves: the next click would hit the one that slid under the pointer.
    st.update_live(CampSnapshot::Commu(snap(Some("Cafe"))));
    assert_eq!((st.selected(), card(&st, "Cafe")), (2, "Connected, 5 GHz".into()));
    // Rows above it that are gone take the cursor along; the one being typed for stays.
    let mut s = snap(None);
    s.wifi_aps.retain(|a| a.ssid != "Home");
    st.update_live(CampSnapshot::Commu(s.clone()));
    st.update_live(CampSnapshot::Commu(s.clone()));
    assert_eq!(st.selected(), 2, "one search may miss a network");
    st.update_live(CampSnapshot::Commu(s.clone()));
    assert_eq!(st.selected(), 1);
    st.apply(CampEvent::Confirm);
    assert!(st.typing());
    s.wifi_aps.retain(|a| a.ssid != "Cafe");
    for _ in 0..5 {
        st.update_live(CampSnapshot::Commu(s.clone()));
    }
    assert!(st.typing() && st.selected() == 1 && now_line(&st).contains("Cafe"));
}

#[test]
fn a_reading_is_believed_more_than_a_failure_remembered() {
    let mut st = page(Some("Home"), "Phone");
    let cmd = run(st.apply(CampEvent::Confirm));
    st.finish(&cmd, &Err("No answer in 30 seconds.".into()));
    st.update_live(CampSnapshot::Commu(snap(Some("Phone"))));
    assert_eq!((now_line(&st), card(&st, "Phone")), ("Phone, 192.168.1.5".into(), "Connected, 5 GHz".into()));
    // And the other way: a network that was joined and is lost again.
    st.finish(&cmd, &Ok(()));
    st.update_live(CampSnapshot::Commu(snap(None)));
    assert_eq!(now_line(&st), "Not connected");
}

#[test]
fn the_first_page_tells_the_same() {
    let mut st = page(Some("Home"), "Home");
    st.apply(CampEvent::SelectTab(0));
    st.apply(CampEvent::SelectRow(2));
    assert_eq!(card(&st, "Phone"), "Wi-Fi");
    let cmd = run(st.apply(CampEvent::Confirm));
    assert_eq!(cmd, CampCommand::SetConnectionActive { name: "Phone".into(), uuid: "u-2".into(), up: true });
    st.set_busy(Some(cmd.clone()));
    assert_eq!((now_line(&st), card(&st, "Phone")), ("Connecting to Phone…".into(), "Connecting…".into()));
    st.set_busy(None);
    st.finish(&cmd, &Err("Out of reach.".into()));
    assert_eq!(card(&st, "Phone"), "Out of reach.");
    st.apply(CampEvent::Delete);
    assert_eq!(run(st.apply(CampEvent::Delete)), CampCommand::Forget { name: "Phone".into(), uuid: "u-2".into() });
    let off = CampCommand::SetConnectionActive { name: "Home".into(), uuid: "u-1".into(), up: false };
    st.set_busy(Some(off));
    assert_eq!((now_line(&st), card(&st, "Home")), ("Disconnecting from Home…".into(), "Disconnecting…".into()));
    st.set_busy(Some(CampCommand::SetWifi(false)));
    assert_eq!((now_line(&st), card(&st, "Wi-Fi")), ("Turning Wi-Fi off…".into(), "Turning off…".into()));
    let mut s = snap(None);
    s.wifi_enabled = Some(false);
    st.set_busy(None);
    st.update_live(CampSnapshot::Commu(s));
    assert_eq!(now_line(&st), "Wi-Fi is off");
}

#[test]
fn of_two_profiles_with_one_name_only_the_chosen_one_is_meant() {
    let mut s = snap(None);
    s.connections[1].name = "Home".into();
    let mut st = CampState::new(CampScreenKind::Commu, CampSnapshot::Commu(s), MotionMode::Balanced);
    st.apply(CampEvent::SelectRow(2));
    let cmd = run(st.apply(CampEvent::Confirm));
    assert_eq!(cmd, CampCommand::SetConnectionActive { name: "Home".into(), uuid: "u-2".into(), up: true });
    st.set_busy(Some(cmd.clone()));
    assert_eq!(texts(&st, "card_sub_centre")[1..3], ["Wi-Fi", "Connecting…"]);
    st.set_busy(None);
    st.finish(&cmd, &Err("Out of reach.".into()));
    assert_eq!(texts(&st, "card_sub_centre")[1..3], ["Wi-Fi", "Out of reach."]);
}

#[test]
fn a_press_that_has_to_wait_is_answered_too() {
    let mut st = page(Some("Home"), "Phone");
    st.set_busy(Some(CampCommand::SyncCalendar { asked: false }));
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::None);
    assert_eq!(now_line(&st), "One moment, something else is still running…");
    st.set_busy(None);
    assert_eq!(now_line(&st), "Home, 192.168.1.5");
    st.set_scanning(true);
    assert_eq!(now_line(&st), "Looking for networks…");
    assert!(matches!(run(st.apply(CampEvent::Confirm)), CampCommand::ConnectWifi(_)), "a search does not keep anyone waiting");
}

#[test]
fn a_page_that_wants_a_sign_in_says_so() {
    let mut s = snap(Some("Home"));
    s.portal = true;
    let mut st = page(Some("Home"), "Home");
    st.update_live(CampSnapshot::Commu(s));
    assert_eq!(card(&st, "Home"), "Connected, sign in with the browser");
}

fn with_warp(state: WarpState, reason: &str) -> CampState {
    let s = CommuSnapshot { warp: Some(Warp { state, reason: reason.into() }), ..snap(Some("Home")) };
    CampState::new(CampScreenKind::Commu, CampSnapshot::Commu(s), MotionMode::Balanced)
}

#[test]
fn warp_stands_under_the_wifi_switch_and_the_rows_below_keep_their_meaning() {
    let mut st = with_warp(WarpState::On, "");
    assert_eq!(texts(&st, "camp_row_left")[..3], ["Wi-Fi", "WARP", "Home"]);
    assert_eq!((card(&st, "WARP"), now_line(&st)), ("Connected".into(), "Home, 192.168.1.5, WARP on".into()));
    st.apply(CampEvent::SelectRow(1));
    let cmd = run(st.apply(CampEvent::Confirm));
    assert_eq!(cmd, CampCommand::SetWarp(false));
    st.set_busy(Some(cmd));
    assert_eq!((card(&st, "WARP"), now_line(&st)), ("Disconnecting…".into(), "Disconnecting from WARP…".into()));
    st.set_busy(None);
    assert_eq!(st.apply(CampEvent::Delete), CampOutcome::None, "nothing to forget");
    st.apply(CampEvent::SelectRow(2));
    assert_eq!(run(st.apply(CampEvent::Confirm)), CampCommand::SetConnectionActive { name: "Home".into(), uuid: "u-1".into(), up: false });
    st.apply(CampEvent::SelectRow(3));
    assert_eq!(run(st.apply(CampEvent::Confirm)), CampCommand::SetConnectionActive { name: "Phone".into(), uuid: "u-2".into(), up: true });
}

#[test]
fn warp_tells_why_it_is_off_and_a_failed_switch_stays_on_its_card() {
    let mut st = with_warp(WarpState::Off, "The tunnel broke");
    assert_eq!(card(&st, "WARP"), "Off. The tunnel broke");
    assert_eq!(card(&with_warp(WarpState::Connecting, ""), "WARP"), "Connecting…");
    assert_eq!(card(&with_warp(WarpState::Stopped, ""), "WARP"), "Its service is not running");
    st.apply(CampEvent::SelectRow(1));
    let cmd = run(st.apply(CampEvent::Confirm));
    assert_eq!(cmd, CampCommand::SetWarp(true));
    assert!(st.finish(&cmd, &Err("Not connected after 15 seconds.".into())));
    assert_eq!(card(&st, "WARP"), "Not connected after 15 seconds.");
    let CampSnapshot::Commu(on) = with_warp(WarpState::On, "").snapshot().clone() else { panic!() };
    st.update_live(CampSnapshot::Commu(on));
    assert_eq!(card(&st, "WARP"), "Connected", "what is true now counts more");
}
