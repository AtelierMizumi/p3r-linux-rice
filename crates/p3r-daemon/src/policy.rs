//! When a frame may be drawn, and what a command or key does. Pure: no Wayland, no GPU.
use crate::input::Intent;
use crate::ipc::Command;
use p3r_ui::{RootEntry, SkillEvent, SkillOutcome, SkillState};
use std::time::{Duration, Instant};

/// Decides whether the daemon draws. Nothing is drawn while hidden or while nothing changed.
#[derive(Debug, Default)]
pub struct FramePolicy {
    visible: bool,
    dirty: bool,
    animating_until: Option<Instant>,
    last_present: Option<Instant>,
}

/// Frames are never started closer together than this (60 per second): a compositor that does not pace presents
/// (a nested window, an output without vsync) must not make an animation burn a core.
pub const MIN_FRAME_INTERVAL: Duration = Duration::from_micros(16_667);

impl FramePolicy {
    pub fn show(&mut self) {
        self.visible = true;
        self.dirty = true;
    }

    pub fn hide(&mut self) {
        *self = FramePolicy::default();
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Frames are wanted until `t` (a transition owns this timer).
    pub fn animate_until(&mut self, t: Instant) {
        self.animating_until = Some(self.animating_until.map_or(t, |old| old.max(t)));
    }

    /// True while visible and something changed or an animation has not yet drawn its closing frame.
    pub fn wants_frame(&self, _now: Instant) -> bool {
        self.visible && (self.dirty || self.animating_until.is_some())
    }

    /// Call after a frame was presented at `now`. A deadline that has passed is dropped here, so the frame
    /// drawn after the deadline is the last one.
    pub fn after_present(&mut self, now: Instant) {
        self.last_present = Some(now);
        self.dirty = false;
        if self.animating_until.is_some_and(|t| now >= t) {
            self.animating_until = None;
        }
    }

    /// How long the loop may sleep before it must draw again: `None` sleeps until an event arrives.
    pub fn next_wake(&self, now: Instant) -> Option<Duration> {
        if !self.wants_frame(now) {
            return None;
        }
        Some(self.last_present.map_or(Duration::ZERO, |lp| (lp + MIN_FRAME_INTERVAL).saturating_duration_since(now)))
    }

    /// A frame is wanted and the pacing interval since the last one has passed.
    pub fn due(&self, now: Instant) -> bool {
        self.wants_frame(now) && self.last_present.is_none_or(|lp| now >= lp + MIN_FRAME_INTERVAL)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    Show,
    Hide,
    Quit,
    /// Enter on SKILL: the app builds the Skill state (it owns the application list) and calls `open_skill`.
    OpenSkill,
    /// Start this application (a desktop file id); report with `finish_launch`.
    Launch(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Root,
    Skill,
}

/// How long a launch failure stays on screen.
pub const BANNER_SECONDS: f32 = 4.0;
/// Frames the crosshair's Loop motion (201 frames at 60 per second) runs after each input; at its end the motion is
/// back at its rest pose, so the screen can go idle there.
pub const LOOP_SECONDS: f32 = 201.0 / 60.0;

/// Menu state plus frame policy.
#[derive(Debug)]
pub struct Controller {
    pub policy: FramePolicy,
    pub selection: RootEntry,
    pub screen: Screen,
    pub skill: Option<SkillState>,
    banner: Option<(String, Instant)>,
    opened: Option<Instant>,
    last_input: Option<Instant>,
}

impl Default for Controller {
    fn default() -> Self {
        Controller { policy: FramePolicy::default(), selection: RootEntry::ALL[0], screen: Screen::Root, skill: None, banner: None, opened: None, last_input: None }
    }
}

impl Controller {
    pub fn is_visible(&self) -> bool {
        self.policy.visible
    }

    fn visible(&self) -> bool {
        self.policy.visible
    }

    pub fn command(&mut self, c: Command) -> Action {
        match (c, self.visible()) {
            (Command::Quit, _) => Action::Quit,
            (Command::Show, false) | (Command::Toggle, false) => Action::Show,
            (Command::Hide, true) | (Command::Toggle, true) => Action::Hide,
            _ => Action::None,
        }
    }

    /// Call after the surface was mapped and the first frame can be drawn.
    pub fn shown(&mut self) {
        self.policy.show();
    }

    /// Call after the surface was unmapped on request: back to a clean Root.
    pub fn hidden(&mut self) {
        self.policy.hide();
        self.screen = Screen::Root;
        self.skill = None;
        self.banner = None;
        self.opened = None;
        self.last_input = None;
    }

    /// The compositor closed the surface (for example the output went away).
    pub fn surface_closed(&mut self) {
        self.hidden();
    }

    pub fn open_skill(&mut self, state: SkillState, now: Instant) {
        self.skill = Some(state);
        self.screen = Screen::Skill;
        self.opened = Some(now);
        self.touch(now);
    }

    /// An input happened: redraw, and let the crosshair loop run one cycle from here.
    fn touch(&mut self, now: Instant) {
        self.last_input = Some(now);
        self.policy.mark_dirty();
        self.policy.animate_until(now + Duration::from_secs_f32(LOOP_SECONDS));
    }

    /// (screen clock, loop time) in seconds for `skill_scene`. The loop time is 0 once its cycle is over.
    pub fn skill_time(&self, now: Instant) -> (f32, f32) {
        let clock = self.opened.map_or(0.0, |o| now.saturating_duration_since(o).as_secs_f32());
        let l = self.last_input.map_or(0.0, |i| now.saturating_duration_since(i).as_secs_f32());
        (clock, if l > LOOP_SECONDS { 0.0 } else { l })
    }

    /// The launch result: success hides the menu, failure shows a message and keeps the menu open.
    pub fn finish_launch(&mut self, result: Result<(), String>, now: Instant) -> Action {
        match result {
            Ok(()) => Action::Hide,
            Err(msg) => {
                let until = now + Duration::from_secs_f32(BANNER_SECONDS);
                self.banner = Some((msg, until));
                self.policy.mark_dirty();
                self.policy.animate_until(until);
                Action::None
            }
        }
    }

    pub fn banner(&self, now: Instant) -> Option<&str> {
        self.banner.as_ref().filter(|(_, until)| now < *until).map(|(m, _)| m.as_str())
    }

    /// Drops an expired banner and asks for the frame that erases it.
    pub fn expire(&mut self, now: Instant) {
        if self.banner.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.banner = None;
            self.policy.mark_dirty();
        }
    }

    pub fn key(&mut self, intent: Option<Intent>) -> Action {
        self.key_at(intent, Instant::now())
    }

    pub fn key_at(&mut self, intent: Option<Intent>, now: Instant) -> Action {
        if !self.visible() {
            return Action::None;
        }
        let Some(intent) = intent else { return Action::None };
        match self.screen {
            Screen::Root => self.key_root(intent),
            Screen::Skill => self.key_skill(intent, now),
        }
    }

    fn key_root(&mut self, intent: Intent) -> Action {
        let n = RootEntry::ALL.len();
        let at = RootEntry::ALL.iter().position(|e| *e == self.selection).unwrap_or(0);
        match intent {
            Intent::Cancel => Action::Hide,
            Intent::Up => {
                self.selection = RootEntry::ALL[(at + n - 1) % n];
                self.policy.mark_dirty();
                Action::None
            }
            Intent::Down => {
                self.selection = RootEntry::ALL[(at + 1) % n];
                self.policy.mark_dirty();
                Action::None
            }
            Intent::Confirm if self.selection == RootEntry::Skill => Action::OpenSkill,
            _ => Action::None,
        }
    }

    fn key_skill(&mut self, intent: Intent, now: Instant) -> Action {
        let Some(skill) = self.skill.as_mut() else { return Action::None };
        let event = match intent {
            Intent::Up => SkillEvent::Up,
            Intent::Down => SkillEvent::Down,
            Intent::Left => SkillEvent::PrevCategory,
            Intent::Right => SkillEvent::NextCategory,
            Intent::Confirm => SkillEvent::Confirm,
            Intent::Cancel => SkillEvent::Back,
            Intent::Backspace => {
                let mut f = skill.filter().to_string();
                if f.pop().is_none() {
                    return Action::None;
                }
                SkillEvent::Filter(f)
            }
            Intent::Text(t) => SkillEvent::Filter(format!("{}{}", skill.filter(), t)),
        };
        let clock = self.opened.map_or(0.0, |o| now.saturating_duration_since(o).as_secs_f32());
        let outcome = skill.apply(event, clock);
        match outcome {
            SkillOutcome::Launch(id) => Action::Launch(id),
            SkillOutcome::Back => {
                self.banner = None;
                self.screen = Screen::Root;
                self.skill = None;
                self.opened = None;
                self.last_input = None;
                self.policy.mark_dirty();
                Action::None
            }
            SkillOutcome::None => {
                self.touch(now);
                Action::None
            }
        }
    }
}
