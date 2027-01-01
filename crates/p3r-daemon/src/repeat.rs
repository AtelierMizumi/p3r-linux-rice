//! Pure deterministic keyboard repeat state machine driven by `wl_keyboard::RepeatInfo`.
use crate::input::{KeyMods, KeyPress};
use std::time::{Duration, Instant};

/// Upper bound on repeats emitted in a single `poll_due` call if the process stalled.
const MAX_CATCHUP_REPEATS: usize = 4;

/// Compositor keyboard repeat rate (`wl_keyboard::Event::RepeatInfo`).
/// Falls back to `400 ms` delay and `25 Hz` rate when no `RepeatInfo` has been received yet
/// (recorded in `data/unknown.json`; upstream niri defaults to `600 ms` / `25 Hz` and overrides this at runtime).
/// Any `rate_hz <= 0` disables key repeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RepeatRate {
    pub delay_ms: u32,
    pub rate_hz: i32,
}

impl Default for RepeatRate {
    fn default() -> Self {
        Self {
            delay_ms: 400,
            rate_hz: 25,
        }
    }
}

#[derive(Debug, Clone)]
struct HeldKey {
    raw_code: u32,
    press: KeyPress,
    mods: KeyMods,
    next_deadline: Instant,
}

/// Deterministic key-repeat state machine without background timers or threads.
#[derive(Debug, Clone)]
pub struct KeyRepeat {
    rate: RepeatRate,
    held: Option<HeldKey>,
}

impl Default for KeyRepeat {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyRepeat {
    pub fn new() -> Self {
        Self {
            rate: RepeatRate::default(),
            held: None,
        }
    }

    pub fn rate(&self) -> RepeatRate {
        self.rate
    }

    pub fn set_rate(&mut self, rate_hz: i32, delay_ms: u32) {
        self.rate = RepeatRate { delay_ms, rate_hz };
        if rate_hz <= 0 {
            self.held = None;
        }
    }

    pub fn key_down(&mut self, raw_code: u32, press: KeyPress, mods: KeyMods, now: Instant) {
        if self.rate.rate_hz <= 0 {
            self.held = None;
            return;
        }
        self.held = Some(HeldKey {
            raw_code,
            press,
            mods,
            next_deadline: now + Duration::from_millis(self.rate.delay_ms as u64),
        });
    }

    pub fn key_up(&mut self, raw_code: u32) {
        if self.held.as_ref().is_some_and(|h| h.raw_code == raw_code) {
            self.held = None;
        }
    }

    pub fn clear(&mut self) {
        self.held = None;
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        if self.rate.rate_hz <= 0 {
            return None;
        }
        self.held.as_ref().map(|h| h.next_deadline)
    }

    fn interval(&self) -> Option<Duration> {
        if self.rate.rate_hz <= 0 {
            return None;
        }
        let ns = (1_000_000_000u64 / (self.rate.rate_hz as u64)).max(1);
        Some(Duration::from_nanos(ns))
    }

    pub fn poll_due(&mut self, now: Instant) -> Vec<(KeyPress, KeyMods)> {
        let Some(interval) = self.interval() else {
            self.held = None;
            return Vec::new();
        };
        let Some(held) = self.held.as_mut() else {
            return Vec::new();
        };

        let mut out = Vec::new();
        while now >= held.next_deadline && out.len() < MAX_CATCHUP_REPEATS {
            out.push((held.press.clone(), held.mods));
            held.next_deadline += interval;
        }
        if now >= held.next_deadline {
            let behind_ns = now.saturating_duration_since(held.next_deadline).as_nanos();
            let step_ns = interval.as_nanos().max(1);
            let skip = (behind_ns / step_ns) + 1;
            let jump_ns = skip.saturating_mul(step_ns);
            let jump = if jump_ns <= u64::MAX as u128 {
                Duration::from_nanos(jump_ns as u64)
            } else {
                now.saturating_duration_since(held.next_deadline) + interval
            };
            held.next_deadline += jump;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kp(keysym: u32, text: Option<&str>) -> KeyPress {
        KeyPress {
            keysym,
            text: text.map(str::to_string),
        }
    }

    #[test]
    fn repeats_after_delay_at_configured_rate_and_stops_on_release_or_focus_loss() {
        let mut r = KeyRepeat::new();
        assert_eq!(r.rate(), RepeatRate { delay_ms: 400, rate_hz: 25 });
        r.set_rate(20, 300); // 50 ms period after 300 ms delay
        let t0 = Instant::now();
        let down = kp(0xff54, None);
        let mods = KeyMods { shift: true, ctrl: false, alt: false, logo: false };

        r.key_down(108, down.clone(), mods, t0);
        assert_eq!(r.next_deadline(), Some(t0 + Duration::from_millis(300)));
        assert!(r.poll_due(t0 + Duration::from_millis(299)).is_empty());

        let first = r.poll_due(t0 + Duration::from_millis(300));
        assert_eq!(first, vec![(down.clone(), mods)]);
        assert_eq!(r.next_deadline(), Some(t0 + Duration::from_millis(350)));

        // Polling slightly late (355 ms) must not drift the next deadline (400 ms, not 405 ms).
        let second = r.poll_due(t0 + Duration::from_millis(355));
        assert_eq!(second, vec![(down.clone(), mods)]);
        assert_eq!(r.next_deadline(), Some(t0 + Duration::from_millis(400)));

        // Polling across two intervals (450 ms) yields two repeats and keeps exact grid.
        let batch = r.poll_due(t0 + Duration::from_millis(450));
        assert_eq!(batch, vec![(down.clone(), mods), (down.clone(), mods)]);
        assert_eq!(r.next_deadline(), Some(t0 + Duration::from_millis(500)));

        // Releasing a different key does not stop the held key.
        r.key_up(999);
        assert_eq!(r.next_deadline(), Some(t0 + Duration::from_millis(500)));

        // Releasing the held key stops repeat immediately.
        r.key_up(108);
        assert_eq!(r.next_deadline(), None);
        assert!(r.poll_due(t0 + Duration::from_millis(600)).is_empty());

        // Focus loss / hide clears any held repeating key.
        r.key_down(108, down, mods, t0 + Duration::from_millis(700));
        assert!(r.next_deadline().is_some());
        r.clear();
        assert_eq!(r.next_deadline(), None);
        assert!(r.poll_due(t0 + Duration::from_millis(1200)).is_empty());
    }

    #[test]
    fn rate_zero_disables_repeat() {
        let mut r = KeyRepeat::new();
        r.set_rate(0, 300);
        let t0 = Instant::now();
        r.key_down(108, kp(0xff54, None), KeyMods::default(), t0);
        assert_eq!(r.next_deadline(), None);
        assert!(r.poll_due(t0 + Duration::from_secs(5)).is_empty());

        // Switching to rate <= 0 while a key is already held also stops repeat.
        r.set_rate(25, 200);
        r.key_down(108, kp(0xff54, None), KeyMods::default(), t0);
        assert!(r.next_deadline().is_some());
        r.set_rate(-1, 200);
        assert_eq!(r.next_deadline(), None);
        assert!(r.poll_due(t0 + Duration::from_secs(5)).is_empty());
    }

    #[test]
    fn multiple_keys_latest_held_key_repeats_without_stale_drift() {
        let mut r = KeyRepeat::new();
        r.set_rate(25, 400); // 40 ms period
        let t0 = Instant::now();
        let key_a = kp(b'a' as u32, Some("a"));
        let key_b = kp(b'b' as u32, Some("b"));

        r.key_down(30, key_a, KeyMods::default(), t0);
        // Second key pressed 100 ms later replaces key A.
        let t1 = t0 + Duration::from_millis(100);
        r.key_down(48, key_b.clone(), KeyMods::default(), t1);
        assert_eq!(r.next_deadline(), Some(t1 + Duration::from_millis(400)));

        // Releasing the earlier key A must NOT cancel key B's repeat.
        r.key_up(30);
        assert_eq!(r.next_deadline(), Some(t1 + Duration::from_millis(400)));

        // Before key B's delay expires (at t0 + 420ms = t1 + 320ms), nothing repeats.
        assert!(r.poll_due(t0 + Duration::from_millis(420)).is_empty());

        // At t1 + 400ms, key B repeats cleanly.
        assert_eq!(
            r.poll_due(t1 + Duration::from_millis(400)),
            vec![(key_b.clone(), KeyMods::default())]
        );

        // If the process stalls for a long pause (e.g. 5 seconds), catch-up is bounded (no huge burst)
        // and the next deadline advances cleanly past `now` without trailing bursts.
        let stalled = t1 + Duration::from_secs(5);
        let caught_up = r.poll_due(stalled);
        assert!(!caught_up.is_empty());
        assert!(caught_up.len() <= 4, "catch-up burst must be clamped, got {}", caught_up.len());
        let next = r.next_deadline().expect("still held");
        assert!(next > stalled, "next deadline ({next:?}) must advance past stalled now ({stalled:?})");
        assert!(r.poll_due(stalled).is_empty(), "must not emit another burst on immediate follow-up poll");
    }
}
