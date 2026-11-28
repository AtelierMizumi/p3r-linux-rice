use p3r_actions::desktop::{scan, App};
use p3r_actions::exec::{expand_exec, ExecError};
use p3r_actions::recents::Recents;
use std::path::Path;

fn write(dir: &Path, name: &str, body: &str) {
    let p = dir.join(name);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

fn entry(extra: &str) -> String {
    format!("[Desktop Entry]\nType=Application\nName=Thing\nExec=/bin/true\n{extra}")
}

fn names(apps: &[App]) -> Vec<String> {
    apps.iter().map(|a| a.id.clone()).collect()
}

#[test]
fn hidden_and_nodisplay_are_skipped() {
    let d = tempfile::tempdir().unwrap();
    write(d.path(), "ok.desktop", &entry(""));
    write(d.path(), "hid.desktop", &entry("Hidden=true\n"));
    write(d.path(), "nod.desktop", &entry("NoDisplay=true\n"));
    assert_eq!(names(&scan(&[d.path().into()], &["niri"], &[])), vec!["ok.desktop"]);
}

#[test]
fn onlyshowin_other_desktop_is_skipped_and_notshowin_honoured() {
    let d = tempfile::tempdir().unwrap();
    write(d.path(), "a.desktop", &entry("OnlyShowIn=GNOME;KDE;\n"));
    write(d.path(), "b.desktop", &entry("OnlyShowIn=niri;\n"));
    write(d.path(), "c.desktop", &entry("NotShowIn=niri;\n"));
    assert_eq!(names(&scan(&[d.path().into()], &["niri"], &[])), vec!["b.desktop"]);
}

#[test]
fn missing_tryexec_is_skipped() {
    let d = tempfile::tempdir().unwrap();
    write(d.path(), "a.desktop", &entry("TryExec=/definitely/not/here\n"));
    write(d.path(), "b.desktop", &entry("TryExec=/bin/true\n"));
    assert_eq!(names(&scan(&[d.path().into()], &["niri"], &[])), vec!["b.desktop"]);
}

#[test]
fn only_the_desktop_entry_group_counts() {
    let d = tempfile::tempdir().unwrap();
    write(d.path(), "a.desktop", "[Desktop Entry]\nType=Application\nName=A\nExec=/bin/true\n[Desktop Action x]\nName=Other\nExec=/bin/false\n");
    let apps = scan(&[d.path().into()], &["niri"], &[]);
    assert_eq!((apps[0].name.as_str(), apps[0].exec.as_str()), ("A", "/bin/true"));
}

#[test]
fn localized_name_wins_for_vi_and_falls_back() {
    let d = tempfile::tempdir().unwrap();
    write(d.path(), "a.desktop", &entry("Name[vi]=Thứ\nName[ja]=物\n"));
    let vi = scan(&[d.path().into()], &["niri"], &["vi_VN".into(), "vi".into()]);
    assert_eq!(vi[0].name, "Thứ");
    let de = scan(&[d.path().into()], &["niri"], &["de".into()]);
    assert_eq!(de[0].name, "Thing");
}

#[test]
fn earlier_dir_shadows_later_same_id_even_when_hidden() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(a.path(), "x.desktop", &entry("Name=First\n").replace("Name=Thing\n", ""));
    write(b.path(), "x.desktop", &entry("Name=Second\n").replace("Name=Thing\n", ""));
    write(a.path(), "y.desktop", &entry("Hidden=true\n"));
    write(b.path(), "y.desktop", &entry(""));
    let apps = scan(&[a.path().into(), b.path().into()], &["niri"], &[]);
    assert_eq!(names(&apps), vec!["x.desktop"]);
    assert_eq!(apps[0].name, "First");
}

#[test]
fn subdirectory_ids_use_dashes_and_apps_are_sorted_by_name() {
    let d = tempfile::tempdir().unwrap();
    write(d.path(), "vendor/zed.desktop", &entry("Name=Zed\n").replace("Name=Thing\n", ""));
    write(d.path(), "alpha.desktop", &entry("Name=alpha\n").replace("Name=Thing\n", ""));
    let apps = scan(&[d.path().into()], &["niri"], &[]);
    assert_eq!(names(&apps), vec!["alpha.desktop", "vendor-zed.desktop"]);
}

#[test]
fn categories_and_escapes_parse() {
    let d = tempfile::tempdir().unwrap();
    write(d.path(), "a.desktop", &entry("Categories=Game;Tool;\nComment=a\\sb\\;c\n"));
    let a = &scan(&[d.path().into()], &["niri"], &[])[0];
    assert_eq!(a.categories, vec!["Game", "Tool"]);
    assert_eq!(a.comment.as_deref(), Some("a b;c"));
}

fn app(exec: &str) -> App {
    App { id: "t.desktop".into(), name: "My App".into(), comment: None, icon: Some("my-icon".into()), categories: vec![], exec: exec.into(), try_exec: None, terminal: false, path: None, desktop_file: "/x/t.desktop".into() }
}

#[test]
fn exec_quotes_and_field_codes() {
    let argv = expand_exec(r#""/opt/My App/run" --x %U %% %i %c %f"#, &app("")).unwrap();
    assert_eq!(argv, vec!["/opt/My App/run", "--x", "%", "--icon", "my-icon", "My App"]);
}

#[test]
fn exec_quote_escapes_and_embedded_codes() {
    let argv = expand_exec(r#"sh -c "echo \"hi\" \$HOME %c""#, &app("")).unwrap();
    assert_eq!(argv, vec!["sh", "-c", r#"echo "hi" $HOME My App"#]);
}

#[test]
fn exec_errors() {
    assert!(matches!(expand_exec(r#""unbalanced"#, &app("")), Err(ExecError::UnbalancedQuote)));
    assert!(matches!(expand_exec("run %z", &app("")), Err(ExecError::BadFieldCode('z'))));
    assert!(matches!(expand_exec("   ", &app("")), Err(ExecError::Empty)));
    assert!(matches!(expand_exec("%U", &app("")), Err(ExecError::Empty)), "only field codes leaves nothing to run");
}

#[test]
fn recents_round_trip_dedupe_and_cap() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("recents");
    let mut r = Recents::load(&p);
    for (i, id) in ["a", "b", "a", "c"].iter().enumerate() {
        r.record(id, 100 + i as u64);
    }
    assert_eq!(r.top(10), vec!["c", "a", "b"]);
    assert_eq!(r.top(2), vec!["c", "a"]);
    r.save().unwrap();
    assert_eq!(Recents::load(&p).top(10), vec!["c", "a", "b"]);
    let mut big = Recents::load(&p);
    for i in 0..200 {
        big.record(&format!("app{i}"), 1000 + i);
    }
    assert!(big.top(1000).len() <= 50);
    assert_eq!(big.top(1)[0], "app199");
}

#[test]
fn recents_ignore_garbage_lines() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("recents");
    std::fs::write(&p, "not a line\n5\tok\n\t\nx\ty\n").unwrap();
    assert_eq!(Recents::load(&p).top(10), vec!["ok"]);
}

#[test]
fn several_current_desktops_match_any_for_onlyshowin_and_notshowin() {
    let d = tempfile::tempdir().unwrap();
    write(d.path(), "a.desktop", &entry("OnlyShowIn=GNOME;\n"));
    write(d.path(), "b.desktop", &entry("NotShowIn=GNOME;\n"));
    write(d.path(), "c.desktop", &entry("OnlyShowIn=niri;\n"));
    assert_eq!(names(&scan(&[d.path().into()], &["niri", "GNOME"], &[])), vec!["a.desktop", "c.desktop"]);
    assert_eq!(names(&scan(&[d.path().into()], &["niri"], &[])), vec!["b.desktop", "c.desktop"]);
    assert!(names(&scan(&[d.path().into()], &[], &[])).contains(&"b.desktop".to_string()), "no desktop named: NotShowIn hides nothing");
}

#[test]
fn a_bare_hidden_override_masks_the_system_entry() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(a.path(), "x.desktop", "[Desktop Entry]\nHidden=true\n");
    write(b.path(), "x.desktop", &entry(""));
    assert!(scan(&[a.path().into(), b.path().into()], &["niri"], &[]).is_empty());
}

#[test]
fn path_is_read() {
    let d = tempfile::tempdir().unwrap();
    write(d.path(), "a.desktop", &entry("Path=/opt/game dir\n"));
    assert_eq!(scan(&[d.path().into()], &["niri"], &[])[0].path.as_deref(), Some(std::path::Path::new("/opt/game dir")));
}
