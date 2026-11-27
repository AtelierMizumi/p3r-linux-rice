use p3r_theme::compile_all_targets;
use std::env;
use std::path::PathBuf;

fn default_theme_path() -> PathBuf {
    let candidates = [
        PathBuf::from("themes/p3r-theme.toml"),
        PathBuf::from("/usr/local/share/p3r-linux-rice/themes/p3r-theme.toml"),
    ];
    for c in candidates {
        if c.is_file() {
            return c;
        }
    }
    PathBuf::from("themes/p3r-theme.toml")
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 || args[1] != "compile" {
        eprintln!(
            "usage: p3r-theme compile [--theme FILE] [--character makoto] [--out-dir DIR] [--reload]"
        );
        std::process::exit(64);
    }

    let mut theme_path = default_theme_path();
    let mut character: Option<String> = None;
    let mut out_dir: Option<PathBuf> = None;
    let mut reload = false;

    let mut idx = 2;
    while idx < args.len() {
        match args[idx].as_str() {
            "--theme" if idx + 1 < args.len() => {
                theme_path = PathBuf::from(&args[idx + 1]);
                idx += 2;
            }
            "--character" if idx + 1 < args.len() => {
                character = Some(args[idx + 1].clone());
                idx += 2;
            }
            "--out-dir" if idx + 1 < args.len() => {
                out_dir = Some(PathBuf::from(&args[idx + 1]));
                idx += 2;
            }
            "--reload" => {
                reload = true;
                idx += 1;
            }
            other => {
                eprintln!("p3r-theme: unknown option '{other}'");
                std::process::exit(64);
            }
        }
    }

    match compile_all_targets(&theme_path, character.as_deref(), out_dir.as_deref(), reload) {
        Ok(report) => {
            println!(
                "p3r-theme: compiled {} ({} files) into {} in {:.2}ms",
                report.character,
                report.files_written.len(),
                report.out_dir.display(),
                report.elapsed_ms
            );
        }
        Err(err) => {
            eprintln!("p3r-theme: {err}");
            std::process::exit(1);
        }
    }
}
