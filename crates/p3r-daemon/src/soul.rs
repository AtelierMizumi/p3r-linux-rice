//! The Persona of the chosen program, which stands on the Persona page instead of Makoto, and the tarot card in his hand on
//! Social Link. Both come from the folder `scripts/build-soul.py` makes; without it the pages show Makoto alone.
use crate::app::AppError;
use crate::screens::{backdrop_item_cached, fit_viewport, CANVAS};
use glam::Vec3;
use p3r_actions::camp::PersonaSnapshot;
use p3r_data::{Clip, SkinnedMesh, Texture};
use p3r_render::{Blend, HeroAssets, HeroBlitParams, HeroCamera, HeroPass, PersonaLight, PersonaSkin, StencilMode, UiItem, UiVertex};
use p3r_ui::camp::{CampSnapshot, CampState};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The words of an arcana, by its number.
const WORDS_ID_BASE: u64 = 1 << 57;
/// How far right of the middle the game puts the figure, and where its words stand (centre and size), on the canvas.
const FIGURE_RIGHT: f32 = 440.0;
const WORDS: [f32; 4] = [1310.0, 705.0, 1024.0, 512.0];
const WORDS_CYAN: [u8; 4] = [41, 199, 250, 191];

#[derive(Debug, Clone, Deserialize)]
struct Row {
    id: u32,
    arcana: u32,
    fov: f32,
    /// Centimetres: away from the camera, to the right, up.
    place: [f32; 3],
    /// Degrees: pitch, yaw, roll.
    turn: [f32; 3],
    light: Light,
}

/// As [`PersonaLight`].
#[derive(Debug, Clone, Copy, Deserialize)]
struct Light {
    direction: [f32; 3],
    light: [f32; 3],
    shadow: [f32; 3],
    high: [f32; 3],
    rim: [f32; 3],
    high_bias: f32,
}

impl From<Light> for PersonaLight {
    fn from(Light { direction, light, shadow, high, rim, high_bias }: Light) -> Self {
        Self { direction, light, shadow, high, rim, high_bias }
    }
}

#[derive(Deserialize)]
struct Index {
    version: u32,
    personas: Vec<Row>,
}

/// The folder with the models.
pub struct Soul {
    dir: PathBuf,
    rows: Vec<Row>,
}

pub struct Persona {
    pub assets: HeroAssets,
    idle: Clip,
    camera: HeroCamera,
    words: Arc<Texture>,
    arcana: u32,
}

impl Soul {
    pub fn open(dir: &Path) -> Result<Self, AppError> {
        let bytes = read(dir, "soul.json")?;
        let index: Index = serde_json::from_slice(&bytes).map_err(|e| AppError::Pack(format!("soul.json: {e}")))?;
        if index.version != 2 || index.personas.is_empty() {
            return Err(AppError::Pack("soul.json: made by another version, run scripts/build-soul.py".into()));
        }
        Ok(Self { dir: dir.into(), rows: index.personas })
    }

    /// The number of the arcana of the one that stands for a program, as the game counts them: the Fool is 1.
    pub fn arcana_of(&self, app_id: &str) -> Option<usize> {
        self.rows.get(self.who(app_id)).map(|r| r.arcana as usize).filter(|a| (1..=22).contains(a))
    }

    /// The Persona of a program: always the same one.
    pub fn who(&self, app_id: &str) -> usize {
        persona_of(app_id, self.rows.len())
    }

    /// A folder made before 2027-01-02 has neither the fronts nor the ways it moves on the page of one link.
    pub fn card(&self) -> Result<Card, AppError> {
        let named = |names: &[&str]| names.iter().map(|n| clip(&self.dir, &format!("card-{n}.glb"))).collect::<Result<Vec<_>, _>>();
        let mut clips = named(&["start", "loop"])?;
        let fronts = match (named(&["list-start", "list-loop", "list-cancel"]), picture(&self.dir, "card-fronts.png")) {
            (Ok(more), Ok(p)) => {
                clips.extend(more);
                Some(p)
            }
            _ => None,
        };
        Ok(Card { mesh: mesh(&self.dir, "card.glb")?, back: picture(&self.dir, "card.png")?, fronts, clips })
    }

    /// Decodes for a tenth of a second or so: call it off the drawing thread.
    pub fn load(&self, who: usize) -> Result<Persona, AppError> {
        let row = self.rows.get(who).ok_or_else(|| AppError::Pack(format!("no Persona {who}")))?;
        let n = format!("{:04}", row.id);
        let skin = PersonaSkin {
            color: picture(&self.dir, &format!("{n}.png"))?,
            shade: picture(&self.dir, &format!("{n}-shade.png"))?,
            mask: Texture { srgb: false, ..picture(&self.dir, &format!("{n}-mask.png"))? },
        };
        Ok(Persona {
            assets: HeroAssets::persona(mesh(&self.dir, &format!("{n}.glb"))?, skin, row.light.into()),
            idle: clip(&self.dir, &format!("{n}-idle.glb"))?,
            camera: camera(row),
            words: Arc::new(picture(&self.dir, &format!("word-{:03}.png", row.arcana))?),
            arcana: row.arcana,
        })
    }
}

/// The tarot card with its pictures and the ways it moves.
pub struct Card {
    pub mesh: SkinnedMesh,
    pub back: Texture,
    pub fronts: Option<Texture>,
    pub clips: Vec<Clip>,
}

fn read(dir: &Path, name: &str) -> Result<Vec<u8>, AppError> {
    std::fs::read(dir.join(name)).map_err(|e| AppError::Pack(format!("{}: {e}", dir.join(name).display())))
}

fn mesh(dir: &Path, name: &str) -> Result<SkinnedMesh, AppError> {
    SkinnedMesh::from_glb(&read(dir, name)?).map_err(|e| AppError::Pack(format!("{name}: {e}")))
}

fn clip(dir: &Path, name: &str) -> Result<Clip, AppError> {
    Clip::from_glb(&read(dir, name)?).map_err(|e| AppError::Pack(format!("{name}: {e}")))
}

pub(crate) fn picture(dir: &Path, name: &str) -> Result<Texture, AppError> {
    let png = read(dir, name)?;
    let side = |at: usize| png.get(at..at + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let meta = format!(r#"{{"width":{},"height":{},"srgb":true}}"#, side(16), side(20));
    Texture::from_png_and_meta(&png, meta.as_bytes()).map_err(|e| AppError::Pack(format!("{name}: {e}")))
}

/// FNV-1a, which is the same in every build: the Persona of a program must not change with an update.
fn persona_of(app_id: &str, of: usize) -> usize {
    let hash = app_id.trim().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    (hash % of.max(1) as u64) as usize
}

/// The game films every Persona on a square with a camera that never moves.
fn camera(row: &Row) -> HeroCamera {
    let [away, right, up] = row.place.map(|v| v / 100.0);
    let half = (row.fov.to_radians() * 0.5).tan() * CANVAS[0] / CANVAS[1];
    HeroCamera {
        fov_h_deg: 2.0 * half.atan().to_degrees(),
        chara_pos: Vec3::new(right, up, -away),
        chara_rot_deg: row.turn,
        contour: None,
        ..Default::default()
    }
}

/// The program the chosen row of the Persona page stands for, if it stands for one.
pub fn program_of(state: &CampState) -> Option<&str> {
    let CampSnapshot::Persona(s) = state.snapshot() else { return None };
    let PersonaSnapshot { windows, workspaces } = s;
    let window = match state.tab() {
        0 => windows.get(state.selected()),
        // The first row shows all of them.
        _ => workspaces.get(state.selected().checked_sub(1)?).and_then(|w| s.front_window(w)),
    };
    window.map(|w| w.app_id.as_str())
}

/// How a Persona comes: from the right when the page opens, out of nothing when another one was there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arrival {
    Opening,
    Change,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    /// To the right of its place, on the canvas.
    right: f32,
    alpha: f32,
    words: f32,
}

const THERE: Look = Look { right: 0.0, alpha: 1.0, words: 1.0 };
/// By then nothing moves in any more.
const ARRIVED: Duration = Duration::from_millis(600);

/// `t` seconds after it came. The times are those of `DT_CampParamPersona`, checked against the footage.
fn look(arrival: Arrival, t: f32) -> Look {
    let part = |wait: f32, frames: f32| ((t * 60.0 - wait) / frames).clamp(0.0, 1.0);
    let up2 = |x: f32| 1.0 - (1.0 - x) * (1.0 - x);
    match arrival {
        Arrival::Opening => Look { right: 300.0 * (1.0 - part(0.0, 20.0)).powf(3.85), alpha: 1.0, words: up2(part(20.0, 14.0)) },
        Arrival::Change => Look { right: 0.0, alpha: up2(part(2.0, 14.0)), words: up2(part(0.0, 14.0)) },
    }
}

/// What a page has to do after [`Guests::turn`].
#[derive(Debug, PartialEq, Eq)]
pub enum Turn {
    Same,
    /// Somebody came or went: the GPU needs to know.
    Other,
}

struct Shown {
    who: usize,
    persona: Persona,
    since: Instant,
    arrival: Arrival,
}

/// Who stands on the page. One Persona is read at a time and never on the drawing thread, so that running down the list with
/// a held key does not stutter; whoever was passed by meanwhile is not read at all.
#[derive(Default)]
pub struct Guests {
    soul: Option<Arc<Soul>>,
    wanted: Option<usize>,
    /// The page has shown someone since it opened.
    met: bool,
    loading: Option<(usize, Receiver<Result<Persona, AppError>>)>,
    /// Could not be read: Makoto stays for this one.
    lost: Vec<usize>,
    shown: Option<Shown>,
}

impl Guests {
    pub fn new(soul: Option<Arc<Soul>>) -> Self {
        Self { soul, ..Default::default() }
    }

    /// `program` is the one to show, `None` off the page and for a row without a program.
    pub fn turn(&mut self, on_page: bool, program: Option<&str>, now: Instant) -> Turn {
        let Some(soul) = self.soul.clone() else { return Turn::Same };
        self.met &= on_page;
        self.wanted = program.filter(|_| on_page).map(|p| soul.who(p)).filter(|w| !self.lost.contains(w));
        let mut turn = Turn::Same;
        if self.shown.is_some() && self.shown.as_ref().map(|s| s.who) != self.wanted {
            self.shown = None;
            turn = Turn::Other;
        }
        if let Some((who, rx)) = self.loading.take() {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => self.loading = Some((who, rx)),
                Ok(Ok(persona)) if self.wanted == Some(who) && self.shown.is_none() => {
                    let arrival = if self.met { Arrival::Change } else { Arrival::Opening };
                    self.met = true;
                    self.shown = Some(Shown { who, persona, since: now, arrival });
                    turn = Turn::Other;
                }
                Ok(Ok(_)) => {}
                Ok(Err(e)) => self.miss(who, &e.to_string()),
                Err(TryRecvError::Disconnected) => self.miss(who, "reading it failed"),
            }
        }
        if let (Some(who), None, None) = (self.wanted, &self.shown, &self.loading) {
            let (tx, rx) = channel();
            std::thread::spawn(move || tx.send(soul.load(who)));
            self.loading = Some((who, rx));
        }
        turn
    }

    fn miss(&mut self, who: usize, why: &str) {
        eprintln!("p3r-daemon: a Persona stays away, run scripts/build-soul.py: {why}");
        self.lost.push(who);
        self.wanted = self.wanted.filter(|w| *w != who);
    }

    /// Nothing else wakes the loop when it has been read.
    pub fn is_waiting(&self) -> bool {
        self.loading.is_some()
    }

    /// Makoto leaves the page as soon as a Persona is meant to stand there, not only when it is there.
    pub fn takes_the_stage(&self) -> bool {
        self.wanted.is_some()
    }

    pub fn assets(&self) -> Option<&HeroAssets> {
        self.shown.as_ref().map(|s| &s.persona.assets)
    }

    /// Words the GPU can forget once somebody came or went.
    pub fn old_words(&self) -> impl Iterator<Item = u64> + '_ {
        let now = self.shown.as_ref().map(|s| s.persona.arcana);
        self.soul.iter().flat_map(|s| &s.rows).map(|r| r.arcana).filter(move |a| Some(*a) != now).map(|a| WORDS_ID_BASE + a as u64)
    }

    pub fn arcana_of(&self, app_id: &str) -> Option<usize> {
        self.soul.as_ref()?.arcana_of(app_id)
    }

    /// Until when the entrance goes on.
    pub fn moving_until(&self) -> Option<Instant> {
        self.shown.as_ref().map(|s| s.since + ARRIVED)
    }

    /// The words of its arcana and over them the figure. The game has the words in front; the owner wants to see the Persona.
    /// `near` is how far the page has gone over to its second layer, 0 to 1: the words leave and the figure steps back.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, pass: &mut HeroPass<'_>, white: &Arc<Texture>, out: (u32, u32), now: Instant, still: bool, near: f32, items: &mut Vec<UiItem>) -> Result<(), AppError> {
        let Some(s) = &self.shown else { return Ok(()) };
        let t = if still { 0.0 } else { now.saturating_duration_since(s.since).as_secs_f32() };
        let l = if still { THERE } else { look(s.arrival, t) };
        let p = &s.persona;
        let id = pass
            .render(&p.assets, Some(&p.idle), p.idle.looped(t), &p.camera, None, None, &HeroBlitParams::default(), out)
            .map_err(|e| AppError::Render(e.to_string()))?;
        let [x0, y0, w, _] = fit_viewport(out);
        let k = w / CANVAS[0];
        let mut figure = backdrop_item_cached(white, Some(id), out);
        // The status page of the game shows it this much smaller, about this point.
        let (size, [px, py]) = (1.0 + (1.0 / 1.11 - 1.0) * near, crate::screens::to_output([1400.0, 560.0], fit_viewport(out)));
        for v in &mut figure.vertices {
            v.pos[0] += (FIGURE_RIGHT + l.right) * k;
            v.pos = [px + (v.pos[0] - px) * size, py + (v.pos[1] - py) * size];
            v.rgba[3] = (255.0 * l.alpha) as u8;
        }
        let [cx, cy, ww, wh] = WORDS;
        let [r, g, b, a] = WORDS_CYAN;
        let v = |u: f32, t: f32| UiVertex {
            pos: [x0 + (cx + (u - 0.5) * ww) * k, y0 + (cy + (t - 0.5) * wh) * k],
            uv: [u, t],
            rgba: [r, g, b, (a as f32 * l.words * (1.0 - near)) as u8],
        };
        items.push(UiItem {
            vertices: vec![v(0.0, 0.0), v(1.0, 0.0), v(1.0, 1.0), v(0.0, 1.0)],
            indices: vec![0, 1, 2, 0, 2, 3],
            texture: Arc::clone(&p.words),
            texture_id: Some(WORDS_ID_BASE + p.arcana as u64),
            blend: Blend::Alpha,
            stencil: StencilMode::None,
        });
        items.push(figure);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3r_actions::camp::{NiriWindow, NiriWorkspace};
    use p3r_ui::camp::{CampEvent, CampScreenKind};

    fn here() -> Option<Soul> {
        Soul::open(&PathBuf::from(std::env::var("HOME").unwrap()).join(".local/share/p3r-desktop/soul")).ok()
    }

    #[test]
    fn a_program_keeps_its_persona_and_all_of_them_have_work() {
        assert_eq!(persona_of("kitty", 12), persona_of(" Kitty ", 12));
        // Must never change, or everybody's programs swap their Personas with an update.
        assert_eq!([persona_of("kitty", 12), persona_of("firefox", 12), persona_of("discord", 12)], [4, 2, 3]);
        let met: std::collections::HashSet<_> = (0..400).map(|i| persona_of(&format!("app{i}"), 12)).collect();
        assert_eq!(met.len(), 12);
    }

    #[test]
    fn the_first_comes_from_the_right_and_the_next_out_of_nothing() {
        let l = look(Arrival::Opening, 0.0);
        assert_eq!((l.right, l.alpha, l.words), (300.0, 1.0, 0.0));
        let l = look(Arrival::Change, 0.0);
        assert_eq!((l.right, l.alpha, l.words), (0.0, 0.0, 0.0));
        // Footage: ten frames after the change its words are ahead of it.
        let l = look(Arrival::Change, 6.0 / 60.0);
        assert!(l.words > l.alpha && l.alpha > 0.3, "{l:?}");
        for a in [Arrival::Opening, Arrival::Change] {
            assert_eq!(look(a, ARRIVED.as_secs_f32()), THERE);
        }
    }

    fn page() -> CampState {
        let window = |id, ws, app: &str| NiriWindow { id, title: "t".into(), app_id: app.into(), workspace_id: Some(ws), is_focused: false, place: None, size: (1, 1), pid: None };
        let floor = |id, front| NiriWorkspace { id, idx: id as u8, name: None, output: None, is_active: false, is_focused: false, window_count: 0, front };
        let s = PersonaSnapshot { windows: vec![window(1, 1, "kitty"), window(2, 1, "firefox")], workspaces: vec![floor(1, Some(2)), floor(2, None)] };
        CampState::new(CampScreenKind::Persona, CampSnapshot::Persona(s))
    }

    #[test]
    fn a_window_stands_for_its_program_and_a_workspace_for_the_one_in_front() {
        let mut st = page();
        assert_eq!(program_of(&st), Some("kitty"));
        st.apply(CampEvent::SelectTab(1));
        assert_eq!(program_of(&st), None, "the row that shows all");
        st.apply(CampEvent::Down);
        assert_eq!(program_of(&st), Some("firefox"));
        st.apply(CampEvent::Down);
        assert_eq!(program_of(&st), None, "an empty workspace");
    }

    #[test]
    fn without_the_folder_makoto_stays() {
        let mut g = Guests::new(None);
        assert_eq!(g.turn(true, Some("kitty"), Instant::now()), Turn::Same);
        assert!(!g.takes_the_stage() && !g.is_waiting());
    }

    #[test]
    fn a_folder_that_lost_a_file_leaves_makoto_there() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("soul.json"), r#"{"version":2,"personas":[{"id":7,"arcana":1,"fov":45,"place":[1,2,3],"turn":[0,0,0],"light":{"direction":[0,0,1],"light":[1,1,1],"shadow":[0,0,0],"high":[0,0,0],"rim":[0,0,0],"high_bias":0}}]}"#).unwrap();
        let mut g = Guests::new(Some(Arc::new(Soul::open(d.path()).unwrap())));
        g.turn(true, Some("kitty"), Instant::now());
        while g.is_waiting() {
            std::thread::sleep(Duration::from_millis(2));
            g.turn(true, Some("kitty"), Instant::now());
        }
        assert!(!g.takes_the_stage() && g.assets().is_none());
    }

    #[test]
    fn whoever_is_passed_by_never_appears() {
        let Some(soul) = here() else { return };
        let soul = Arc::new(soul);
        let other = (0..99).map(|i| format!("app{i}")).find(|a| soul.who(a) != soul.who("kitty")).unwrap();
        let mut g = Guests::new(Some(Arc::clone(&soul)));
        let wait = |g: &mut Guests, app: &str| {
            for _ in 0..2000 {
                if g.turn(true, Some(app), Instant::now()) == Turn::Other && g.shown.is_some() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            panic!("nobody came");
        };
        g.turn(true, Some("kitty"), Instant::now());
        wait(&mut g, &other);
        let s = g.shown.as_ref().unwrap();
        assert_eq!((s.who, s.arrival), (soul.who(&other), Arrival::Opening));
        assert_eq!(g.turn(true, Some("kitty"), Instant::now()), Turn::Other, "the old one goes at once");
        assert!(g.assets().is_none() && g.takes_the_stage());
        wait(&mut g, "kitty");
        assert_eq!(g.shown.as_ref().unwrap().arrival, Arrival::Change);
        assert_eq!(g.turn(false, None, Instant::now()), Turn::Other);
        wait(&mut g, "kitty");
        assert_eq!(g.shown.as_ref().unwrap().arrival, Arrival::Opening, "the page was opened again");
    }

    #[test]
    fn every_persona_of_the_folder_can_be_read() {
        let Some(soul) = here() else { return };
        soul.card().unwrap();
        for i in 0..soul.rows.len() {
            let p = soul.load(i).unwrap();
            assert!(p.idle.duration > 0.5 && p.words.width == 1024, "{i}");
        }
    }
}
