//! The second layer of Persona and Social Link: one window or one connection, large.
use p3r_actions::camp::{BluetoothDevice, CommuSnapshot, NiriWindow, NiriWorkspace, PersonaSnapshot, SavedConnection, WifiAp};
use p3r_ui::detail::{Move, WindowAct, ACTS};
use p3r_ui::{CampCommand, CampEvent, CampOutcome, CampScreenKind, CampSnapshot, CampState};

fn window(id: u64, ws: u64) -> NiriWindow {
    NiriWindow { id, title: format!("Window {id}"), app_id: "kitty".into(), workspace_id: Some(ws), is_focused: false, place: Some((1, 1)), size: (952, 1008), pid: Some(100 + id as u32) }
}

fn floor(id: u64, output: &str) -> NiriWorkspace {
    NiriWorkspace { id, idx: id as u8, name: None, output: Some(output.into()), is_active: id == 2, is_focused: id == 2, window_count: 0, front: None }
}

fn windows(ids: &[u64]) -> CampSnapshot {
    CampSnapshot::Persona(PersonaSnapshot { windows: ids.iter().map(|i| window(*i, 1)).collect(), workspaces: vec![floor(1, "a"), floor(2, "a"), floor(3, "a"), floor(9, "b")] })
}

fn persona(ids: &[u64]) -> CampState {
    CampState::new(CampScreenKind::Persona, windows(ids))
}

fn ap(ssid: &str) -> WifiAp {
    WifiAp { ssid: ssid.into(), signal: 70, security: "WPA2".into(), ..Default::default() }
}

fn links(aps: &[&str]) -> CampSnapshot {
    CampSnapshot::Commu(CommuSnapshot {
        wifi_enabled: Some(true),
        connections: vec![SavedConnection { name: "Dorm".into(), conn_type: "802-11-wireless".into(), device: String::new(), active: false, uuid: "u".into() }],
        wifi_aps: aps.iter().map(|s| ap(s)).collect(),
        bluetooth: vec![BluetoothDevice { mac: "AA".into(), name: "Headphones".into(), connected: false, paired: true, battery: Some(60), sort: String::new() }],
        ..Default::default()
    })
}

fn commu(aps: &[&str]) -> CampState {
    CampState::new(CampScreenKind::Commu, links(aps))
}

fn open(st: &CampState) -> bool {
    st.detail().is_open()
}

#[test]
fn space_opens_it_the_arrows_turn_and_escape_goes_back_to_the_list() {
    let mut st = persona(&[1, 2, 3]);
    st.apply(CampEvent::Down);
    assert_eq!((st.apply(CampEvent::Mute), open(&st), st.detail().moved()), (CampOutcome::None, true, Move::Open));
    st.apply(CampEvent::Right);
    assert_eq!((st.selected(), st.detail().moved()), (2, Move::Turn { from: 1, on: true }));
    st.apply(CampEvent::Right);
    assert_eq!(st.selected(), 0, "round");
    st.apply(CampEvent::Left);
    assert_eq!((st.selected(), st.detail().moved(), st.tab()), (2, Move::Turn { from: 0, on: false }, 0));
    assert_eq!((st.apply(CampEvent::Back), open(&st), st.detail().moved(), st.selected()), (CampOutcome::None, false, Move::Close, 2));
    assert_eq!(st.apply(CampEvent::Back), CampOutcome::Back);
}

#[test]
fn what_was_read_stays_on_the_page_while_it_leaves() {
    use p3r_actions::program::ProgramUse;
    let mut st = persona(&[1, 2]);
    st.apply(CampEvent::Mute);
    assert_eq!(st.detail().meters()[1].value, "...", "nothing is known yet");
    st.detail_mut().read(Some(ProgramUse { memory_mib: 300, memory_total_mib: 1000, cpu_pct: Some(12.0), ..Default::default() }));
    st.detail_mut().read_age = 1.0;
    let said = st.detail().meters();
    st.apply(CampEvent::Back);
    assert_eq!(st.detail().meters(), said);
}

#[test]
fn one_alone_does_not_turn() {
    let mut st = persona(&[1]);
    st.apply(CampEvent::Mute);
    let turns = st.detail().turns();
    st.apply(CampEvent::Right);
    assert_eq!((st.detail().turns(), st.detail().moved()), (turns, Move::Open));
}

#[test]
fn rows_without_more_to_tell_keep_their_space_key_and_are_passed_by() {
    // Wi-Fi, Dorm, Headphones, More.
    let mut st = commu(&[]);
    st.apply(CampEvent::Last);
    assert!(!st.has_detail(3));
    assert_eq!((st.apply(CampEvent::Mute), open(&st)), (CampOutcome::Run(CampCommand::OpenNetworkSettings), false));
    st.apply(CampEvent::Up);
    st.apply(CampEvent::Mute);
    assert!(open(&st));
    st.apply(CampEvent::Right);
    assert_eq!(st.selected(), 0, "not on More");
    st.apply(CampEvent::Left);
    assert_eq!(st.selected(), 2);
    let mut floors = persona(&[1]);
    floors.apply(CampEvent::SelectTab(1));
    assert_eq!((floors.apply(CampEvent::Mute), open(&floors)), (CampOutcome::Run(CampCommand::ToggleOverview), false));
}

#[test]
fn it_closes_when_what_it_shows_is_gone_and_follows_what_has_moved() {
    let mut st = persona(&[1, 2, 3]);
    st.apply(CampEvent::Down);
    st.apply(CampEvent::Mute);
    st.update_snapshot(windows(&[2, 3]));
    assert!(open(&st) && st.selected() == 0);
    st.update_snapshot(windows(&[3]));
    assert!(!open(&st) && st.detail().moved() == Move::Close);

    let mut net = commu(&["a", "b"]);
    net.apply(CampEvent::SelectTab(1));
    net.apply(CampEvent::Down);
    net.apply(CampEvent::Mute);
    for _ in 0..2 {
        net.update_live(links(&["a"]));
        assert!(open(&net), "one missed reading is not the end");
    }
    net.update_live(links(&["a"]));
    assert!(!open(&net));
}

#[test]
fn while_a_password_is_typed_the_card_does_not_turn() {
    let mut st = commu(&["a", "b"]);
    st.apply(CampEvent::SelectTab(1));
    st.apply(CampEvent::Mute);
    st.apply(CampEvent::Confirm);
    assert!(st.typing() && open(&st));
    for ev in [CampEvent::Left, CampEvent::Right, CampEvent::Down, CampEvent::SelectRow(1), CampEvent::Mute] {
        st.apply(ev);
        assert!(st.typing() && open(&st) && st.selected() == 0, "{ev:?}");
    }
    st.apply(CampEvent::Back);
    assert!(!st.typing() && open(&st), "the field goes first");
    st.apply(CampEvent::Back);
    assert!(!open(&st));
}

#[test]
fn a_connection_is_switched_from_its_card() {
    let mut st = commu(&[]);
    st.apply(CampEvent::Down);
    st.apply(CampEvent::Mute);
    assert!(matches!(st.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::SetConnectionActive { up: true, .. })));
    st.apply(CampEvent::Delete);
    assert!(st.asks_again() && open(&st));
    st.apply(CampEvent::Right);
    assert!(!st.asks_again(), "the question was about the other one");
}

#[test]
fn what_can_be_done_with_a_window_is_chosen_with_up_and_down() {
    let mut st = persona(&[7, 8]);
    st.apply(CampEvent::Mute);
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::FocusWindow(7)), "as Enter in the list");
    st.apply(CampEvent::Down);
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::Window { id: 7, act: WindowAct::Bring(2) }), "here is workspace 2");
    st.apply(CampEvent::Choose(ACTS.iter().position(|a| a.0 == "Own workspace").unwrap()));
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::Window { id: 7, act: WindowAct::SendTo(3) }), "the empty one at the end of this screen");
    st.apply(CampEvent::Right);
    assert_eq!(st.detail().act(), 0, "another window, from the start");
    st.apply(CampEvent::Up);
    assert_eq!(st.detail().act(), ACTS.len() - 1);
}

#[test]
fn a_window_is_closed_only_when_asked_twice() {
    let mut st = persona(&[7, 8]);
    st.apply(CampEvent::Mute);
    st.apply(CampEvent::Up);
    assert_eq!((st.apply(CampEvent::Confirm), st.detail().asks()), (CampOutcome::None, true));
    st.apply(CampEvent::Right);
    st.apply(CampEvent::Up);
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::None, "that was the other window");
    assert_eq!(st.apply(CampEvent::Confirm), CampOutcome::Run(CampCommand::Window { id: 8, act: WindowAct::Close }));
    assert!(!st.detail().asks());
}
