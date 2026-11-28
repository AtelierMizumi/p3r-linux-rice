use p3r_render::text::{fit, graphemes, marquee_offset, prefix_widths};

/// Every grapheme is 10 wide; the ellipsis is 12 wide.
fn widths(text: &str) -> Vec<f32> {
    prefix_widths(text, |s| graphemes(s).len() as f32 * 10.0)
}

#[test]
fn graphemes_keep_combining_marks_zwj_and_flags_together() {
    assert_eq!(graphemes("e\u{0301}a"), vec!["e\u{0301}", "a"]);
    assert_eq!(graphemes("👨‍👩‍👧x"), vec!["👨‍👩‍👧", "x"]);
    assert_eq!(graphemes("🇻🇳🇯🇵"), vec!["🇻🇳", "🇯🇵"]);
    assert_eq!(graphemes("日本語"), vec!["日", "本", "語"]);
    assert_eq!(graphemes(""), Vec::<&str>::new());
}

#[test]
fn fit_never_cuts_a_grapheme() {
    for text in ["Tiếng Việt dài hơn khung", "日本語のとても長いアプリ名です", "ab👨‍👩‍👧👨‍👩‍👧cd🇻🇳🇯🇵efgh", "a\u{0301}\u{0302}b\u{0303}cdefghijklmnop"] {
        let w = widths(text);
        let n = graphemes(text).len();
        for max in [0.0, 5.0, 12.0, 30.0, 55.0, 80.0, 1000.0] {
            let k = fit(&w, max, 12.0);
            assert!(k <= n, "{text} {max}");
            // The kept part is a whole number of graphemes by construction; the width claim must hold.
            if k < n {
                assert!(w[k] + 12.0 <= max + 1e-4 || k == 0, "{text} max {max}: kept {k} wide {} + ellipsis > max", w[k]);
            } else {
                assert!(w[n] <= max + 1e-4);
            }
        }
    }
}

#[test]
fn fit_keeps_all_when_it_fits_and_adds_ellipsis_width_otherwise() {
    let w = widths("abcde"); // 50 wide
    assert_eq!(fit(&w, 50.0, 12.0), 5);
    assert_eq!(fit(&w, 49.0, 12.0), 3, "3 graphemes (30) + ellipsis (12) = 42 <= 49; 4 would need 52");
    assert_eq!(fit(&w, 41.0, 12.0), 2);
}

#[test]
fn fit_with_no_room_keeps_none() {
    let w = widths("abcde");
    assert_eq!(fit(&w, 0.0, 12.0), 0);
    assert_eq!(fit(&w, 11.0, 12.0), 0);
    assert_eq!(fit(&widths(""), 0.0, 12.0), 0);
}

#[test]
fn marquee_is_zero_when_it_fits_and_ping_pongs_when_it_does_not() {
    assert_eq!(marquee_offset(0.0, 5.0), 0.0);
    assert_eq!(marquee_offset(-3.0, 5.0), 0.0);
    let overflow = 100.0;
    // Rest at the start, then slide, rest at the end, then slide back (40 px/s, 1 s rests: placeholder constants).
    assert_eq!(marquee_offset(overflow, 0.0), 0.0);
    assert_eq!(marquee_offset(overflow, 0.9), 0.0);
    let mid = marquee_offset(overflow, 1.0 + 1.25);
    assert!((mid - 50.0).abs() < 0.5, "{mid}");
    assert_eq!(marquee_offset(overflow, 1.0 + 2.5 + 0.5), overflow);
    let period = 2.0 * (1.0 + 2.5);
    assert!((marquee_offset(overflow, 0.3) - marquee_offset(overflow, 0.3 + period)).abs() < 1e-3, "loops");
    for i in 0..1000 {
        let o = marquee_offset(overflow, i as f32 * 0.037);
        assert!((0.0..=overflow).contains(&o), "{o}");
    }
}
