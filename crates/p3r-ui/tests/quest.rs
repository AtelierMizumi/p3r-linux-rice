//! The second layer of Quest.
use p3r_actions::camp::{QuestSnapshot, QuestTask, Upgrade, UserService};
use p3r_actions::service::{ServiceAct, ServiceFacts};
use p3r_ui::camp::{camp_scene, CampCommand, CampEvent, CampOutcome, CampScreenKind, CampSnapshot, CampState};
use p3r_ui::detail::Move;
use p3r_ui::thing::QuestAct;

fn task(id: &str, done: bool) -> QuestTask {
    QuestTask { id: id.into(), title: format!("Task {id}"), detail: "Say it in the evening".into(), done }
}

fn service(unit: &str, state: &str) -> UserService {
    UserService { unit: unit.into(), state: state.into(), sub_state: if state == "active" { "running".into() } else { "dead".into() }, description: "A service".into() }
}

fn with(tasks: Vec<QuestTask>) -> CampSnapshot {
    CampSnapshot::Quest(QuestSnapshot {
        tasks,
        services: vec![service("a.service", "active"), service("b.service", "inactive"), service("niri.service", "active")],
        package_count: Some(3),
        last_upgrade: Some("2026-12-20 10:00".into()),
        upgraded: vec![Upgrade { name: "linux".into(), from: "1".into(), to: "2".into() }],
    })
}

fn three() -> CampSnapshot {
    with(vec![task("a", false), task("b", false), task("c", true)])
}

fn open(tab: usize, row: usize) -> CampState {
    let mut s = CampState::new(CampScreenKind::Quest, three());
    s.apply(CampEvent::SelectTab(tab));
    s.apply(CampEvent::SelectRow(row));
    assert_eq!(s.apply(CampEvent::Info), CampOutcome::None);
    assert!(s.detail().is_open());
    s
}

fn run(c: CampCommand) -> CampOutcome {
    CampOutcome::Run(c)
}

#[test]
fn a_task_opens_turns_and_closes_on_the_one_last_seen() {
    let mut s = open(0, 0);
    s.apply(CampEvent::Right);
    assert_eq!((s.selected(), s.detail().moved()), (1, Move::Turn { from: 0, on: true }));
    s.apply(CampEvent::Left);
    s.apply(CampEvent::Left);
    assert_eq!(s.selected(), 2, "round the end");
    assert_eq!(s.apply(CampEvent::Back), CampOutcome::None);
    assert!(!s.detail().is_open() && s.selected() == 2);
    assert_eq!(s.apply(CampEvent::Back), CampOutcome::Back);
}

#[test]
fn a_tick_keeps_the_page_and_leaves_its_stamp() {
    let mut s = open(0, 1);
    assert_eq!(s.quest_acts(), [QuestAct::Done, QuestAct::Remove]);
    assert_eq!(s.apply(CampEvent::Confirm), run(CampCommand::ToggleQuestTask("b".into())));
    let before = s.detail().readings();
    s.update_snapshot(with(vec![task("a", false), task("b", true), task("c", true)]));
    assert!(s.detail().is_open() && s.selected() == 1);
    assert_ne!(s.detail().readings(), before, "the stamp comes down");
    assert_eq!(s.quest_acts(), [QuestAct::Reopen, QuestAct::Remove]);
    let same = s.detail().readings();
    s.update_snapshot(with(vec![task("a", false), task("b", true), task("c", true)]));
    assert_eq!(s.detail().readings(), same, "nothing new, nothing moves");
}

#[test]
fn a_task_is_removed_only_after_a_second_yes_and_the_page_goes_with_it() {
    for ask in [CampEvent::Delete, CampEvent::Confirm] {
        let mut s = open(0, 1);
        if ask == CampEvent::Confirm {
            s.apply(CampEvent::Down);
        }
        assert_eq!(s.apply(ask), CampOutcome::None);
        assert!(s.detail().asks());
        assert_eq!(s.apply(ask), run(CampCommand::RemoveQuestTask("b".into())));
        assert!(!s.detail().is_open());
    }
    let mut s = open(0, 1);
    s.apply(CampEvent::Delete);
    s.apply(CampEvent::Up);
    assert!(!s.detail().asks(), "another key takes it back");
    s.apply(CampEvent::Delete);
    assert_eq!(s.apply(CampEvent::Back), CampOutcome::None);
    assert!(s.detail().is_open() && !s.detail().asks(), "Esc is the answer no");
}

#[test]
fn a_task_that_somebody_else_took_away_closes_the_page() {
    let mut s = open(0, 1);
    s.update_snapshot(with(vec![task("a", false), task("c", true)]));
    assert!(!s.detail().is_open());
}

#[test]
fn a_service_is_told_what_fits_its_state() {
    let set = |unit: &str, act| run(CampCommand::Service { unit: unit.into(), act });
    let mut s = open(1, 0);
    assert_eq!(s.quest_acts(), [QuestAct::Service(ServiceAct::Restart), QuestAct::Service(ServiceAct::Stop)]);
    assert_eq!(s.apply(CampEvent::Confirm), set("a.service", ServiceAct::Restart));
    s.apply(CampEvent::Down);
    assert_eq!(s.apply(CampEvent::Confirm), CampOutcome::None);
    assert!(s.detail().asks());
    assert_eq!(s.apply(CampEvent::Confirm), set("a.service", ServiceAct::Stop));
    s.apply(CampEvent::Right);
    assert_eq!(s.quest_acts(), [QuestAct::Service(ServiceAct::Start)]);
    assert_eq!(s.apply(CampEvent::Confirm), set("b.service", ServiceAct::Start));
    for act in [ServiceAct::Start, ServiceAct::Stop, ServiceAct::Restart] {
        assert!(CampCommand::Service { unit: "a.service".into(), act }.is_slow());
    }
}

#[test]
fn nothing_here_ends_the_session() {
    let mut s = open(1, 2);
    assert!(s.quest_acts().is_empty());
    assert_eq!(s.apply(CampEvent::Confirm), CampOutcome::None);
    s.apply(CampEvent::Back);
    assert_eq!(s.apply(CampEvent::Confirm), CampOutcome::None, "nor does the list");
}

#[test]
fn facts_belong_to_the_service_that_is_shown() {
    let mut s = open(1, 0);
    s.detail_mut().heard(Some(ServiceFacts { memory: Some(1 << 20), ..Default::default() }));
    assert!(s.detail().service().is_some());
    s.apply(CampEvent::Right);
    assert!(s.detail().service().is_none());
}

#[test]
fn packages_have_rows_but_no_page() {
    let mut s = CampState::new(CampScreenKind::Quest, three());
    s.apply(CampEvent::SelectTab(2));
    assert_eq!(s.row_count(), 3);
    s.apply(CampEvent::Info);
    assert!(!s.detail().is_open());
}

#[test]
fn every_moment_of_every_page_can_be_drawn_on_the_canvas() {
    let plg = p3r_data::Plg::from_json(br#"{"exports":[{"Type":"PlgAsset","Properties":{"PlgData":{"PlgDatas":[{"Vertices":[{"X":0.0,"Y":0.0,"Z":0.0},{"X":1.0,"Y":0.0,"Z":0.0},{"X":0.0,"Y":1.0,"Z":0.0}],"Indices":[0,1,2],"Colors":[1,1,1],"Name":"QUEST","MinX":0.0,"MinY":0.0,"MaxX":1.0,"MaxY":1.0}]}}}]}"#).unwrap();
    for (tab, row) in [(0, 0), (0, 2), (1, 0), (1, 1), (1, 2)] {
        for last in [CampEvent::Up, CampEvent::Right, CampEvent::Back] {
            let mut s = open(tab, row);
            s.detail_mut().heard(Some(ServiceFacts::default()));
            s.apply(last);
            for f in 0..60 {
                (s.detail_mut().age, s.detail_mut().read_age) = (f as f32 / 60.0, f as f32 / 60.0);
                let a = camp_scene(&s, &plg).unwrap();
                assert!(a.texts.iter().all(|t| t.y > 0.0 && t.y < 1080.0 && t.x + t.max_width < 1480.0 && t.px.is_finite()), "{tab} {row} {last:?} {f}");
            }
        }
    }
}
