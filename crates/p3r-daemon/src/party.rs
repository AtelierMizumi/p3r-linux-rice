//! The portraits of the Stats card and of Social Link. Each is several megabytes, so only those one key away are kept.
use p3r_data::{Pack, Texture};
use p3r_ui::stats::{Move, StatsPage, VITALS};
use p3r_ui::{CampState, PartyPicture, MEMBERS};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

/// Two for each member follow each other from here.
const PARTY_ID_BASE: u64 = 300;
/// Members are numbered from 0, the faces of Social Link from here by their arcana.
const LINKS: usize = 100;
const BUSTS: &str = "Xrd777/UI/Camp/Commu/Textures/T_UI_Camp_Commu_Bustup_";
const FOLDER: &str = "Xrd777/UI/Camp/Status/Textures/T_UI_Camp_Status_Character_";
/// What the glass never shows of the portrait and of its shadow, in their own pixels: left and top.
const HIDDEN: [[u32; 2]; 2] = [[330, 240], [170, 0]];

/// A picture without its empty rim, and where it lay.
#[derive(Debug)]
pub struct Cut {
    pub texture: Arc<Texture>,
    pub id: u64,
    pub from: [f32; 2],
    /// How many pixels of the whole picture one of these covers.
    pub scale: f32,
}

#[derive(Default)]
pub struct Party {
    pack: PathBuf,
    here: HashMap<usize, [Cut; 2]>,
    coming: Option<(usize, Receiver<Option<[Cut; 2]>>)>,
    /// Not in this pack: the card then has no portrait.
    lost: Vec<usize>,
}

/// The part of `t` right of and below `from` that is not empty, with an empty rim.
fn cut(t: &Texture, from: [u32; 2]) -> (Texture, [f32; 2]) {
    let (w, h) = (t.width, t.height);
    let alpha = |x: u32, y: u32| t.rgba8[((y * w + x) * 4 + 3) as usize] > 0;
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in from[1].min(h)..h {
        for x in (from[0].min(w)..w).filter(|x| alpha(*x, y)) {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
    }
    if x0 >= x1 {
        (x0, y0, x1, y1) = (0, 0, 1, 1);
    }
    // One empty pixel around it: beyond the edge the sampler goes on with the last one it finds.
    let (cw, ch) = (x1 - x0 + 2, y1 - y0 + 2);
    let mut rgba8 = vec![0; (cw * ch * 4) as usize];
    for y in y0..y1 {
        let to = (((y - y0 + 1) * cw + 1) * 4) as usize;
        rgba8[to..to + ((x1 - x0) * 4) as usize].copy_from_slice(&t.rgba8[((y * w + x0) * 4) as usize..((y * w + x1) * 4) as usize]);
    }
    (Texture { width: cw, height: ch, srgb: t.srgb, rgba8 }, [x0 as f32 - 1.0, y0 as f32 - 1.0])
}

/// Which picture stands for an arcana. The Fool is the club, whose first picture shows nobody.
fn bust_name(arcana: usize) -> String {
    format!("{BUSTS}{:04}", if arcana == 0 { 105 } else { (arcana + 1) * 100 })
}

/// The outline of a picture alone, at half its size: the shade it throws.
fn shade(t: &Texture) -> Texture {
    let (w, h) = (t.width / 2, t.height / 2);
    let rgba8 = (0..h).flat_map(|y| (0..w).flat_map(move |x| [255, 255, 255, t.rgba8[((y * 2 * t.width + x * 2) * 4 + 3) as usize]])).collect();
    Texture { width: w, height: h, srgb: t.srgb, rgba8 }
}

fn load(pack: &Path, who: usize) -> Option<[Cut; 2]> {
    let pack = Pack::open(pack).ok()?;
    if let Some(arcana) = who.checked_sub(LINKS) {
        let stem = bust_name(arcana);
        let t = Texture::from_png_and_meta(&pack.read(&format!("{stem}.png")).ok()?, &pack.read(&format!("{stem}.tex.json")).ok()?).ok()?;
        let (t, from) = cut(&t, [0, 0]);
        let id = PARTY_ID_BASE + (who * 2) as u64;
        let dark = Cut { texture: Arc::new(shade(&t)), id: id + 1, from, scale: 2.0 };
        return Some([Cut { texture: Arc::new(t), id, from, scale: 1.0 }, dark]);
    }
    let one = |k: usize, name: &str| {
        let stem = format!("{FOLDER}{name}{:04}", MEMBERS[who]);
        let t = Texture::from_png_and_meta(&pack.read(&format!("{stem}.png")).ok()?, &pack.read(&format!("{stem}.tex.json")).ok()?).ok()?;
        let (t, from) = cut(&t, HIDDEN[k]);
        Some(Cut { texture: Arc::new(t), id: PARTY_ID_BASE + (who * 2 + k) as u64, from, scale: 1.0 })
    };
    Some([one(0, "")?, one(1, "Shadow_")?])
}

/// Who may be seen next, the most urgent first.
pub fn wanted(page: &StatsPage, chosen: usize) -> Vec<usize> {
    if chosen >= VITALS {
        return Vec::new();
    }
    let mut v = vec![chosen];
    if page.on_card() {
        v.extend([(chosen + 1) % VITALS, (chosen + VITALS - 1) % VITALS]);
        if let Move::Change(from) = page.moved() {
            v.push(from);
        }
    }
    v
}

/// The faces of Social Link that may be seen next: the one shown, or the one that Space would show, and its neighbours.
pub fn wanted_links(state: &CampState) -> Vec<usize> {
    let here = state.selected();
    let Some(first) = state.link_arcana(here) else { return Vec::new() };
    let d = state.detail();
    let mut v = vec![first];
    if d.is_open() {
        let n = state.row_count();
        v.extend([here + 1, here + n - 1].iter().filter_map(|r| state.link_arcana(r % n)));
        if let p3r_ui::detail::Move::Turn { from, .. } = d.moved() {
            v.extend(state.link_arcana(from));
        }
    }
    v.into_iter().map(|a| LINKS + a).collect()
}

impl Party {
    pub fn new(pack: &Path) -> Self {
        Self { pack: pack.into(), ..Default::default() }
    }

    /// Loads who is wanted, one at a time. Returns the ids of the pictures that are no longer kept.
    pub fn keep(&mut self, wanted: &[usize]) -> Vec<u64> {
        if let Some((who, rx)) = &self.coming {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => {}
                got => {
                    match got.ok().flatten() {
                        Some(two) => drop(self.here.insert(*who, two)),
                        None => self.lost.push(*who),
                    }
                    self.coming = None;
                }
            }
        }
        let gone: Vec<usize> = self.here.keys().filter(|k| !wanted.contains(k)).copied().collect();
        let ids = gone.iter().filter_map(|k| self.here.remove(k)).flat_map(|two| two.map(|c| c.id)).collect();
        if self.coming.is_none() {
            if let Some(who) = wanted.iter().copied().find(|w| !self.is_settled(*w)) {
                let (tx, rx) = channel();
                let pack = self.pack.clone();
                std::thread::spawn(move || tx.send(load(&pack, who)));
                self.coming = Some((who, rx));
            }
        }
        ids
    }

    /// Loaded, or known to be missing.
    pub fn is_settled(&self, who: usize) -> bool {
        self.here.contains_key(&who) || self.lost.contains(&who)
    }

    pub fn is_waiting(&self) -> bool {
        self.coming.is_some()
    }

    pub fn picture(&self, which: PartyPicture) -> Option<&Cut> {
        let (who, k) = match which {
            PartyPicture::Portrait(w) => (w, 0),
            PartyPicture::Shadow(w) => (w, 1),
            PartyPicture::Bust(a) => (LINKS + a, 0),
            PartyPicture::BustShadow(a) => (LINKS + a, 1),
        };
        self.here.get(&who).map(|two| &two[k])
    }

    /// Loads everyone in `who` now, for pictures that are not in a hurry.
    pub fn load_now(&mut self, who: &[usize]) {
        for w in who {
            match load(&self.pack, *w) {
                Some(two) => drop(self.here.insert(*w, two)),
                None => self.lost.push(*w),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_keeps_one_empty_pixel_around_it_and_its_place() {
        let mut t = Texture { width: 4, height: 3, srgb: true, rgba8: vec![0; 48] };
        for (x, y) in [(0, 0), (2, 1), (3, 2)] {
            t.rgba8[(y * 4 + x) * 4 + 3] = 9;
        }
        let (c, from) = cut(&t, [1, 0]);
        assert_eq!((c.width, c.height, from), (4, 4, [1.0, 0.0]));
        assert_eq!(c.rgba8.iter().filter(|v| **v == 9).count(), 2);
        assert_eq!(cut(&Texture { width: 2, height: 1, srgb: true, rgba8: vec![0; 8] }, [0, 0]).0.rgba8.len(), 36);
    }

    #[test]
    fn a_pack_without_portraits_is_asked_once() {
        let mut p = Party::new(Path::new("/nowhere"));
        for _ in 0..200 {
            p.keep(&[2]);
            if p.is_settled(2) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(p.is_settled(2) && p.picture(PartyPicture::Portrait(2)).is_none());
        p.keep(&[2]);
        assert!(!p.is_waiting());
    }
}
