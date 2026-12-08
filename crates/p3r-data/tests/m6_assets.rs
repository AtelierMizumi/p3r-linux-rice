//! M6 asset tests against the dev pack (`P3R/Config/DefaultInput.ini` and UI audio cues).
//! Skipped without the pack unless `P3R_REQUIRE_ASSETS=1`.

use p3r_data::{validate_wav_header, DefaultInputTable, GameAction, Pack, UiCue};
use std::path::PathBuf;

fn pack() -> Option<Pack> {
    let dir = std::env::var_os("P3R_PACK")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var("HOME").unwrap()).join(".local/share/p3r-desktop/pack-dev")
        });
    match Pack::open(&dir) {
        Ok(p) => Some(p),
        Err(e) => {
            assert!(
                std::env::var("P3R_REQUIRE_ASSETS").as_deref() != Ok("1"),
                "pack missing at {}: {e}",
                dir.display()
            );
            None
        }
    }
}

#[test]
fn pack_has_default_input_ini_with_expected_p3r_bindings() {
    let Some(p) = pack() else { return };
    let entry = p
        .entry("P3R/Config/DefaultInput.ini")
        .expect("P3R/Config/DefaultInput.ini missing in pack");
    assert_eq!(entry.source, "P3R/Config/DefaultInput.ini");

    let bytes = p.read("P3R/Config/DefaultInput.ini").unwrap();
    let table = DefaultInputTable::parse(&bytes).expect("DefaultInput.ini must parse");

    let has = |action: &str, key: &str, shift: bool| {
        table
            .mappings_for(action)
            .iter()
            .any(|m| m.key == key && m.shift == shift && !m.ctrl && !m.alt)
    };

    assert!(has("PM_LU", "W", false));
    assert!(has("PM_LD", "S", false));
    assert!(has("PM_LL", "A", false));
    assert!(has("PM_LR", "D", false));
    assert!(has("PM_RR", "SpaceBar", false));
    assert!(has("PM_RR", "LeftMouseButton", true));
    assert!(has("PM_RD", "L", false));
    assert!(has("PM_RD", "RightMouseButton", true));
    assert!(has("PM_RL", "K", false));
    assert!(has("PM_RU", "O", false));
    assert!(has("PM_L1", "Z", false));
    assert!(has("PM_R1", "M", false));
    assert!(has("PM_OPTION", "E", false));
    assert!(has("PM_TOUCH", "R", false));

    assert_eq!(GameAction::from_p3r_action("PM_LU"), Some(GameAction::Up));
    assert_eq!(GameAction::from_p3r_action("PM_RR"), Some(GameAction::Confirm));
    assert_eq!(GameAction::from_p3r_action("PM_RD"), Some(GameAction::Cancel));
    assert_eq!(GameAction::from_p3r_action("PM_L1"), Some(GameAction::CategoryPrev));
    assert_eq!(GameAction::from_p3r_action("PM_R1"), Some(GameAction::CategoryNext));
}

#[test]
fn pack_has_all_8_ui_cue_wavs_with_valid_headers() {
    let Some(p) = pack() else { return };
    for cue in UiCue::ALL {
        let id = cue.pack_id();
        let entry = p
            .entry(id)
            .unwrap_or_else(|| panic!("{id} missing in pack"));
        assert!(
            entry.source.ends_with(id),
            "expected source for {id} to reference {id}, got {:?}",
            entry.source
        );
        let bytes = p
            .read(id)
            .unwrap_or_else(|e| panic!("failed reading {id}: {e}"));
        validate_wav_header(&bytes)
            .unwrap_or_else(|e| panic!("invalid WAV header for {id}: {e}"));
    }
}
