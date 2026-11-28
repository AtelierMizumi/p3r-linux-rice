use p3r_golden::compare::{compare_files, parse_region, Outcome};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    if a.get(1).map(String::as_str) == Some("fit-pose") {
        let need = |k: &str| get(k).unwrap_or_else(|| {
            eprintln!("fit-pose needs {k}");
            std::process::exit(2)
        });
        let nums = |s: String| s.split(',').map(|x| x.trim().parse::<f32>().expect("number")).collect::<Vec<f32>>();
        let r = nums(need("--region"));
        let tr = nums(get("--time-range").unwrap_or_else(|| "0,0".into()));
        let prior = get("--prior").map(|s| {
            // camera x,y,z, character x,y,z, character yaw
            let v = nums(s);
            (glam::Vec3::new(v[0], v[1], v[2]), glam::Vec3::new(v[3], v[4], v[5]), v[6])
        });
        let args = p3r_golden::fitpose::Args {
            pack: need("--pack"),
            footage: need("--footage"),
            region: p3r_golden::Region { x: r[0] as u32, y: r[1] as u32, w: r[2] as u32, h: r[3] as u32 },
            clip: need("--clip"),
            meshes: need("--meshes").split(',').map(String::from).collect(),
            looped: a.iter().any(|x| x == "--looped"),
            time_range: (tr[0], tr[1]),
            prior,
            min_luma: get("--min-luma").map(|s| s.parse().expect("min-luma")),
            exclude_bone_prefixes: get("--exclude-bones").map(|s| s.split(',').map(String::from).collect()).unwrap_or_default(),
        };
        match p3r_golden::fitpose::run(&args) {
            Ok(v) => {
                let text = serde_json::to_string_pretty(&v).unwrap();
                if let Some(out) = get("--out") {
                    std::fs::write(out, &text).expect("write out");
                }
                println!("{text}");
            }
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if a.get(1).map(String::as_str) == Some("fit-camera") {
        let need = |k: &str| get(k).unwrap_or_else(|| {
            eprintln!("fit-camera needs {k}");
            std::process::exit(2)
        });
        let nums = |s: String| s.split(',').map(|x| x.trim().parse::<f32>().expect("number")).collect::<Vec<f32>>();
        let r = nums(need("--region"));
        let meshes: Vec<String> = get("--meshes").unwrap_or_else(|| "C002,F000,H000".into()).split(',').map(String::from).collect();
        let t: f32 = get("--time").map(|s| s.parse().expect("time")).unwrap_or(0.0);
        let res = (|| -> Result<serde_json::Value, p3r_golden::makoto::MakotoError> {
            let pack = p3r_data::Pack::open(std::path::Path::new(&need("--pack"))).map_err(|e| p3r_golden::makoto::MakotoError::Msg(e.to_string()))?;
            let names: Vec<&str> = meshes.iter().map(String::as_str).collect();
            let assets = p3r_golden::makoto::MakotoAssets::load(&pack, std::path::Path::new(&get("--data").unwrap_or_else(|| "data".into())), &names, &need("--clip"))?;
            let rend = p3r_render::Renderer::new(p3r_render::Policy::intel_igpu()).map_err(|e| p3r_golden::makoto::MakotoError::Msg(e.to_string()))?;
            let foot = p3r_golden::Rgb8Image::from_png(&std::fs::read(need("--footage")).unwrap()).map_err(|e| p3r_golden::makoto::MakotoError::Msg(e.to_string()))?;
            let region = p3r_golden::Region { x: r[0] as u32, y: r[1] as u32, w: r[2] as u32, h: r[3] as u32 };
            let centre = assets.centre(t);
            let fit = p3r_golden::makoto::fit_camera(&assets, &rend, &foot, t, region, get("--srgb-view").as_deref() != Some("0"), centre, get("--null").map(|s| s.parse().unwrap()).unwrap_or(40))?;
            let cp = |p: &p3r_golden::makoto::CamParams| serde_json::json!({"x": p.x, "y": p.y, "z": p.z, "yaw": p.yaw, "pitch": p.pitch, "roll": p.roll});
            Ok(serde_json::json!({
                "centreCm": [centre.x, centre.y, centre.z],
                "best": cp(&fit.best), "fitScore": fit.fit_score, "heldOutScore": fit.held_out_score,
                "nullMaxHeldOut": fit.null_max_held_out, "nullSamples": fit.null_samples, "evaluations": fit.evaluations,
                "starts": fit.starts.iter().map(|(p, s)| serde_json::json!({"camera": cp(p), "score": s})).collect::<Vec<_>>(),
            }))
        })();
        match res {
            Ok(v) => {
                let text = serde_json::to_string_pretty(&v).unwrap();
                if let Some(out) = get("--out") {
                    std::fs::write(out, &text).expect("write out");
                }
                println!("{text}");
            }
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if a.get(1).map(String::as_str) == Some("camera-criterion") {
        let read = |k: &str| -> serde_json::Value {
            let path = get(k).unwrap_or_else(|| { eprintln!("camera-criterion needs {k}"); std::process::exit(2) });
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| { eprintln!("{path}: {e}"); std::process::exit(2) })).unwrap_or_else(|e| { eprintln!("{path}: {e}"); std::process::exit(2) })
        };
        match p3r_golden::camera_frames::camera_criterion(&read("--all"), &read("--first"), &read("--second")) {
            Ok(rec) => {
                let text = serde_json::to_string_pretty(&rec).unwrap();
                match get("--out") {
                    Some(out) => std::fs::write(&out, &text).unwrap_or_else(|e| { eprintln!("{out}: {e}"); std::process::exit(2) }),
                    None => println!("{text}"),
                }
                println!("criterion met");
            }
            Err(why) => {
                for w in why {
                    eprintln!("criterion not met: {w}");
                }
                std::process::exit(1);
            }
        }
        return;
    }
    if a.get(1).map(String::as_str) == Some("fit-camera-frames") {
        let need = |k: &str| get(k).unwrap_or_else(|| {
            eprintln!("fit-camera-frames needs {k}");
            std::process::exit(2)
        });
        let num = |k: &str, d: Option<&str>| -> f32 { get(k).or(d.map(String::from)).unwrap_or_else(|| { eprintln!("fit-camera-frames needs {k}"); std::process::exit(2) }).parse().unwrap_or_else(|_| { eprintln!("{k} must be a number"); std::process::exit(2) }) };
        let r: Vec<u32> = need("--region").split(',').map(|x| x.trim().parse().unwrap_or_else(|_| { eprintln!("--region must be x,y,w,h"); std::process::exit(2) })).collect();
        if r.len() != 4 {
            eprintln!("--region must be x,y,w,h");
            std::process::exit(2);
        }
        let step = num("--step", None) as u32;
        let args = p3r_golden::camera_frames::CliArgs {
            pack: need("--pack"),
            data: get("--data").unwrap_or_else(|| "data".into()),
            clip: need("--clip"),
            meshes: get("--meshes").unwrap_or_else(|| "C002,F000,H000".into()).split(',').map(String::from).collect(),
            frames_dir: need("--frames-dir"),
            first: num("--first", None) as u32,
            last: num("--last", None) as u32,
            step,
            held_out_offset: num("--held-out-offset", Some(&(step / 2).max(1).to_string())) as u32,
            subset: get("--subset").unwrap_or_else(|| "all".into()),
            region: p3r_golden::Region { x: r[0], y: r[1], w: r[2], h: r[3] },
            fov: match get("--fov").as_deref() {
                Some("free") => p3r_golden::camera_frames::FovMode::Free,
                Some(v) => p3r_golden::camera_frames::FovMode::Locked(v.parse().unwrap_or_else(|_| { eprintln!("--fov must be free or degrees"); std::process::exit(2) })),
                None => { eprintln!("fit-camera-frames needs --fov (free or horizontal degrees)"); std::process::exit(2) }
            },
            null_samples: num("--null", Some("200")) as usize,
            centre_time: num("--centre-time", Some("1.0")),
            video_fps: num("--video-fps", Some("60")),
            threads: (num("--threads", Some("8")) as usize).max(1),
        };
        match p3r_golden::camera_frames::run(&args) {
            Ok(v) => {
                let text = serde_json::to_string_pretty(&v).unwrap();
                if let Some(out) = get("--out") {
                    std::fs::write(out, &text).expect("write out");
                }
                println!("{text}");
            }
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if a.get(1).map(String::as_str) == Some("render-root") {
        let need = |k: &str| get(k).unwrap_or_else(|| {
            eprintln!("render-root needs {k}");
            std::process::exit(2)
        });
        let nums = |s: String| s.split(',').map(|x| x.trim().parse::<f32>().unwrap_or_else(|_| { eprintln!("numbers expected: {s}"); std::process::exit(2) })).collect::<Vec<f32>>();
        let selection = match need("--selection").to_lowercase().as_str() {
            "skill" => p3r_ui::RootEntry::Skill,
            "item" => p3r_ui::RootEntry::Item,
            "equip" => p3r_ui::RootEntry::Equip,
            "persona" => p3r_ui::RootEntry::Persona,
            "status" => p3r_ui::RootEntry::Status,
            "quest" => p3r_ui::RootEntry::Quest,
            "commu" => p3r_ui::RootEntry::Commu,
            "calendar" => p3r_ui::RootEntry::Calendar,
            "system" => p3r_ui::RootEntry::System,
            other => { eprintln!("unknown --selection {other}"); std::process::exit(2) }
        };
        let anchor = nums(get("--anchor").unwrap_or_else(|| "910,420".into()));
        if anchor.len() != 2 {
            eprintln!("--anchor must be x,y");
            std::process::exit(2);
        }
        let args = p3r_golden::root::RootArgs {
            pack: need("--pack"),
            footage: get("--footage"),
            selection,
            anchor: [anchor[0], anchor[1]],
            unit_scales: nums(need("--unit-scales")),
            colour_order: match get("--colour-order").as_deref() { Some("abgr") => p3r_ui::ColourOrder::Abgr, Some("rgba") | None => p3r_ui::ColourOrder::Rgba, Some(o) => { eprintln!("--colour-order must be rgba or abgr, got {o}"); std::process::exit(2) } },
            blend: match get("--blend").as_deref() { Some("premultiplied") => p3r_render::Blend::Premultiplied, Some("additive") => p3r_render::Blend::Additive, Some("alpha") | None => p3r_render::Blend::Alpha, Some(o) => { eprintln!("--blend must be alpha, premultiplied or additive, got {o}"); std::process::exit(2) } },
            size: (1280, 720),
            out_dir: need("--out"),
        };
        match p3r_golden::root::run(&args) {
            Ok(v) => println!("{}", serde_json::to_string_pretty(&v).unwrap()),
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if a.get(1).map(String::as_str) == Some("transition-frames") {
        let need = |k: &str| get(k).unwrap_or_else(|| {
            eprintln!("transition-frames needs {k}");
            std::process::exit(2)
        });
        let num = |k: &str, d: Option<&str>| -> f64 { get(k).or(d.map(String::from)).unwrap_or_else(|| { eprintln!("transition-frames needs {k}"); std::process::exit(2) }).parse().unwrap_or_else(|_| { eprintln!("{k} must be a number"); std::process::exit(2) }) };
        let int = |k: &str| -> u32 { need(k).parse().unwrap_or_else(|_| { eprintln!("{k} must be a non-negative integer"); std::process::exit(2) }) };
        let int_or = |k: &str, d: u32| -> u32 { get(k).map(|v| v.parse().unwrap_or_else(|_| { eprintln!("{k} must be a non-negative integer"); std::process::exit(2) })).unwrap_or(d) };
        let r: Vec<u32> = need("--region").split(',').map(|x| x.trim().parse().unwrap_or_else(|_| { eprintln!("--region must be x,y,w,h"); std::process::exit(2) })).collect();
        if r.len() != 4 {
            eprintln!("--region must be x,y,w,h");
            std::process::exit(2);
        }
        match p3r_golden::transition::run(&need("--frames-dir"), int("--from"), int("--to"), p3r_golden::Region { x: r[0], y: r[1], w: r[2], h: r[3] }, num("--fraction", Some("0.02")), int_or("--hold", 10) as usize) {
            Ok(v) => println!("{}", serde_json::to_string_pretty(&v).unwrap()),
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if a.get(1).map(String::as_str) == Some("render-compare") {
        let need = |k: &str| get(k).unwrap_or_else(|| {
            eprintln!("render-compare needs {k}");
            std::process::exit(2)
        });
        let nums = |s: String| s.split(',').map(|x| x.trim().parse::<f32>().expect("number")).collect::<Vec<f32>>();
        let c = nums(need("--camera")); // x,y,z (cm), yaw, pitch, roll (deg)
        let size = get("--size").map(|s| nums(s.replace('x', ","))).unwrap_or(vec![1280.0, 720.0]);
        let regions = get("--regions")
            .map(|s| {
                s.split(';')
                    .map(|r| {
                        let (n, v) = r.split_once(':').expect("name:x,y,w,h");
                        let v = nums(v.to_string());
                        (n.to_string(), p3r_golden::Region { x: v[0] as u32, y: v[1] as u32, w: v[2] as u32, h: v[3] as u32 })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let args = p3r_golden::makoto::CompareArgs {
            pack: need("--pack"),
            data: get("--data").unwrap_or_else(|| "data".into()),
            footage: need("--footage"),
            clip: need("--clip"),
            meshes: get("--meshes").unwrap_or_else(|| "C002,F000,H000".into()).split(',').map(String::from).collect(),
            time: get("--time").map(|s| s.parse().expect("time")).unwrap_or(0.0),
            camera: p3r_golden::Camera { position: glam::Vec3::new(c[0], c[1], c[2]), yaw_deg: c[3], pitch_deg: c[4], roll_deg: c[5], fov_y_deg: 0.0 },
            size: (size[0] as u32, size[1] as u32),
            srgb_view: get("--srgb-view").as_deref() != Some("0"),
            srgb_encode: get("--encode").as_deref() == Some("srgb"),
            regions,
            out_dir: get("--out"),
        };
        match p3r_golden::makoto::run_render_compare(&args) {
            Ok(v) => println!("{}", serde_json::to_string_pretty(&v).unwrap()),
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if a.get(1).map(String::as_str) != Some("compare") {
        eprintln!("usage: p3r-golden compare --render <png> --footage <png> [--region x,y,w,h]");
        std::process::exit(2);
    }
    let (Some(render), Some(footage)) = (get("--render"), get("--footage")) else {
        eprintln!("usage: p3r-golden compare --render <png> --footage <png> [--region x,y,w,h]");
        std::process::exit(2);
    };
    let region = match get("--region").map(|s| parse_region(&s)).transpose() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };
    match compare_files(render.as_ref(), footage.as_ref(), region) {
        Ok(Outcome::Score { ssim }) => println!("ssim={ssim:.6}"),
        Ok(Outcome::Skipped { reason }) => println!("SKIPPED: {reason}"),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
