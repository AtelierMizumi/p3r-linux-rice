use std::path::PathBuf;

#[test]
fn m3_unknowns_are_recorded() {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/unknown.json");
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    for id in ["daemon.output_fit", "daemon.backdrop_monochrome", "daemon.makoto_absent", "input.m3_temporary_keys"] {
        let e = v.as_array().unwrap().iter().find(|e| e["id"] == id).unwrap_or_else(|| panic!("missing {id}"));
        assert!(!e["question"].as_str().unwrap_or("").is_empty(), "{id} has no question");
    }
}
