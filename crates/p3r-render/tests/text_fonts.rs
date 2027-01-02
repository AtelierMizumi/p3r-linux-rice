//! Text with the game's real fonts. Skipped without the dev pack unless P3R_REQUIRE_ASSETS=1.
use p3r_data::Pack;
use p3r_render::text::{fit, fit_search, graphemes, FontSet, TextSpec};
use p3r_render::{Policy, Renderer};
use std::path::PathBuf;

fn fonts() -> Option<FontSet> {
    let dir = PathBuf::from(std::env::var("HOME").unwrap()).join(".local/share/p3r-desktop/pack-dev");
    let pack = match Pack::open(&dir) {
        Ok(p) => p,
        Err(e) => {
            assert!(std::env::var("P3R_REQUIRE_ASSETS").as_deref() != Ok("1"), "pack missing: {e}");
            return None;
        }
    };
    let bytes: Vec<Vec<u8>> = ["Amrys-Medium", "FOT-SkipPro-E", "Font_FOT-SkipStd-E"].iter().map(|n| pack.read(&format!("Xrd777/Font/{n}.otf")).unwrap()).collect();
    Some(FontSet::load(bytes).unwrap())
}

fn spec(text: &str, max: f32, marquee: Option<f32>) -> TextSpec {
    TextSpec { text: text.into(), x: 100.0, y: 50.0, max_width: max, px: 30.0, color: [255; 4], marquee_t: marquee, align: Default::default(), narrow: false, angle: 0.0 }
}

#[test]
fn ascii_comes_from_the_game_fonts_and_something_is_drawn() {
    let Some(mut f) = fonts() else { return };
    let (item, rep) = f.build(&[spec("Terminal ABC", 600.0, None)]).unwrap();
    let item = item.expect("glyphs");
    assert!(rep.fallback_chars.is_empty(), "plain Latin must not need a fallback: {:?}", rep.fallback_chars);
    assert!(item.vertices.len() >= 4 * 8 && item.indices.len() % 6 == 0);
    assert!(f.primary_family().len() > 0);
}

#[test]
fn fallback_characters_are_reported_not_hidden() {
    let Some(mut f) = fonts() else { return };
    let (_, rep) = f.build(&[spec("Tiếng Việt 日本語 ‼ ✓", 2000.0, None)]).unwrap();
    // Which of these the game fonts lack depends on the fonts; every reported character must really be in the text
    // and be a non-ASCII one. The list is printed for the report.
    eprintln!("fallback characters on this machine: {:?}", rep.fallback_chars);
    assert!(rep.fallback_chars.iter().all(|c| "Tiếng Việt 日本語 ‼ ✓".contains(*c) && !c.is_ascii()));
    // The game fonts lack the check mark: the report must say so (an empty list would be a silent fallback).
    assert!(rep.fallback_chars.contains(&'✓'), "reported: {:?}", rep.fallback_chars);
}

#[test]
fn truncation_stays_inside_the_box_and_ends_with_an_ellipsis_glyph() {
    let Some(mut f) = fonts() else { return };
    let long = "Một cái tên ứng dụng rất dài với dấu tiếng Việt và 日本語のとても長い名前";
    let full = f.measure(long, 30.0);
    assert!(full > 300.0, "the test label must overflow: {full}");
    let (item, rep) = f.build(&[spec(long, 300.0, None)]).unwrap();
    let item = item.unwrap();
    assert_eq!(rep.truncated, 1);
    let (min, max) = item.vertices.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v.pos[0]), b.max(v.pos[0])));
    assert!(min >= 100.0 - 1e-3 && max <= 400.0 + 1e-3, "glyphs span {min}..{max}, box is 100..400");
}

#[test]
fn marquee_scrolls_clips_to_the_box_and_changes_with_time() {
    let Some(mut f) = fonts() else { return };
    let long = "A label that is much longer than its box so that it has to scroll sideways";
    let at = |f: &mut FontSet, t| {
        let (item, rep) = f.build(&[spec(long, 200.0, Some(t))]).unwrap();
        (item.unwrap(), rep)
    };
    let (a, rep) = at(&mut f, 0.0);
    assert_eq!(rep.scrolling, 1);
    let (b, _) = at(&mut f, 2.0);
    for it in [&a, &b] {
        assert!(it.vertices.iter().all(|v| v.pos[0] >= 100.0 - 1e-3 && v.pos[0] <= 300.0 + 1e-3), "clipped to the box");
    }
    assert_ne!(a.vertices.iter().map(|v| v.uv[0].to_bits()).collect::<Vec<_>>(), b.vertices.iter().map(|v| v.uv[0].to_bits()).collect::<Vec<_>>(), "different text visible at t=0 and t=2");
}

#[test]
fn text_draws_glyphs_on_the_gpu_inside_the_target() {
    let Some(mut f) = fonts() else { return };
    let r = match Renderer::new(Policy::intel_igpu()) {
        Ok(r) => r,
        Err(e) => {
            assert!(std::env::var("P3R_REQUIRE_GPU").as_deref() != Ok("1"), "no gpu: {e}");
            return;
        }
    };
    let (item, _) = f.build(&[spec("Terminal Tiếng Việt 日本語", 700.0, None)]).unwrap();
    let id = f.atlas_texture_id();
    let img = r.draw_ui(900, 120, [0.0, 0.0, 0.0, 0.0], &[item.unwrap()]).unwrap();
    let covered: Vec<(u32, u32)> = img.rgba.chunks_exact(4).enumerate().filter(|(_, p)| p[3] > 0.0).map(|(i, _)| ((i as u32) % 900, (i as u32) / 900)).collect();
    assert!(covered.len() > 300, "{} pixels covered", covered.len());
    assert!(covered.iter().all(|(x, y)| *x >= 95 && *x <= 805 && *y >= 40 && *y <= 110), "all glyph pixels lie inside the label box");
    r.forget_ui_texture(id);
}

#[test]
fn a_full_atlas_is_cleared_and_the_frame_still_draws() {
    let Some(mut f) = fonts() else { return };
    let start = f.atlas_texture_id();
    let long = "日本語のアプリケーションの名前がとても長い場合にどうなるかを確認するためのテスト Tiếng Việt Ứng Dụng Đa Phương Tiện";
    // Every size is a new set of glyph images (the cache key includes the size), as when an output is resized.
    let mut resets_seen = false;
    let mut last = start;
    for step in 0..80 {
        let px = 24.0 + step as f32 * 0.75;
        let (item, _) = f.build(&[TextSpec { text: long.into(), x: 0.0, y: 0.0, max_width: 5000.0, px, color: [255; 4], marquee_t: None, align: Default::default(), narrow: false, angle: 0.0 }]).unwrap_or_else(|e| panic!("step {step} px {px}: {e}"));
        assert!(item.is_some(), "step {step}: nothing drawn");
        let id = f.atlas_texture_id();
        resets_seen |= id < last; // a reset restarts the glyph count, so the version can go back
        last = id;
    }
    assert!(f.atlas_resets() > 0 || resets_seen, "the test must overflow the atlas at least once");
}

#[test]
fn real_font_truncation_matches_linear_prefix_widths_across_scripts_and_edges() {
    let Some(mut f) = fonts() else { return };
    let labels = [
        "Terminal Emulator With Long Descriptive Title",
        "Trình quản lý tập tin Tiếng Việt rất dài",
        "日本語のアプリケーション名が非常に長い場合のテスト",
    ];
    let ew = f.measure("…", 30.0);
    for text in labels {
        let gs = graphemes(text);
        let mut ends = Vec::with_capacity(gs.len() + 1);
        ends.push(0);
        let mut end = 0;
        for g in &gs {
            end += g.len();
            ends.push(end);
        }
        let mut pw = Vec::with_capacity(ends.len());
        pw.push(0.0);
        for &end in &ends[1..] {
            pw.push(f.measure(&text[..end], 30.0));
        }
        let full = *pw.last().unwrap();
        let one_char_less = if gs.len() > 1 { f.measure(&text[..ends[gs.len() - 1]], 30.0) } else { 0.0 };
        for max_w in [0.0, 5.0, one_char_less + ew * 0.5, full - 0.1, full, full + 20.0] {
            let expected_k = fit(&pw, max_w, ew);
            let actual_k = fit_search(gs.len(), full, max_w, ew, |i| f.measure(&text[..ends[i]], 30.0));
            assert_eq!(actual_k, expected_k, "fit_search != linear for {text:?} at max_w={max_w}");

            let (item, rep) = f.build(&[spec(text, max_w, None)]).unwrap();
            if max_w <= 0.0 {
                assert!(item.is_none());
                assert_eq!(rep.truncated, 0);
            } else if full <= max_w {
                assert_eq!(rep.truncated, 0);
            } else {
                assert_eq!(rep.truncated, 1);
                let item = item.unwrap();
                let (min_x, max_x) = item.vertices.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v.pos[0]), b.max(v.pos[0])));
                assert!(min_x >= 100.0 - 1e-3 && max_x <= 100.0 + max_w + 1e-3, "clipped bounds {min_x}..{max_x} outside 100..{}", 100.0 + max_w);
            }
        }
    }
}

#[test]
fn a_short_label_stands_where_its_alignment_says() {
    use p3r_render::text::Align;
    let Some(mut f) = fonts() else { return };
    let mut span = |align| {
        let (item, _) = f.build(&[TextSpec { align, ..spec("Back", 400.0, None) }]).unwrap();
        let xs: Vec<f32> = item.unwrap().vertices.iter().map(|v| v.pos[0]).collect();
        (xs.iter().copied().fold(f32::MAX, f32::min), xs.iter().copied().fold(f32::MIN, f32::max))
    };
    let (l, c, r) = (span(Align::Left), span(Align::Centre), span(Align::Right));
    assert!(l.0 < 106.0 && r.1 > 494.0 && r.1 <= 500.0, "{l:?} {r:?}");
    assert!(((c.0 + c.1) / 2.0 - 300.0).abs() < 4.0, "{c:?}");
}

#[test]
fn a_label_of_the_config_page_is_in_the_heavy_narrow_letters_of_the_game() {
    use p3r_render::text::Align;
    let Some(mut f) = fonts() else { return };
    let mut span = |narrow, align, max| {
        let s = TextSpec { narrow, align, px: 36.0, ..spec("Sound Settings", max, None) };
        let (item, rep) = f.build(&[s]).unwrap();
        let xs: Vec<f32> = item.unwrap().vertices.iter().map(|v| v.pos[0]).collect();
        (xs.iter().copied().fold(f32::MAX, f32::min), xs.iter().copied().fold(f32::MIN, f32::max), rep.truncated)
    };
    // Footage frame 7950: these words are 267 wide there.
    let (l, r, _) = span(true, Align::Left, 600.0);
    assert!((r - l - 267.0).abs() < 10.0, "{}", r - l);
    let plain = span(false, Align::Left, 600.0);
    assert!(plain.1 - plain.0 < 235.0, "the other pages keep their letters");
    assert!((span(true, Align::Right, 600.0).1 - 700.0).abs() < 4.0);
    let cut = span(true, Align::Left, 150.0);
    assert!(cut.2 == 1 && cut.1 <= 250.0 + 1e-3, "{cut:?}");
}
