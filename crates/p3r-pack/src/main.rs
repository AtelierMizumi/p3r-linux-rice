fn main() {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let (Some(e), Some(r), Some(o)) = (get("--extract"), get("--recipe"), get("--out")) else {
        eprintln!("usage: p3r-pack --extract <dir> --recipe <file> --out <dir>");
        std::process::exit(2);
    };
    match p3r_pack::build_pack(e.as_ref(), r.as_ref(), o.as_ref(), concat!("p3r-pack ", env!("CARGO_PKG_VERSION"))) {
        Ok(m) => println!("pack built: {} entries", m.entries.len()),
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
    }
}
