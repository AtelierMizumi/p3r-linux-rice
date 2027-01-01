//! How loud what is playing is, band by band, for the preview of Config, Sound. Hears what the speakers get, never the
//! microphone, only while that group is open, and keeps nothing.
use p3r_actions::runner::strip_daemon_env;
use p3r_ui::BARS;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

const RATE: usize = 48_000;
/// A power of two: 43 ms, long enough to tell the lowest bands apart.
const WINDOW: usize = 2048;
/// Lowest and highest note shown, in Hz.
const NOTES: [f32; 2] = [50.0, 12_000.0];
/// What is quieter than this, in decibels, leaves its bar empty.
const FLOOR: f32 = -62.0;

/// `stream.capture.sink` makes the default output the source; without it the microphone would be recorded.
const ARGS: [&str; 11] = ["-P", "{ stream.capture.sink = true, node.name = p3r-equalizer }", "--rate", "48000", "--channels", "1", "--format", "f32", "--latency", "20ms", "--raw"];

pub struct Listener {
    child: Child,
    heard: Arc<Mutex<[f32; BARS]>>,
}

impl Listener {
    pub fn start() -> Result<Self, String> {
        let mut cmd = Command::new("pw-record");
        cmd.args(ARGS).arg("-");
        Self::from(cmd)
    }

    fn from(mut cmd: Command) -> Result<Self, String> {
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        strip_daemon_env(&mut cmd);
        let mut child = cmd.spawn().map_err(|e| format!("{:?}: {e}", cmd.get_program()))?;
        let heard = Arc::new(Mutex::new([0.0; BARS]));
        let (out, into) = (child.stdout.take(), Arc::clone(&heard));
        std::thread::spawn(move || {
            let Some(mut out) = out else { return };
            let mut bytes = [0u8; WINDOW / 2 * 4];
            let mut wave = vec![0.0f32; WINDOW];
            // Ends when the program does.
            while out.read_exact(&mut bytes).is_ok() {
                wave.copy_within(WINDOW / 2.., 0);
                for (w, b) in wave[WINDOW / 2..].iter_mut().zip(bytes.chunks_exact(4)) {
                    *w = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                }
                let now = bands(&wave);
                let mut kept = into.lock().unwrap_or_else(|e| e.into_inner());
                // Up at once, down slowly, as such bars do.
                for (k, n) in kept.iter_mut().zip(now) {
                    *k = n.max(*k - 0.045);
                }
            }
            *into.lock().unwrap_or_else(|e| e.into_inner()) = [0.0; BARS];
        });
        Ok(Self { child, heard })
    }

    pub fn heard(&self) -> [f32; BARS] {
        *self.heard.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// How loud each band of `wave` is, 0 to 1.
fn bands(wave: &[f32]) -> [f32; BARS] {
    let n = wave.len();
    let hann = |i: usize| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos();
    let mut re: Vec<f32> = wave.iter().enumerate().map(|(i, w)| if w.is_finite() { w * hann(i) } else { 0.0 }).collect();
    let mut im = vec![0.0; n];
    fourier(&mut re, &mut im);
    let edge = |b: usize| NOTES[0] * (NOTES[1] / NOTES[0]).powf(b as f32 / BARS as f32) * n as f32 / RATE as f32;
    std::array::from_fn(|b| {
        let from = edge(b).round() as usize;
        let to = (edge(b + 1).round() as usize).clamp(from + 1, n / 2);
        // 1 for a full sine wave.
        let loud = (from..to).map(|k| re[k].hypot(im[k])).fold(0.0, f32::max) * 4.0 / n as f32;
        (1.0 - 20.0 * loud.max(1e-9).log10() / FLOOR).clamp(0.0, 1.0)
    })
}

/// In place; the length is a power of two.
fn fourier(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut half = 1;
    while half < n {
        for k in 0..half {
            let (s, c) = (-std::f32::consts::PI * k as f32 / half as f32).sin_cos();
            for a in (k..n).step_by(half * 2) {
                let b = a + half;
                let (x, y) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                (re[a], im[a]) = (re[a] + x, im[a] + y);
            }
        }
        half *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn sine(hz: f32, level: f32) -> Vec<f32> {
        (0..WINDOW).map(|i| level * (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin()).collect()
    }

    #[test]
    fn the_speakers_are_heard_and_never_the_microphone() {
        assert!(ARGS.windows(2).any(|w| w[0] == "-P" && w[1].contains("stream.capture.sink = true")));
        assert!(!ARGS.iter().any(|a| a.contains("target")), "it follows the output in use");
    }

    #[test]
    fn a_note_lifts_its_own_bar_and_louder_is_higher() {
        assert_eq!(bands(&[0.0; WINDOW]), [0.0; BARS]);
        let top = |b: [f32; BARS]| b.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|(i, v)| (i, *v)).unwrap();
        let mut last = None;
        for hz in [100.0, 400.0, 1600.0, 6400.0] {
            let (i, v) = top(bands(&sine(hz, 0.9)));
            let want = (hz / NOTES[0]).ln() / (NOTES[1] / NOTES[0]).ln() * BARS as f32;
            assert!((i as f32 + 0.5 - want).abs() <= 1.1, "{hz} Hz in band {i}, not {want}");
            assert!(v > 0.9 && last.is_none_or(|l| i > l));
            last = Some(i);
        }
        assert!(top(bands(&sine(400.0, 0.05))).1 < top(bands(&sine(400.0, 0.5))).1);
        assert!(bands(&[f32::NAN; WINDOW]).iter().all(|v| *v == 0.0));
    }

    #[test]
    fn it_hears_while_it_is_kept_and_its_program_ends_with_it() {
        // An endless square wave of 3 kHz: eight samples up, eight down.
        let wave = [r"\000\000\200\077".repeat(8), r"\000\000\200\277".repeat(8)].concat();
        let mut cmd = Command::new("sh");
        cmd.args(["-c", &format!("while :; do printf '{wave}'; done")]);
        let l = Listener::from(cmd).unwrap();
        let pid = l.child.id();
        let end = Instant::now() + Duration::from_secs(20);
        while l.heard() == [0.0; BARS] && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_ne!(l.heard(), [0.0; BARS]);
        drop(l);
        assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists(), "still recording");
        assert!(Listener::from(Command::new("/nonexistent/pw-record")).is_err());
    }
}
