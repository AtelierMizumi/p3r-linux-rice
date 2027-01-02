//! What is in the clip or file shown large on Item. It is read and made small beside the drawing loop, one at a time, and
//! only once the cursor has rested on it.
use p3r_actions::peek::{peek_clip, peek_file, picture_kind, Look};
use p3r_data::Texture;
use p3r_ui::thing::Thing;
use std::io::Cursor;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

const ID_BASE: u64 = 1 << 40;
/// Who leafs through a folder full of photographs does not want all of them read.
const REST: Duration = Duration::from_millis(110);
/// A disk that does not answer is given up, so that the next thing can be looked at.
const GIVE_UP: Duration = Duration::from_secs(8);
/// More pixels than the largest photographs people keep have: decoded they would fill the memory.
const MOST_PIXELS: u64 = 60_000_000;

type Seen = (Look, Option<Texture>);

/// What the page is to know after a step.
#[derive(Clone)]
pub struct News {
    pub look: Look,
    /// Width and height of the picture in the pixels of the screen.
    pub size: Option<[u32; 2]>,
}

#[derive(Default)]
pub struct Preview {
    want: Option<(Thing, Instant)>,
    coming: Option<(Thing, Instant, Receiver<Seen>)>,
    /// What has been read, and its picture under an id of its own.
    seen: Option<(Thing, News)>,
    picture: Option<(Arc<Texture>, u64)>,
    made: u64,
}

impl Preview {
    /// `want` is what the page shows, `room` the most pixels its picture may have. Returns the picture that is not needed
    /// any more, and what has been found out. `told` says that the page still knows it.
    pub fn tick(&mut self, want: Option<Thing>, told: bool, room: [u32; 2], now: Instant) -> (Option<u64>, Option<News>) {
        self.tick_with(want, told, now, move |t| look_at(t, room))
    }

    fn tick_with(&mut self, want: Option<Thing>, told: bool, now: Instant, read: impl FnOnce(&Thing) -> Seen + Send + 'static) -> (Option<u64>, Option<News>) {
        let want = want.filter(|t| matches!(t, Thing::Clip(_) | Thing::File(_)));
        let mut old = None;
        if want.as_ref() != self.want.as_ref().map(|w| &w.0) {
            self.want = want.map(|t| (t, now));
            self.seen = None;
            old = self.picture.take().map(|p| p.1);
        }
                if let Some((thing, since, rx)) = &self.coming {
            match rx.try_recv() {
                Err(TryRecvError::Empty) if now.saturating_duration_since(*since) < GIVE_UP => {}
                got => {
                    if self.want.as_ref().is_some_and(|w| w.0 == *thing) {
                        let (look, t) = got.unwrap_or_else(|_| (Look { note: "It does not answer", ..Default::default() }, None));
                        self.made += 1;
                        let found = News { look, size: t.as_ref().map(|t| [t.width, t.height]) };
                        self.picture = t.map(|t| (Arc::new(t), ID_BASE + self.made));
                        self.seen = Some((thing.clone(), found));
                    }
                    self.coming = None;
                }
            }
        }
        let news = self.seen.as_ref().filter(|_| !told).map(|s| s.1.clone());
        if let (None, Some((thing, since))) = (&self.coming, &self.want) {
            if self.seen.is_none() && now.saturating_duration_since(*since) >= REST {
                let (tx, rx) = channel();
                let asked = thing.clone();
                std::thread::spawn(move || tx.send(read(&asked)));
                self.coming = Some((thing.clone(), now, rx));
            }
        }
        (old, news)
    }

    /// Something is still to come.
    pub fn is_waiting(&self) -> bool {
        self.coming.is_some() || (self.want.is_some() && self.seen.is_none())
    }

    pub fn picture(&self) -> Option<(&Arc<Texture>, u64)> {
        self.picture.as_ref().map(|(t, id)| (t, *id))
    }
}

fn look_at(thing: &Thing, room: [u32; 2]) -> Seen {
    let (mut look, bytes) = match thing {
        Thing::Clip(c) => peek_clip(c),
        Thing::File(p) => peek_file(p),
        _ => return Default::default(),
    };
    let Some(bytes) = bytes else { return (look, None) };
    match decode(&bytes) {
        Ok(t) => {
            look.pixels = Some((t.width, t.height));
            (look, Some(shrink(&t, room)))
        }
        Err(note) => {
            look.note = note;
            (look, None)
        }
    }
}

fn decode(b: &[u8]) -> Result<Texture, &'static str> {
    const BROKEN: &str = "The picture is damaged";
    let fits = |w: u32, h: u32| if w as u64 * h as u64 > MOST_PIXELS { Err("Too large for a preview") } else { Ok(()) };
    if picture_kind(b) == Some("png") {
        // The header alone: nothing is set aside for a picture that will not be read.
        let mut head = png::Decoder::new(b);
        let head = head.read_header_info().map_err(|_| BROKEN)?;
        fits(head.width, head.height)?;
        return crate::wallpaper::decode(b).ok_or(BROKEN);
    }
    use zune_jpeg::zune_core::{colorspace::ColorSpace, options::DecoderOptions};
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut d = zune_jpeg::JpegDecoder::new_with_options(Cursor::new(b), options);
    d.decode_headers().map_err(|_| BROKEN)?;
    let (w, h) = d.dimensions().ok_or(BROKEN)?;
    fits(w as u32, h as u32)?;
    let turn = d.exif().and_then(|e| orientation(e)).unwrap_or(1);
    let rgba8 = d.decode().map_err(|_| BROKEN)?;
    if rgba8.len() != w * h * 4 {
        return Err(BROKEN);
    }
    Ok(upright(Texture { width: w as u32, height: h as u32, srgb: false, rgba8 }, turn))
}

/// How the camera was held, 1 to 8, from the first directory of the EXIF data.
fn orientation(e: &[u8]) -> Option<u8> {
    let e = e.strip_prefix(b"Exif\0\0").unwrap_or(e);
    let little = e.starts_with(b"II");
    let two = |at: usize| e.get(at..at + 2).map(|b| if little { u16::from_le_bytes([b[0], b[1]]) } else { u16::from_be_bytes([b[0], b[1]]) });
    let four = |at: usize| e.get(at..at + 4).map(|b| if little { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) } else { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) });
    let dir = four(4)? as usize;
    (0..two(dir)? as usize).map(|i| dir + 2 + 12 * i).find(|at| two(*at) == Some(0x112)).and_then(|at| two(at + 8)).map(|v| v as u8).filter(|v| (1..=8).contains(v))
}

fn upright(t: Texture, turn: u8) -> Texture {
    if turn == 1 {
        return t;
    }
    let (w, h) = (t.width as usize, t.height as usize);
    let (nw, nh) = if turn >= 5 { (h, w) } else { (w, h) };
    let mut rgba8 = vec![0; t.rgba8.len()];
    for y in 0..nh {
        for x in 0..nw {
            let (sx, sy) = match turn {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            let (to, from) = ((y * nw + x) * 4, (sy * w + sx) * 4);
            rgba8[to..to + 4].copy_from_slice(&t.rgba8[from..from + 4]);
        }
    }
    Texture { width: nw as u32, height: nh as u32, rgba8, ..t }
}

/// The picture no larger than `room`, each pixel the mean of those it stands for. A small one stays as it is.
fn shrink(t: &Texture, room: [u32; 2]) -> Texture {
    let k = (room[0] as f64 / t.width as f64).min(room[1] as f64 / t.height as f64).min(1.0);
    if k >= 1.0 {
        return t.clone();
    }
    let size = |n: u32| ((n as f64 * k).round() as u32).max(1);
    let (w, h) = (size(t.width), size(t.height));
    let span = |i: u32, n: u32, of: u32| {
        let a = (i as u64 * of as u64 / n as u64) as u32;
        (a, (((i + 1) as u64 * of as u64).div_ceil(n as u64) as u32).clamp(a + 1, of))
    };
    let mut rgba8 = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let (y0, y1) = span(y, h, t.height);
        for x in 0..w {
            let (x0, x1) = span(x, w, t.width);
            let mut sum = [0u64; 4];
            for sy in y0..y1 {
                let row = ((sy * t.width + x0) * 4) as usize..((sy * t.width + x1) * 4) as usize;
                for p in t.rgba8[row].chunks_exact(4) {
                    let a = p[3] as u64;
                    // What cannot be seen has no say in the colour.
                    (0..3).for_each(|c| sum[c] += p[c] as u64 * a);
                    sum[3] += a;
                }
            }
            let n = ((x1 - x0) * (y1 - y0)) as u64;
            let a = sum[3].max(1);
            rgba8.extend([(sum[0] / a) as u8, (sum[1] / a) as u8, (sum[2] / a) as u8, (sum[3] / n) as u8]);
        }
    }
    Texture { width: w, height: h, srgb: t.srgb, rgba8 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: u32, h: u32) -> Texture {
        Texture { width: w, height: h, srgb: false, rgba8: (0..w * h).flat_map(|i| [(i % 256) as u8, 0, 0, 255]).collect() }
    }

    #[test]
    fn a_large_picture_is_made_small_and_keeps_its_shape() {
        let s = shrink(&picture(4000, 1000), [700, 440]);
        assert_eq!((s.width, s.height, s.rgba8.len()), (700, 175, 700 * 175 * 4));
        assert!(s.rgba8.chunks_exact(4).all(|p| p[3] == 255));
        assert_eq!(shrink(&picture(5000, 1), [700, 440]).height, 1);
        assert_eq!(shrink(&picture(30, 20), [700, 440]).width, 30, "never made larger");
    }

    #[test]
    fn a_photograph_stands_as_the_camera_was_held() {
        // Three pixels in a row become a column: 6 is a quarter turn to the right.
        let t = Texture { width: 3, height: 1, srgb: false, rgba8: [1, 2, 3].iter().flat_map(|v| [*v, 0, 0, 255]).collect() };
        let red = |t: &Texture| t.rgba8.chunks_exact(4).map(|p| p[0]).collect::<Vec<_>>();
        let six = upright(t.clone(), 6);
        assert_eq!((six.width, six.height, red(&six)), (1, 3, vec![1, 2, 3]));
        assert_eq!(red(&upright(t.clone(), 8)), [3, 2, 1]);
        assert_eq!(red(&upright(t, 3)), [3, 2, 1]);
        let exif = [b"II*\0".as_slice(), &8u32.to_le_bytes(), &1u16.to_le_bytes(), &0x112u16.to_le_bytes(), &3u16.to_le_bytes(), &1u32.to_le_bytes(), &6u32.to_le_bytes()].concat();
        assert_eq!(orientation(&exif), Some(6));
        for n in 0..exif.len() {
            let _ = orientation(&exif[..n]);
        }
    }

    #[test]
    fn broken_and_huge_pictures_say_so() {
        assert!(decode(b"\x89PNG\r\n\x1a\nnothing").is_err());
        assert!(decode(&[0xff, 0xd8, 0xff, 0xe0, 1, 2, 3]).is_err());
        let mut huge = Vec::new();
        let mut e = png::Encoder::new(&mut huge, 100_000, 100_000);
        e.set_color(png::ColorType::Rgba);
        drop(e.write_header().unwrap());
        assert_eq!(decode(&huge).unwrap_err(), "Too large for a preview");
    }

    #[test]
    fn only_what_the_cursor_rests_on_is_read_and_its_picture_goes_with_it() {
        let file = |n: &str| Some(Thing::File(n.into()));
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut p = Preview::default();
        let seen = |_: &Thing| (Look::default(), Some(picture(2, 2)));
        for (i, n) in ["a", "b", "c"].iter().enumerate() {
            p.tick_with(file(n), false, at(50 * i as u64), |_| panic!("passed by"));
        }
        assert!(p.coming.is_none() && p.is_waiting());
        p.tick_with(file("c"), false, at(300), seen);
        let news = (0..200).find_map(|_| {
            std::thread::sleep(Duration::from_millis(5));
            p.tick_with(file("c"), false, at(310), seen).1
        });
        assert_eq!(news.unwrap().size, Some([2, 2]));
        let id = p.picture().unwrap().1;
        assert!(!p.is_waiting());
        assert!(p.tick_with(file("c"), true, at(320), |_| panic!("read already")).1.is_none());
        // On and back again between two frames: the page has forgotten, the thing is the same.
        let again = p.tick_with(file("c"), false, at(330), |_| panic!("read already"));
        assert_eq!((again.0, again.1.expect("told again").size, p.picture().unwrap().1), (None, Some([2, 2]), id));
        assert_eq!(p.tick_with(None, false, at(400), seen).0, Some(id));
        assert!(p.picture().is_none() && !p.is_waiting());
    }
}
