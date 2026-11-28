//! When a frame may be drawn, and what a command or key does. Pure: no Wayland, no GPU.
use crate::input::Intent;
use crate::ipc::Command;
use p3r_actions::settings::SettingsSnapshot;
use p3r_actions::system::PowerAction;
use p3r_ui::{
    ConfigCommand, ConfigEvent, ConfigGroup, ConfigOutcome, ConfigState, RootEntry, SkillEvent,
    SkillOutcome, SkillState, SystemEvent, SystemOutcome, SystemState,
};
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

    /// Clears any active transition animation timer (e.g., when returning to an idle screen).
    pub fn clear_animation(&mut self) {
        self.animating_until = None;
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
    /// Enter on SYSTEM: open the System menu.
    OpenSystem,
    /// Open the Config screen (optionally pre-selecting a group such as `Network`).
    OpenConfig(Option<ConfigGroup>),
    /// Open the read-only Shortcuts overlay.
    OpenShortcuts,
    /// Run a confirmed power action (`loginctl` / `systemctl` / `niri`); report with `finish_action(..., true, now)`.
    ExecutePower(PowerAction),
    /// Run a Config setting mutation (`wpctl` / `brightnessctl` / `nmcli` / sysfs); report with `finish_action(..., false, now)`.
    RunConfig(ConfigCommand),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Root,
    Skill,
    System,
    Config,
    Shortcuts,
}

/// How long an error banner stays on screen.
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
    pub system: Option<SystemState>,
    pub config: Option<ConfigState>,
    banner: Option<(String, Instant)>,
    opened: Option<Instant>,
    last_input: Option<Instant>,
}

impl Default for Controller {
    fn default() -> Self {
        Controller {
            policy: FramePolicy::default(),
            selection: RootEntry::ALL[0],
            screen: Screen::Root,
            skill: None,
            system: None,
            config: None,
            banner: None,
            opened: None,
            last_input: None,
        }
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
        self.system = None;
        self.config = None;
        self.banner = None;
        self.opened = None;
        self.last_input = None;
    }

    /// The compositor closed the surface (for example the output went away).
    pub fn surface_closed(&mut self) {
        self.hidden();
    }

    fn return_to_root(&mut self) {
        self.banner = None;
        self.screen = Screen::Root;
        self.skill = None;
        self.system = None;
        self.config = None;
        self.opened = None;
        self.last_input = None;
        self.policy.clear_animation();
        self.policy.mark_dirty();
    }

    fn return_to_system(&mut self) {
        if self.system.is_none() {
            self.system = Some(SystemState::new());
        }
        self.config = None;
        self.banner = None;
        self.screen = Screen::System;
        self.policy.clear_animation();
        self.policy.mark_dirty();
    }

    pub fn open_skill(&mut self, state: SkillState, now: Instant) {
        self.skill = Some(state);
        self.screen = Screen::Skill;
        self.opened = Some(now);
        self.touch(now);
    }

    pub fn open_system(&mut self, _now: Instant) {
        self.system = Some(SystemState::new());
        self.config = None;
        self.banner = None;
        self.screen = Screen::System;
        self.policy.clear_animation();
        self.policy.mark_dirty();
    }

    pub fn open_config(&mut self, group: Option<ConfigGroup>, snapshot: SettingsSnapshot, _now: Instant) {
        self.config = Some(match group {
            Some(g) => ConfigState::open_group(snapshot, g),
            None => ConfigState::new(snapshot),
        });
        self.banner = None;
        self.screen = Screen::Config;
        self.policy.clear_animation();
        self.policy.mark_dirty();
    }

    pub fn open_shortcuts(&mut self) {
        self.banner = None;
        self.screen = Screen::Shortcuts;
        self.policy.clear_animation();
        self.policy.mark_dirty();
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

    /// Completes a launch, power action, or config command: `Ok(())` hides if `hide_on_ok`, otherwise stays
    /// open and redraws; `Err(msg)` displays an error banner and never hides the menu.
    pub fn finish_action(&mut self, result: Result<(), String>, hide_on_ok: bool, now: Instant) -> Action {
        match result {
            Ok(()) if hide_on_ok => Action::Hide,
            Ok(()) => {
                self.banner = None;
                if self.screen != Screen::Skill {
                    self.policy.clear_animation();
                }
                self.policy.mark_dirty();
                Action::None
            }
            Err(msg) => {
                let until = now + Duration::from_secs_f32(BANNER_SECONDS);
                self.banner = Some((msg, until));
                self.policy.mark_dirty();
                self.policy.animate_until(until);
                Action::None
            }
        }
    }

    /// The launch result: success hides the menu, failure shows a message and keeps the menu open.
    pub fn finish_launch(&mut self, result: Result<(), String>, now: Instant) -> Action {
        self.finish_action(result, true, now)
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
            Screen::System => self.key_system(intent),
            Screen::Config => self.key_config(intent),
            Screen::Shortcuts => self.key_shortcuts(intent),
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
            Intent::Confirm if self.selection == RootEntry::System => Action::OpenSystem,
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
                self.return_to_root();
                Action::None
            }
            SkillOutcome::None => {
                self.touch(now);
                Action::None
            }
        }
    }

    fn key_system(&mut self, intent: Intent) -> Action {
        let Some(system) = self.system.as_mut() else { return Action::None };
        let event = match intent {
            Intent::Up => SystemEvent::Up,
            Intent::Down => SystemEvent::Down,
            Intent::Left => SystemEvent::Left,
            Intent::Right => SystemEvent::Right,
            Intent::Confirm => SystemEvent::Confirm,
            Intent::Cancel => SystemEvent::Back,
            Intent::Backspace | Intent::Text(_) => return Action::None,
        };
        match system.apply(event) {
            SystemOutcome::Back => {
                self.return_to_root();
                Action::None
            }
            SystemOutcome::OpenConfig => Action::OpenConfig(None),
            SystemOutcome::OpenNetwork => Action::OpenConfig(Some(ConfigGroup::Network)),
            SystemOutcome::OpenShortcuts => Action::OpenShortcuts,
            SystemOutcome::ExecutePower(a) => Action::ExecutePower(a),
            SystemOutcome::None => {
                self.policy.mark_dirty();
                Action::None
            }
        }
    }

    fn key_config(&mut self, intent: Intent) -> Action {
        let Some(config) = self.config.as_mut() else { return Action::None };
        let event = match intent {
            Intent::Up => ConfigEvent::Up,
            Intent::Down => ConfigEvent::Down,
            Intent::Left => ConfigEvent::Left,
            Intent::Right => ConfigEvent::Right,
            Intent::Confirm => ConfigEvent::Confirm,
            Intent::Cancel => ConfigEvent::Back,
            Intent::Backspace | Intent::Text(_) => return Action::None,
        };
        match config.apply(event) {
            ConfigOutcome::Back => {
                self.return_to_system();
                Action::None
            }
            ConfigOutcome::Run(cmd) => Action::RunConfig(cmd),
            ConfigOutcome::None => {
                self.policy.mark_dirty();
                Action::None
            }
        }
    }

    fn key_shortcuts(&mut self, intent: Intent) -> Action {
        if intent == Intent::Cancel {
            self.return_to_system();
        }
        Action::None
    }
}
