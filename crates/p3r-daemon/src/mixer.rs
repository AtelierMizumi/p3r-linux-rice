//! Sound beside the drawing loop. Asking PipeWire takes several frames, so volumes, mute and the devices in use are set
//! and read on a thread of their own. The page shows at once what was asked for (`CampState::expect_sound`) and what the
//! programs say once nothing more is on its way.
use p3r_actions::camp::{read_sound, set_default_mic, set_default_sink, set_sink_volume, toggle_sink_mute, Sound};
use p3r_actions::runner::{ActionError, CmdRunner, OsRunner};
use p3r_actions::settings::{set_volume, toggle_mute};
use p3r_ui::CampCommand;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

/// A held arrow key has its volumes read back once, not at every step.
const SETTLES: Duration = Duration::from_millis(120);

/// What came of the commands up to number `of`.
struct Heard {
    of: u64,
    result: Result<(), String>,
    /// `None` after a failure that more commands followed.
    sound: Option<Sound>,
}

pub struct Mixer {
    tx: Sender<(u64, CampCommand)>,
    rx: Receiver<Heard>,
    asked: u64,
    heard: u64,
}

fn is_sound(cmd: &CampCommand) -> bool {
    use CampCommand::*;
    matches!(cmd, SetVolume(_) | SetSinkVolume { .. } | ToggleMute | ToggleSinkMute(_) | SetDefaultSink(_) | SetDefaultMic(_))
}

/// Of volumes that follow each other for one device only the last is worth setting.
fn squeeze(all: Vec<CampCommand>) -> Vec<CampCommand> {
    use CampCommand::*;
    let mut out: Vec<CampCommand> = Vec::new();
    for c in all {
        match (out.last(), &c) {
            (Some(SetVolume(_)), SetVolume(_)) => {
                out.pop();
            }
            (Some(SetSinkVolume { id: a, .. }), SetSinkVolume { id: b, .. }) if a == b => {
                out.pop();
            }
            _ => {}
        }
        out.push(c);
    }
    out
}

fn carry_out(cmd: &CampCommand, runner: &dyn CmdRunner) -> Result<(), ActionError> {
    match cmd {
        CampCommand::SetVolume(pct) => set_volume(*pct, runner),
        CampCommand::SetSinkVolume { id, pct } => set_sink_volume(*id, *pct, runner),
        CampCommand::ToggleMute => toggle_mute(runner),
        CampCommand::ToggleSinkMute(id) => toggle_sink_mute(*id, runner),
        CampCommand::SetDefaultSink(id) => set_default_sink(*id, runner),
        CampCommand::SetDefaultMic(id) => set_default_mic(*id, runner),
        _ => Ok(()),
    }
}

fn work(asked: Receiver<(u64, CampCommand)>, tell: Sender<Heard>, runner: &dyn CmdRunner) {
    while let Ok(first) = asked.recv() {
        let mut next = Some(first);
        let (mut of, mut result) = (0, Ok(()));
        while let Some(first) = next {
            let all: Vec<_> = std::iter::once(first).chain(asked.try_iter()).collect();
            of = all.last().map_or(of, |a| a.0);
            for c in squeeze(all.into_iter().map(|a| a.1).collect()) {
                if let Err(e) = carry_out(&c, runner) {
                    result = Err(e.to_string());
                }
            }
            next = asked.recv_timeout(SETTLES).ok();
            if next.is_some() && result.is_err() && tell.send(Heard { of, result: std::mem::replace(&mut result, Ok(())), sound: None }).is_err() {
                return;
            }
        }
        if tell.send(Heard { of, result, sound: Some(read_sound(runner)) }).is_err() {
            return;
        }
    }
}

impl Mixer {
    pub fn start() -> Self {
        Self::with(OsRunner)
    }

    fn with(runner: impl CmdRunner + Send + 'static) -> Self {
        let (tx, asked) = channel();
        let (tell, rx) = channel();
        std::thread::spawn(move || work(asked, tell, &runner));
        Self { tx, rx, asked: 0, heard: 0 }
    }

    /// Takes a command about sound; false when it is about something else.
    pub fn take(&mut self, cmd: &CampCommand) -> bool {
        if !is_sound(cmd) {
            return false;
        }
        self.asked += 1;
        let _ = self.tx.send((self.asked, cmd.clone()));
        true
    }

    pub fn is_waiting(&self) -> bool {
        self.heard < self.asked
    }

    /// How the last commands went, and the sound as it is now unless something newer has been asked for since.
    pub fn poll(&mut self) -> Option<(Result<(), String>, Option<Sound>)> {
        let h = self.rx.try_recv().ok()?;
        self.heard = h.of;
        let newest = h.of == self.asked;
        Some((h.result, h.sound.filter(|_| newest)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p3r_actions::runner::CmdOutput;
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    /// One output that takes its time and writes down what it was told to do.
    #[derive(Clone)]
    struct Slow(Arc<Mutex<(u8, Vec<String>)>>, bool);

    impl CmdRunner for Slow {
        fn run(&self, program: &str, args: &[&str]) -> Result<CmdOutput, ActionError> {
            std::thread::sleep(Duration::from_millis(20));
            let mut s = self.0.lock().unwrap();
            let stdout = match (program, args) {
                ("wpctl", ["set-volume", _, to]) => {
                    s.1.push((*to).into());
                    if self.1 {
                        return Err(ActionError::Unavailable("no sound".into()));
                    }
                    s.0 = to.trim_end_matches('%').parse().unwrap();
                    String::new()
                }
                ("wpctl", ["get-volume", _]) => format!("Volume: {:.2}\n", f32::from(s.0) / 100.0),
                _ => return Err(ActionError::Unavailable("none".into())),
            };
            Ok(CmdOutput { status: Some(0), stdout, stderr: String::new() })
        }
    }

    fn all_heard(m: &mut Mixer) -> Vec<(Result<(), String>, Option<Sound>)> {
        let (mut out, end) = (Vec::new(), Instant::now() + Duration::from_secs(5));
        while m.is_waiting() {
            assert!(Instant::now() < end, "no answer");
            out.extend(m.poll());
            std::thread::sleep(Duration::from_millis(2));
        }
        out
    }

    #[test]
    fn a_held_key_ends_at_the_last_volume_and_is_read_back_once() {
        let seen = Arc::new(Mutex::new((50, Vec::new())));
        let mut m = Mixer::with(Slow(Arc::clone(&seen), false));
        let began = Instant::now();
        (11..=18).for_each(|n| assert!(m.take(&CampCommand::SetVolume(n * 5))));
        assert!(began.elapsed() < Duration::from_millis(15), "asking must not wait");
        let heard = all_heard(&mut m);
        let volumes: Vec<u8> = heard.iter().filter_map(|h| h.1.as_ref()).map(|s| s.audio.as_ref().unwrap().volume_pct).collect();
        assert_eq!(volumes, [90]);
        let told = seen.lock().unwrap().1.clone();
        assert!(told.len() < 8 && told.last().unwrap() == "90%", "{told:?}");
    }

    #[test]
    fn a_volume_that_cannot_be_set_is_told_and_the_real_one_comes_back() {
        let mut m = Mixer::with(Slow(Arc::new(Mutex::new((50, Vec::new()))), true));
        m.take(&CampCommand::SetVolume(55));
        let heard = all_heard(&mut m);
        assert_eq!(heard.len(), 1);
        assert!(heard[0].0.is_err());
        assert_eq!(heard[0].1.as_ref().unwrap().audio.as_ref().unwrap().volume_pct, 50);
    }

    #[test]
    fn only_volumes_of_one_device_in_a_row_are_squeezed() {
        use CampCommand::*;
        let of = |id, pct| SetSinkVolume { id, pct };
        let all = vec![SetVolume(5), SetVolume(10), of(1, 5), of(1, 10), of(2, 5), ToggleMute, ToggleMute, of(2, 10)];
        assert_eq!(squeeze(all), [SetVolume(10), of(1, 10), of(2, 5), ToggleMute, ToggleMute, of(2, 10)]);
    }

    #[test]
    fn other_commands_are_left_alone() {
        let mut m = Mixer::with(Slow(Arc::new(Mutex::new((50, Vec::new()))), false));
        assert!(!m.take(&CampCommand::SetBrightness(5)) && !m.is_waiting());
    }
}
