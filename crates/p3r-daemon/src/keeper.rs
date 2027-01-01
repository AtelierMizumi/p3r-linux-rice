//! Displays beside the drawing loop: brightness and night light are sent on a thread of their own, and a new mode that
//! is being tried goes back by itself unless its owner says that the picture is good.
use p3r_actions::displays::{minute_now, show_night, Displays, Mode, Night};
use p3r_actions::prefs::{load_prefs, save_prefs, tell_niri, Prefs};
use p3r_actions::runner::{CmdRunner, OsRunner};
use p3r_actions::settings::set_brightness;
use p3r_ui::CampCommand;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a new mode is shown without an answer. A monitor that changes its mode may stay dark for five of them.
const TRIAL: Duration = Duration::from_secs(15);
/// A held arrow key restarts the night light once and has niri read its file once, not at every step.
const SETTLES: Duration = Duration::from_millis(250);

/// How often the hours of the night light are looked at.
const MINUTE: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chore {
    /// Send the wanted brightness.
    Lights,
    Night,
    /// Touchpad, mouse and keyboard were changed: niri is to read them.
    Input,
    /// A screen was connected: give it the mode kept for it and ask for its brightness.
    Look,
}

struct Trial {
    name: String,
    id: String,
    was: (Option<Mode>, u32),
    new: (Option<Mode>, u32),
    until: Instant,
}

pub struct Keeper {
    path: PathBuf,
    tx: Sender<Chore>,
    rx: Receiver<Result<(), String>>,
    pending: usize,
    trial: Option<Trial>,
    /// How many kelvin the screens are warmed to, 0 when they are not.
    warm: Arc<AtomicU32>,
}

/// Tells niri what was chosen. What it does not take goes back to what it took before, `good`.
fn tell_input(settings: &Path, good: &mut Prefs, runner: &dyn CmdRunner) -> Result<(), String> {
    let now = load_prefs(settings);
    let told = tell_niri(settings, runner);
    if told.is_ok() {
        *good = now;
    } else {
        // How long to wait before locking is kept beside them and is no business of niri's.
        save_prefs(settings, &Prefs { screens_off: now.screens_off, lock: now.lock, ..good.clone() })?;
    }
    told
}

/// Whether the light has to be warm now.
fn is_warm(night: Night, runner: &dyn CmdRunner) -> bool {
    night.on && (night.from == night.until || minute_now(runner).is_none_or(|m| night.warm_at(m)))
}

fn work(path: PathBuf, chores: Receiver<Chore>, done: Sender<Result<(), String>>, warm: Arc<AtomicU32>) {
    let settings = path.with_file_name("settings.json");
    let mut good = load_prefs(&settings);
    let mut night = Night::default();
    loop {
        // The hours are kept here: wlsunset cannot begin after midnight, and knows no light that ends before it began.
        let first = if night.on && night.from != night.until {
            match chores.recv_timeout(MINUTE) {
                Ok(c) => c,
                Err(RecvTimeoutError::Timeout) => {
                    let to = is_warm(night, &OsRunner);
                    if to != (warm.load(Ordering::Relaxed) != 0) {
                        match show_night(Night { on: to, ..night }) {
                            Ok(()) => warm.store(if to { night.kelvin } else { 0 }, Ordering::Relaxed),
                            Err(e) => eprintln!("p3r-daemon: {e}"),
                        }
                    }
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        } else {
            match chores.recv() {
                Ok(c) => c,
                Err(_) => return,
            }
        };
        let mut all = vec![first];
        if matches!(first, Chore::Night | Chore::Input) {
            while let Ok(c) = chores.recv_timeout(SETTLES) {
                all.push(c);
            }
        }
        all.extend(chores.try_iter());
        let d = Displays::new(path.clone(), &OsRunner);
        let mut result = Ok(());
        let mut keep = |r: Result<(), String>| {
            if r.is_err() {
                result = r;
            }
        };
        if all.contains(&Chore::Look) {
            keep(d.restore());
            keep(d.probe());
        }
        if all.contains(&Chore::Lights) {
            keep(d.send_lights());
        }
        if all.contains(&Chore::Night) {
            night = d.night();
            let to = is_warm(night, &OsRunner);
            let shown = show_night(Night { on: to, ..night });
            warm.store(if to && shown.is_ok() { night.kelvin } else { 0 }, Ordering::Relaxed);
            keep(shown);
        }
        if all.contains(&Chore::Input) {
            keep(tell_input(&settings, &mut good, &OsRunner));
        }
        // One answer for each question, so that the loop knows when none is left.
        for _ in 1..all.len() {
            let _ = done.send(Ok(()));
        }
        if done.send(result).is_err() {
            return;
        }
    }
}

impl Keeper {
    pub fn start(path: PathBuf) -> Self {
        let (tx, chores) = channel();
        let (done, rx) = channel();
        let warm = Arc::new(AtomicU32::new(0));
        let (p, w) = (path.clone(), Arc::clone(&warm));
        std::thread::spawn(move || work(p, chores, done, w));
        Self { path, tx, rx, pending: 0, trial: None, warm }
    }

    pub fn ask(&mut self, chore: Chore) {
        if self.tx.send(chore).is_ok() {
            self.pending += 1;
        }
    }

    /// To how many kelvin the night light warms the screens right now. While a new light is on its way it is the old one.
    pub fn warmed(&self) -> Option<i32> {
        Some(self.warm.load(Ordering::Relaxed) as i32).filter(|k| *k > 0)
    }

    pub fn is_waiting(&self) -> bool {
        self.pending > 0
    }

    pub fn poll(&mut self) -> Option<Result<(), String>> {
        let r = self.rx.try_recv().ok()?;
        self.pending = self.pending.saturating_sub(1);
        Some(r)
    }

    /// Carries out a command about screens; `None` for any other. Nothing in here waits for a monitor.
    pub fn run(&mut self, cmd: &CampCommand, runner: &dyn CmdRunner, now: Instant) -> Option<Result<(), String>> {
        let d = Displays::new(self.path.clone(), runner);
        Some(match cmd {
            CampCommand::SetBrightness(pct) => match d.want_overall(|_| *pct) {
                Ok(Some(_)) => {
                    self.ask(Chore::Lights);
                    Ok(())
                }
                // No screen of ours can be dimmed; there may still be a backlight.
                Ok(None) => set_brightness(*pct, runner).map_err(|e| e.to_string()),
                Err(e) => Err(e),
            },
            CampCommand::SetScreenBrightness { id, pct } => d.want_one(id, *pct).map(|()| self.ask(Chore::Lights)),
            CampCommand::SetNight(night) => d.keep_night(*night).map(|()| self.ask(Chore::Night)),
            CampCommand::TryScreen { name, id, mode, scale } => {
                let was = match d.screens().map(|s| s.into_iter().find(|s| s.name == *name)) {
                    Ok(Some(s)) => (s.mode, s.scale),
                    Ok(None) => return Some(Err(format!("{name} is no longer connected"))),
                    Err(e) => return Some(Err(e.to_string())),
                };
                self.trial = Some(Trial { name: name.clone(), id: id.clone(), was, new: (*mode, *scale), until: now + TRIAL });
                let shown = d.show_as(name, *mode, *scale);
                if shown.is_err() {
                    let _ = self.take_back(runner);
                }
                shown
            }
            CampCommand::KeepScreen => match self.trial.take() {
                Some(t) => d.keep_mode(&t.id, t.new.0, t.new.1),
                None => Ok(()),
            },
            CampCommand::TakeBackScreen => self.take_back(runner),
            _ => return None,
        })
    }

    /// Also when the menu goes away: a mode nobody confirmed does not stay.
    pub fn take_back(&mut self, runner: &dyn CmdRunner) -> Result<(), String> {
        match self.trial.take() {
            Some(t) => Displays::new(self.path.clone(), runner).show_as(&t.name, t.was.0, t.was.1),
            None => Ok(()),
        }
    }

    /// Whole seconds left to answer, `Some(0)` when the time is up.
    pub fn seconds_left(&self, now: Instant) -> Option<u8> {
        self.trial.as_ref().map(|t| t.until.saturating_duration_since(now).as_secs_f32().ceil() as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3r_actions::runner::{ActionError, CmdOutput};
    use std::sync::Mutex;

    /// One monitor with two rates that shows what it is told.
    struct Desk(Mutex<usize>);

    impl CmdRunner for Desk {
        fn run(&self, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError> {
            let stdout = match (program, args) {
                ("niri", ["msg", "--json", "outputs"]) => format!(
                    r#"{{"HDMI-A-1":{{"make":"A","model":"B","serial":"C","current_mode":{},"modes":[{{"width":1920,"height":1080,"refresh_rate":60000}},{{"width":1920,"height":1080,"refresh_rate":119982}}],"logical":{{"x":0,"y":0,"width":1920,"height":1080,"scale":1.0}}}}}}"#,
                    self.0.lock().unwrap()
                ),
                ("niri", ["msg", "output", "HDMI-A-1", "mode", m]) => {
                    *self.0.lock().unwrap() = ["1920x1080@60.000", "1920x1080@119.982"].iter().position(|x| x == m).unwrap();
                    String::new()
                }
                _ => return Err(ActionError::Spawn { program: program.into(), message: "none".into() }),
            };
            Ok(CmdOutput { status: Some(0), stdout, stderr: String::new() })
        }
    }

    /// A niri that refuses what Config writes, and a clock at 23:30.
    struct Late(bool);

    impl CmdRunner for Late {
        fn run(&self, program: &str, _: &[&str]) -> Result<CmdOutput, ActionError> {
            match program {
                "niri" if self.0 => Err(ActionError::Unavailable("bad".into())),
                "date" => Ok(CmdOutput { status: Some(0), stdout: "23:30\n".into(), stderr: String::new() }),
                _ => Ok(CmdOutput { status: Some(0), stdout: String::new(), stderr: String::new() }),
            }
        }
    }

    #[test]
    fn what_niri_refuses_goes_back_but_the_time_until_the_lock_stays() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("settings.json");
        let mut good = load_prefs(&path);
        save_prefs(&path, &Prefs { tap: false, ..good.clone() }).unwrap();
        tell_input(&path, &mut good, &Late(false)).unwrap();
        assert!(!good.tap, "taken");
        save_prefs(&path, &Prefs { left_handed: true, lock: 10, ..good.clone() }).unwrap();
        assert!(tell_input(&path, &mut good, &Late(true)).is_err());
        let kept = load_prefs(&path);
        assert_eq!((kept.tap, kept.left_handed, kept.lock), (false, false, 10));
    }

    #[test]
    fn the_light_is_warm_only_in_its_hours_and_only_when_switched_on() {
        let night = |on, from: u32, until: u32| Night { on, from: from * 60, until: until * 60, ..Default::default() };
        assert!(is_warm(night(true, 22, 6), &Late(false)), "over midnight");
        assert!(!is_warm(night(true, 0, 6), &Late(false)), "begins after midnight");
        assert!(is_warm(night(true, 5, 5), &Late(false)), "all day");
        assert!(!is_warm(night(false, 22, 6), &Late(false)));
    }

    fn try_fast(k: &mut Keeper, desk: &Desk, now: Instant) {
        let mode = Mode::parse("1920x1080@119.982");
        k.run(&CampCommand::TryScreen { name: "HDMI-A-1".into(), id: "A|B|C".into(), mode, scale: 100 }, desk, now).unwrap().unwrap();
        assert_eq!(*desk.0.lock().unwrap(), 1);
    }

    #[test]
    fn a_mode_without_an_answer_goes_back_and_is_not_kept() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("displays.json");
        let (mut k, desk, t0) = (Keeper::start(path.clone()), Desk(Mutex::new(0)), Instant::now());
        assert_eq!(k.seconds_left(t0), None);
        try_fast(&mut k, &desk, t0);
        assert_eq!(k.seconds_left(t0), Some(15));
        assert_eq!(k.seconds_left(t0 + Duration::from_millis(14_900)), Some(1));
        assert_eq!(k.seconds_left(t0 + Duration::from_secs(20)), Some(0));
        k.take_back(&desk).unwrap();
        assert_eq!((*desk.0.lock().unwrap(), k.seconds_left(t0)), (0, None));
        Displays::new(path, &desk).restore().unwrap();
        assert_eq!(*desk.0.lock().unwrap(), 0);
    }

    #[test]
    fn a_mode_that_was_answered_for_is_kept() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("displays.json");
        let (mut k, desk, t0) = (Keeper::start(path.clone()), Desk(Mutex::new(0)), Instant::now());
        try_fast(&mut k, &desk, t0);
        k.run(&CampCommand::KeepScreen, &desk, t0).unwrap().unwrap();
        k.take_back(&desk).unwrap();
        assert_eq!(*desk.0.lock().unwrap(), 1, "closing the menu afterwards changes nothing");
        *desk.0.lock().unwrap() = 0;
        Displays::new(path, &desk).restore().unwrap();
        assert_eq!(*desk.0.lock().unwrap(), 1);
    }
}
