//! Displays beside the drawing loop: brightness and night light are sent on a thread of their own, and a new mode that
//! is being tried goes back by itself unless its owner says that the picture is good.
use p3r_actions::displays::{show_night, Displays, Mode};
use p3r_actions::runner::{CmdRunner, OsRunner};
use p3r_actions::settings::set_brightness;
use p3r_ui::CampCommand;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

/// How long a new mode is shown without an answer. A monitor that changes its mode may stay dark for five of them.
const TRIAL: Duration = Duration::from_secs(15);
/// A held arrow key restarts the night light once, not at every step.
const NIGHT_SETTLES: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chore {
    /// Send the wanted brightness.
    Lights,
    Night,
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
}

fn work(path: PathBuf, chores: Receiver<Chore>, done: Sender<Result<(), String>>) {
    while let Ok(first) = chores.recv() {
        let mut all = vec![first];
        if first == Chore::Night {
            while let Ok(c) = chores.recv_timeout(NIGHT_SETTLES) {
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
            keep(show_night(d.night()));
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
        let p = path.clone();
        std::thread::spawn(move || work(p, chores, done));
        Self { path, tx, rx, pending: 0, trial: None }
    }

    pub fn ask(&mut self, chore: Chore) {
        if self.tx.send(chore).is_ok() {
            self.pending += 1;
        }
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
