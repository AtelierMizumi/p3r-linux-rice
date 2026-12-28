//! Frames of the menu's wipes, numbered as in the footage (60 a second), over two finished pictures: preview_wipe OLD.png NEW.png OUT_DIR
//! `Open` and `Close` show the old picture as the desktop. The pictures come from `preview_offscreen`.
use p3r_daemon::screens::RootVfxAssets;
use p3r_daemon::wipe::{Wipe, WipeArt, WipeKind};
use p3r_data::{Pack, Plg, Spr, Texture};
use p3r_render::{Blend, Policy, Renderer, StencilMode, UiItem, UiVertex};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn picture(path: &str) -> Arc<Texture> {
    let mut dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).expect("readable picture")));
    dec.set_transformations(png::Transformations::ALPHA | png::Transformations::STRIP_16);
    let mut read = dec.read_info().expect("a PNG");
    let mut rgba8 = vec![0; read.output_buffer_size()];
    let info = read.next_frame(&mut rgba8).expect("whole picture");
    assert_eq!(info.color_type, png::ColorType::Rgba, "colour picture");
    Arc::new(Texture { width: info.width, height: info.height, srgb: false, rgba8 })
}

fn full(texture: &Arc<Texture>, [w, h]: [f32; 2]) -> UiItem {
    let v = |x: f32, y: f32| UiVertex { pos: [x * w, y * h], uv: [x, y], rgba: [255; 4] };
    UiItem { vertices: vec![v(0.0, 0.0), v(1.0, 0.0), v(1.0, 1.0), v(0.0, 1.0)], indices: vec![0, 1, 2, 0, 2, 3], texture: texture.clone(), texture_id: None, blend: Blend::Alpha, stencil: StencilMode::None }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [old, new, dir] = a.as_slice() else { panic!("usage: preview_wipe OLD.png NEW.png OUT_DIR") };
    let (old, new) = (picture(old), picture(new));
    let white = Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] });
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
    let pack = Pack::open(&std::env::var_os("P3R_PACK").map_or(home.join(".local/share/p3r-desktop/pack-dev"), Into::into)).expect("the pack");
    let read = |f: &str| pack.read(&format!("Xrd777/UI/Camp/Root/{f}")).expect("in the pack");
    let art = WipeArt::load(&Plg::from_json(&read("Plg/PLG_UI_Camp.json")).expect("polygons"), &Spr::from_json(&read("Texture/SPR_UI_Camp.json")).expect("sprites"), &RootVfxAssets::load(&pack).expect("sheets")).expect("shapes");
    let r = Renderer::new(Policy::intel_igpu()).expect("GPU");
    let out = (960u32, 540u32);
    let size = [out.0 as f32, out.1 as f32];
    let t0 = Instant::now();
    let kept = r.keep_ui(1 << 42, out.0, out.1, &[full(&old, size)]).expect("kept");
    println!("keeping a frame took {:?}", t0.elapsed());
    for (kind, frames) in [
        (WipeKind::Open, [0, 2, 4, 5, 6, 10, 14, 20]),
        (WipeKind::Into, [1, 2, 4, 6, 9, 13, 16, 20]),
        (WipeKind::Back, [1, 3, 6, 8, 10, 12, 14, 15]),
        (WipeKind::Close, [1, 3, 6, 8, 10, 12, 14, 15]),
    ] {
        for i in frames {
            let mut items = vec![full(&new, size)];
            items.extend(Wipe::new(kind, t0).items(t0 + Duration::from_secs_f32((i as f32 + 0.1) / 60.0), out, &art, &white, Some(kept.id())));
            let img = r.draw_ui(out.0, out.1, [0.0, 0.0, 0.0, 1.0], &items).expect("drawn");
            let desk = r.draw_ui(out.0, out.1, [0.0, 0.0, 0.0, 1.0], &[full(&old, size)]).expect("drawn");
            let px: Vec<u8> = img.rgba.chunks(4).zip(desk.rgba.chunks(4)).flat_map(|(m, d)| {
                let c = |k: usize| ((m[k] + d[k] * (1.0 - m[3])).clamp(0.0, 1.0) * 255.0).round() as u8;
                [c(0), c(1), c(2), 255]
            }).collect();
            let file = std::fs::File::create(format!("{dir}/{kind:?}-{i:02}.png")).expect("writable folder");
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), out.0, out.1);
            enc.set_color(png::ColorType::Rgba);
            enc.write_header().and_then(|mut w| w.write_image_data(&px)).expect("written");
        }
    }
}
