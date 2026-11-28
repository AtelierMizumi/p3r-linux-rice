use p3r_data::Pack;
use p3r_pack::{build_pack, BuildError};
use std::fs;
use std::path::Path;

fn recipe(dir: &Path, entries: &[(&str, &str)]) -> std::path::PathBuf {
    let es: Vec<String> = entries
        .iter()
        .map(|(id, from)| format!(r#"{{"id":"{id}","from":"{from}","class":"asset","source":"P3R/{id}"}}"#))
        .collect();
    let p = dir.join("recipe.json");
    fs::write(&p, format!(r#"{{"schema":1,"entries":[{}]}}"#, es.join(","))).unwrap();
    p
}

#[test]
fn builds_pack_that_pack_open_accepts() {
    let w = tempfile::tempdir().unwrap();
    let ex = w.path().join("ex");
    fs::create_dir_all(ex.join("raw")).unwrap();
    fs::write(ex.join("raw/a.bin"), b"AAA").unwrap();
    fs::write(ex.join("raw/b.bin"), b"BBB").unwrap();
    let r = recipe(w.path(), &[("b/b.bin", "raw/b.bin"), ("a/a.bin", "raw/a.bin")]);
    let out = w.path().join("pack");
    let m = build_pack(&ex, &r, &out, "t").unwrap();
    assert_eq!(m.entries.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["a/a.bin", "b/b.bin"]);
    let p = Pack::open(&out).unwrap();
    assert_eq!(p.read("a/a.bin").unwrap(), b"AAA");
    assert_eq!(p.entry("a/a.bin").unwrap().extracted_with, "t");
}

#[test]
fn missing_inputs_listed_together_and_no_partial_pack() {
    let w = tempfile::tempdir().unwrap();
    let ex = w.path().join("ex");
    fs::create_dir_all(&ex).unwrap();
    let r = recipe(w.path(), &[("x", "nope1"), ("y", "nope2")]);
    let out = w.path().join("pack");
    assert_eq!(build_pack(&ex, &r, &out, "t").unwrap_err(), BuildError::MissingInputs(vec!["x".into(), "y".into()]));
    assert!(!out.exists());
}

#[test]
fn refuses_existing_out_dir() {
    let w = tempfile::tempdir().unwrap();
    let ex = w.path().join("ex");
    fs::create_dir_all(&ex).unwrap();
    let r = recipe(w.path(), &[]);
    let out = w.path().join("pack");
    fs::create_dir_all(&out).unwrap();
    assert_eq!(build_pack(&ex, &r, &out, "t").unwrap_err(), BuildError::OutExists(out));
}

#[test]
fn rejects_recipe_path_escaping_extract_dir() {
    let w = tempfile::tempdir().unwrap();
    let ex = w.path().join("ex");
    fs::create_dir_all(&ex).unwrap();
    fs::write(w.path().join("outside"), b"x").unwrap();
    std::os::unix::fs::symlink(w.path().join("outside"), ex.join("link")).unwrap();
    for from in ["../outside", "link", "/etc/passwd"] {
        let r = recipe(w.path(), &[("x", from)]);
        let err = build_pack(&ex, &r, &w.path().join("pack"), "t").unwrap_err();
        assert_eq!(err, BuildError::UnsafePath(from.into()), "{from}");
    }
}

#[test]
fn output_is_deterministic() {
    let w = tempfile::tempdir().unwrap();
    let ex = w.path().join("ex");
    fs::create_dir_all(&ex).unwrap();
    fs::write(ex.join("a"), b"1").unwrap();
    fs::write(ex.join("b"), b"2").unwrap();
    let r = recipe(w.path(), &[("b", "b"), ("a", "a")]);
    build_pack(&ex, &r, &w.path().join("p1"), "t").unwrap();
    build_pack(&ex, &r, &w.path().join("p2"), "t").unwrap();
    assert_eq!(fs::read(w.path().join("p1/manifest.json")).unwrap(), fs::read(w.path().join("p2/manifest.json")).unwrap());
}

#[test]
fn stale_staging_dir_is_not_reused() {
    let w = tempfile::tempdir().unwrap();
    let ex = w.path().join("ex");
    fs::create_dir_all(&ex).unwrap();
    fs::write(ex.join("a"), b"1").unwrap();
    let r = recipe(w.path(), &[("a", "a")]);
    let stale = w.path().join(format!(".pack.staging-{}", std::process::id()));
    fs::create_dir_all(&stale).unwrap();
    fs::write(stale.join("leftover"), b"old").unwrap();
    assert!(matches!(build_pack(&ex, &r, &w.path().join("pack"), "t"), Err(BuildError::Io(_))));
    assert!(!w.path().join("pack").exists());
    assert!(stale.join("leftover").exists(), "must not touch or reuse another run's staging dir");
}

#[test]
fn rejects_malformed_spirv_and_leaves_no_pack() {
    let w = tempfile::tempdir().unwrap();
    let ex = w.path().join("ex");
    fs::create_dir_all(&ex).unwrap();
    fs::write(ex.join("bad.spv"), b"not spirv at all, really!").unwrap();
    let r = recipe(w.path(), &[("s/bad.spv", "bad.spv")]);
    let out = w.path().join("pack");
    assert!(matches!(build_pack(&ex, &r, &out, "t"), Err(BuildError::BadShader(id, _)) if id == "s/bad.spv"));
    assert!(!out.exists());
}
