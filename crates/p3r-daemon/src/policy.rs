//! When a frame may be drawn, and what a command or key does. Pure: no Wayland, no GPU.
use crate::ime::{delete_before_bytes, ImeOutput};
use crate::input::{Intent, KeyMods, KeyPress, KeyMap};
use crate::ipc::{Command, DeepLinkTarget};
use crate::search::{parse_id, SearchTarget};
use crate::pointer::{CampHit, ConfigHit, SkillHit, SystemHit};
use p3r_actions::desk::Desk;
use p3r_actions::settings::MotionMode;
use p3r_actions::system::PowerAction;
use p3r_ui::stats::POWER;
use p3r_data::UiCue;
use p3r_ui::{KeysEvent, KeysOutcome, KeysState};
use p3r_ui::{
    CampCommand, CampEvent, CampOutcome, CampScreenKind, CampState, ConfigCommand, ConfigEvent,
    ConfigGroup, ConfigOutcome, ConfigState, ConfirmChoice, RootEntry, SkillEvent, SkillOutcome,
    SkillState, SystemEvent, SystemOutcome, SystemState, SYSTEM_ENTRIES,
};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Decides whether the daemon draws. Nothing is drawn while hidden or while nothing changed.
#[derive(Debug)]
pub struct FramePolicy {
    visible: bool,
    dirty: bool,
    animating_until: Option<Instant>,
    /// When the last frame was begun, or should have been: the next one is counted from here.
    last_frame: Option<Instant>,
    /// Time between two refreshes of the screen the menu is on.
    refresh: Duration,
    /// What the last frames cost, without the time they waited for the screen.
    work: VecDeque<Duration>,
    last_activity: Option<Instant>,
    motion_mode: MotionMode,
}

impl Default for FramePolicy {
    fn default() -> Self {
        Self {
            visible: false,
            dirty: false,
            animating_until: None,
            last_frame: None,
            refresh: MIN_FRAME_INTERVAL,
            work: VecDeque::new(),
            last_activity: None,
            // Pure unit tests expect event-driven idling; daemon startup configures Balanced/saved mode.
            motion_mode: MotionMode::Reduced,
        }
    }
}

/// Time between two frames on a 60 Hz screen, and on one that does not tell its rate.
pub const MIN_FRAME_INTERVAL: Duration = Duration::from_micros(16_667);
/// Ambient pacing interval used by `MotionMode::Balanced` after the initial boost window (~30 fps).
pub const BALANCED_IDLE_INTERVAL: Duration = Duration::from_micros(33_333);
/// Boost window at the full rate of the screen after input or screen open in `MotionMode::Balanced`.
pub const BALANCED_BOOST_WINDOW: Duration = Duration::from_millis(1_500);
/// Inactivity deadline after which `MotionMode::Balanced` sleeps at 0 fps until new input.
pub const BALANCED_SLEEP_WINDOW: Duration = Duration::from_secs(3);
/// How many frames the cost of a frame is judged by: their middle one, so a single slow frame changes nothing.
const WORK_FRAMES: usize = 5;

impl FramePolicy {
    pub fn show(&mut self) {
        self.show_at(Instant::now());
    }

    pub fn show_at(&mut self, now: Instant) {
        self.visible = true;
        self.dirty = true;
        self.last_activity = Some(now);
    }

    pub fn hide(&mut self) {
        *self = FramePolicy { motion_mode: self.motion_mode, refresh: self.refresh, ..FramePolicy::default() };
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn mark_activity(&mut self, now: Instant) {
        self.last_activity = Some(match self.last_activity {
            Some(old) => old.max(now),
            None => now,
        });
    }

    pub fn set_motion_mode(&mut self, mode: MotionMode) {
        self.motion_mode = mode;
    }

    pub fn motion_mode(&self) -> MotionMode {
        self.motion_mode
    }

    /// Frames are wanted until `t` (a transition owns this timer).
    pub fn animate_until(&mut self, t: Instant) {
        self.animating_until = Some(self.animating_until.map_or(t, |old| old.max(t)));
    }

    /// Clears any active transition animation timer (e.g., when returning to an idle screen).
    pub fn clear_animation(&mut self) {
        self.animating_until = None;
    }

    /// The refresh rate of the screen in thousandths of a hertz, as Wayland tells it (0 or less: unknown).
    pub fn set_refresh(&mut self, mhz: Option<i32>) {
        let refresh = mhz.filter(|m| *m > 0).map_or(MIN_FRAME_INTERVAL, |m| Duration::from_secs_f64(1000.0 / m as f64));
        if refresh != self.refresh {
            self.refresh = refresh;
            self.work.clear();
        }
    }

    /// What making a frame costs now, without waiting for the screen.
    pub fn frame_work(&self) -> Duration {
        let mut w: Vec<Duration> = self.work.iter().copied().collect();
        w.sort_unstable();
        w.get(w.len() / 2).copied().unwrap_or_default()
    }

    /// Refreshes of the screen that one frame takes up. Never so many that fewer than 60 frames a second are asked for:
    /// on a 60 Hz screen a busy moment costs single frames, not half of them.
    fn refreshes(&self) -> u32 {
        let most = (MIN_FRAME_INTERVAL.as_secs_f64() * 1.02 / self.refresh.as_secs_f64()) as u32;
        ((self.frame_work().as_secs_f64() / self.refresh.as_secs_f64()).ceil() as u32).clamp(1, most.max(1))
    }

    /// Time from the start of one frame to the start of the next at the full rate. When every refresh gets a frame the
    /// timer is a little early and the swapchain waits for the screen: a timer that is late by a hair would miss it.
    /// It still bounds the rate where nothing paces presents (a nested window, an output without vsync).
    pub fn full_interval(&self) -> Duration {
        match self.refreshes() {
            1 => self.refresh * 9 / 10,
            n => self.refresh * n,
        }
    }

    fn frame_interval(&self, now: Instant) -> Duration {
        let ambient = !self.dirty
            && self.animating_until.is_none()
            && self.motion_mode == MotionMode::Balanced
            && self.last_activity.is_none_or(|a| now >= a + BALANCED_BOOST_WINDOW);
        if ambient {
            BALANCED_IDLE_INTERVAL.max(self.full_interval())
        } else {
            self.full_interval()
        }
    }

    /// True while visible and something changed, an animation deadline is active, or the active MotionMode budgets ambient frames.
    pub fn wants_frame(&self, now: Instant) -> bool {
        if !self.visible {
            return false;
        }
        if self.dirty || self.animating_until.is_some() {
            return true;
        }
        match self.motion_mode {
            MotionMode::Full => true,
            MotionMode::Balanced => self
                .last_activity
                .is_none_or(|a| now < a + BALANCED_SLEEP_WINDOW),
            MotionMode::Reduced => false,
        }
    }

    /// Call after a frame was presented at `now`. A deadline that has passed is dropped here, so the frame
    /// drawn after the deadline is the last one.
    pub fn after_present(&mut self, now: Instant) {
        self.after_frame(now, now, Duration::ZERO);
    }

    /// A frame begun at `began` was presented at `ended`; `work` of that time went into making it, the rest into waiting
    /// for the screen. The next frame is counted from the beginning of this one.
    pub fn after_frame(&mut self, began: Instant, ended: Instant, work: Duration) {
        // A timer fires a little late each time. Where it alone keeps the beat, those delays must not add up.
        let beat = self.last_frame.map(|l| l + self.full_interval()).filter(|b| self.refreshes() > 1 && *b <= began && began - *b < self.refresh / 2);
        self.last_frame = Some(beat.unwrap_or(began));
        if self.work.len() == WORK_FRAMES {
            self.work.pop_front();
        }
        self.work.push_back(work);
        self.dirty = false;
        if self.last_activity.is_none() {
            self.last_activity = Some(ended);
        }
        if self.animating_until.is_some_and(|t| began >= t) {
            self.animating_until = None;
        }
    }

    /// How long the loop may sleep before it must draw again: `None` sleeps until an event arrives.
    pub fn next_wake(&self, now: Instant) -> Option<Duration> {
        if !self.wants_frame(now) {
            return None;
        }
        let interval = self.frame_interval(now);
        Some(
            self.last_frame
                .map_or(Duration::ZERO, |lp| (lp + interval).saturating_duration_since(now)),
        )
    }

    /// A frame is wanted and the pacing interval since the last one has passed.
    pub fn due(&self, now: Instant) -> bool {
        self.wants_frame(now)
            && self
                .last_frame
                .is_none_or(|lp| now >= lp + self.frame_interval(now))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    Show,
    ShowTarget(DeepLinkTarget),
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
    /// Open the Shortcuts page.
    OpenShortcuts,
    /// Give the named action new keys, or its usual ones back.
    SetKey(&'static str, Option<String>),
    /// Toggle Niri's workspace overview and hide the menu.
    ToggleOverview,
    /// Run a confirmed power action (`loginctl` / `systemctl` / `niri`); report with `finish_action(..., true, now)`.
    ExecutePower(PowerAction),
    /// Run a Config setting mutation (`wpctl` / `brightnessctl` / `nmcli` / sysfs); report with `finish_action(..., false, now)`.
    RunConfig(ConfigCommand),
    /// Enter on one of the 7 daily-driver M10 Camp sub-screens (`Item`, `Equip`, `Persona`, `Status`, `Quest`, `Commu`, `Calendar`).
    OpenCamp(CampScreenKind),
    /// Run a command emitted by an active M10 Camp screen.
    RunCamp(CampCommand),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Root,
    Skill,
    System,
    Config,
    Shortcuts,
    Camp(CampScreenKind),
}

/// Two clicks on one place within this time are one.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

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
    pub camp: Option<CampState>,
    /// The list of the Shortcuts page.
    pub keys: KeysState,
    banner: Option<(String, Instant)>,
    opened: Option<Instant>,
    last_input: Option<Instant>,
    pending_cues: Vec<UiCue>,
    needs_ime_reset: bool,
    last_click: Option<(CampHit, Instant)>,
    /// The menu was opened straight onto a screen: leaving that screen goes back to work, not to Root.
    direct: bool,
    /// The screen under a Shortcuts page opened with F1; Escape goes back to it.
    help_from: Option<Screen>,
    /// Letters typed on Root while Skill is being opened; `open_skill` moves them into the search box.
    pending_search: String,
    /// The page of the next Camp screen, for a link that leads to one of them.
    open_tab: usize,
    /// The next page opens with the cursor on the power profile.
    open_on_power: bool,
    /// The line of Config whose slider the pointer holds.
    dragging: Option<usize>,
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
            camp: None,
            keys: KeysState::default(),
            banner: None,
            opened: None,
            last_input: None,
            pending_cues: Vec::new(),
            needs_ime_reset: false,
            last_click: None,
            direct: false,
            help_from: None,
            pending_search: String::new(),
            open_tab: 0,
            open_on_power: false,
            dragging: None,
        }
    }
}

impl Controller {
    pub fn is_visible(&self) -> bool {
        self.policy.visible
    }

    /// Drains any pending UI audio cues emitted since the last call.
    pub fn take_cues(&mut self) -> Vec<UiCue> {
        std::mem::take(&mut self.pending_cues)
    }

    /// True once when Skill navigation/cancel discarded an active IME preedit so the Wayland IME must reset.
    pub fn take_ime_reset(&mut self) -> bool {
        std::mem::take(&mut self.needs_ime_reset)
    }

    fn visible(&self) -> bool {
        self.policy.visible
    }

    fn matches_target(&self, target: DeepLinkTarget) -> bool {
        match target {
            DeepLinkTarget::Root => self.screen == Screen::Root,
            DeepLinkTarget::Skill => self.screen == Screen::Skill,
            DeepLinkTarget::Item => self.screen == Screen::Camp(CampScreenKind::Item),
            DeepLinkTarget::Equip => self.screen == Screen::Camp(CampScreenKind::Equip),
            DeepLinkTarget::Persona => self.screen == Screen::Camp(CampScreenKind::Persona),
            DeepLinkTarget::Status => self.screen == Screen::Camp(CampScreenKind::Status),
            DeepLinkTarget::Quest => self.screen == Screen::Camp(CampScreenKind::Quest),
            DeepLinkTarget::Commu => self.screen == Screen::Camp(CampScreenKind::Commu),
            DeepLinkTarget::Calendar => self.screen == Screen::Camp(CampScreenKind::Calendar),
            DeepLinkTarget::System => self.screen == Screen::System,
            DeepLinkTarget::Config => self.screen == Screen::Config,
            DeepLinkTarget::Audio => self.on_equip_tab(0),
            DeepLinkTarget::Display => self.on_equip_tab(1),
            DeepLinkTarget::Network => self.screen == Screen::Camp(CampScreenKind::Commu),
            DeepLinkTarget::Power => self.screen == Screen::Camp(CampScreenKind::Status),
            DeepLinkTarget::Input => self.screen == Screen::Config && self.config.as_ref().is_some_and(|c| matches!(c.selected_group(), ConfigGroup::Pointer | ConfigGroup::Keyboard)),
            DeepLinkTarget::Shortcuts => self.screen == Screen::Shortcuts,
        }
    }

    fn on_equip_tab(&self, tab: usize) -> bool {
        self.screen == Screen::Camp(CampScreenKind::Equip) && self.camp.as_ref().is_some_and(|c| c.tab() == tab)
    }

    pub fn action_for_target(&mut self, target: DeepLinkTarget) -> Action {
        self.open_tab = usize::from(target == DeepLinkTarget::Display);
        self.open_on_power = target == DeepLinkTarget::Power;
        match target {
            DeepLinkTarget::Root => {
                self.return_to_root();
                Action::None
            }
            DeepLinkTarget::Skill => Action::OpenSkill,
            DeepLinkTarget::Item => Action::OpenCamp(CampScreenKind::Item),
            DeepLinkTarget::Equip => Action::OpenCamp(CampScreenKind::Equip),
            DeepLinkTarget::Persona => Action::OpenCamp(CampScreenKind::Persona),
            DeepLinkTarget::Status => Action::OpenCamp(CampScreenKind::Status),
            DeepLinkTarget::Quest => Action::OpenCamp(CampScreenKind::Quest),
            DeepLinkTarget::Commu => Action::OpenCamp(CampScreenKind::Commu),
            DeepLinkTarget::Calendar => Action::OpenCamp(CampScreenKind::Calendar),
            DeepLinkTarget::System => Action::OpenSystem,
            DeepLinkTarget::Config => Action::OpenConfig(None),
            DeepLinkTarget::Audio => Action::OpenCamp(CampScreenKind::Equip),
            DeepLinkTarget::Display => Action::OpenCamp(CampScreenKind::Equip),
            DeepLinkTarget::Network => Action::OpenCamp(CampScreenKind::Commu),
            DeepLinkTarget::Power => Action::OpenCamp(CampScreenKind::Status),
            DeepLinkTarget::Input => Action::OpenConfig(Some(ConfigGroup::Pointer)),
            DeepLinkTarget::Shortcuts => Action::OpenShortcuts,
        }
    }

    pub fn command(&mut self, c: Command) -> Action {
        match (c, self.visible()) {
            (Command::Quit, _) => Action::Quit,
            (Command::Show, false) | (Command::Toggle, false) => Action::Show,
            (Command::ShowTarget(t), false) | (Command::ToggleTarget(t), false) => {
                Action::ShowTarget(t)
            }
            (Command::ShowTarget(t), true) => self.switch_to(t),
            (Command::ToggleTarget(t), true) => {
                if self.matches_target(t) {
                    Action::Hide
                } else {
                    self.switch_to(t)
                }
            }
            (Command::Hide, true) | (Command::Toggle, true) => Action::Hide,
            _ => Action::None,
        }
    }

    /// A deep link while the menu is open. After a direct open no earlier screen may stand between this one and work.
    fn switch_to(&mut self, target: DeepLinkTarget) -> Action {
        if self.direct {
            self.system = None;
        }
        self.action_for_target(target)
    }

    /// Call right after `shown` when the menu was opened straight onto a screen other than Root.
    pub fn mark_direct(&mut self) {
        self.direct = true;
    }

    /// Call after the surface was mapped and the first frame can be drawn.
    pub fn shown(&mut self) {
        self.policy.show();
        self.pending_cues.push(UiCue::CampOpen);
    }

    /// Call after the surface was unmapped on request: back to a clean Root.
    pub fn hidden(&mut self) {
        let was_visible = self.policy.visible;
        self.policy.hide();
        self.screen = Screen::Root;
        self.skill = None;
        self.system = None;
        self.config = None;
        self.camp = None;
        self.banner = None;
        self.opened = None;
        self.last_input = None;
        self.direct = false;
        self.pending_search.clear();
        if was_visible {
            self.pending_cues.push(UiCue::CampClose);
        }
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
        self.camp = None;
        self.opened = None;
        self.last_input = None;
        self.direct = false;
        self.pending_search.clear();
        self.policy.clear_animation();
        self.policy.mark_dirty();
    }

    /// Leaves a first-level screen: back to work after a direct open, otherwise back to Root.
    fn leave(&mut self) -> Action {
        if self.direct {
            return Action::Hide;
        }
        self.return_to_root();
        Action::None
    }

    fn return_from_subscreen(&mut self) -> Action {
        if self.system.is_some() {
            self.return_to_system();
            Action::None
        } else {
            self.leave()
        }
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

    pub fn open_skill(&mut self, mut state: SkillState, now: Instant) {
        let typed = std::mem::take(&mut self.pending_search);
        if !typed.is_empty() {
            let _ = state.apply(SkillEvent::Filter(typed), 0.0);
        }
        self.skill = Some(state);
        self.screen = Screen::Skill;
        self.opened = Some(now);
        self.touch(now);
    }

    pub fn open_system(&mut self, now: Instant) {
        self.system = Some(SystemState::new());
        self.config = None;
        self.banner = None;
        self.screen = Screen::System;
        self.policy.clear_animation();
        if self.policy.motion_mode() != MotionMode::Reduced {
            self.policy.animate_until(now + Duration::from_secs_f32(p3r_ui::system::WORDS_SINK.max(crate::screens::SYSTEM_FALL)));
        }
        self.policy.mark_dirty();
        self.policy.mark_activity(now);
    }

    pub fn open_config(&mut self, group: Option<ConfigGroup>, desk: Desk, now: Instant) {
        self.config = Some(match group {
            Some(g) => ConfigState::at_group(desk, g),
            None => ConfigState::new(desk),
        });
        (self.banner, self.dragging) = (None, None);
        self.screen = Screen::Config;
        self.policy.clear_animation();
        self.policy.mark_dirty();
        self.policy.mark_activity(now);
    }

    /// Whoever asked for one page of Config stands on its first line; Esc leads to the front.
    pub fn enter_config(&mut self, group: Option<ConfigGroup>) {
        if let (Some(_), Some(c)) = (group, self.config.as_mut()) {
            let _ = c.apply(ConfigEvent::Confirm);
        }
    }

    pub fn open_shortcuts(&mut self) {
        self.help_from = None;
        self.banner = None;
        if self.keys.listening() {
            let _ = self.keys.apply(KeysEvent::Cancel);
        }
        self.screen = Screen::Shortcuts;
        self.policy.clear_animation();
        self.policy.mark_dirty();
        self.policy.mark_activity(Instant::now());
    }

    pub fn open_camp(&mut self, mut state: CampState, now: Instant) {
        let kind = state.kind();
        let tab = std::mem::take(&mut self.open_tab);
        if tab > 0 {
            let _ = state.apply(CampEvent::SelectTab(tab));
        }
        if std::mem::take(&mut self.open_on_power) && kind == CampScreenKind::Status {
            state.start_on(POWER);
        }
        self.camp = Some(state);
        self.skill = None;
        self.system = None;
        self.config = None;
        self.banner = None;
        self.screen = Screen::Camp(kind);
        self.policy.clear_animation();
        self.policy.mark_dirty();
        self.policy.mark_activity(now);
    }

    /// An input happened: redraw, and let the crosshair loop run one cycle from here.
    fn touch(&mut self, now: Instant) {
        self.last_input = Some(now);
        self.policy.mark_activity(now);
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
                self.pending_cues.push(UiCue::Error);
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
        self.policy.mark_activity(now);
        if self.typing() {
            return self.key_typing(intent);
        }
        if intent == Intent::Help && self.screen != Screen::Shortcuts {
            self.pending_cues.push(UiCue::Confirm);
            let from = self.screen;
            self.open_shortcuts();
            self.help_from = Some(from);
            return Action::None;
        }
        match self.screen {
            Screen::Root => self.key_root(intent),
            Screen::Skill => self.key_skill(intent, now),
            Screen::System => self.key_system(intent),
            Screen::Config => self.key_config(intent),
            Screen::Shortcuts => self.key_shortcuts(intent),
            Screen::Camp(_) => self.key_camp(intent),
        }
    }

    /// Applies an atomic double-buffered IME `done` update to `SkillState` when `Screen::Skill` is active.
    pub fn apply_ime(&mut self, out: ImeOutput, now: Instant) {
        if !self.visible() || self.screen != Screen::Skill {
            return;
        }
        let Some(skill) = self.skill.as_mut() else {
            return;
        };
        let mut changed = false;
        if out.delete_before > 0 || out.committed.is_some() {
            let mut next = if out.delete_before > 0 {
                delete_before_bytes(skill.filter(), out.delete_before)
            } else {
                skill.filter().to_string()
            };
            if let Some(committed) = out.committed {
                next.push_str(&committed);
            }
            if next != skill.filter() {
                let clock = self
                    .opened
                    .map_or(0.0, |o| now.saturating_duration_since(o).as_secs_f32());
                let _ = skill.apply(SkillEvent::Filter(next), clock);
                changed = true;
            }
        }
        if skill.preedit() != out.preedit.as_deref() {
            skill.set_preedit(out.preedit);
            changed = true;
        }
        if changed {
            self.touch(now);
        }
    }

    pub(crate) fn activate_root_entry(&mut self, entry: RootEntry) -> Action {
        self.selection = entry;
        self.pending_cues.push(UiCue::Confirm);
        match entry {
            RootEntry::Skill => Action::OpenSkill,
            RootEntry::System => Action::OpenSystem,
            RootEntry::Item => Action::OpenCamp(CampScreenKind::Item),
            RootEntry::Equip => Action::OpenCamp(CampScreenKind::Equip),
            RootEntry::Persona => Action::OpenCamp(CampScreenKind::Persona),
            RootEntry::Status => Action::OpenCamp(CampScreenKind::Status),
            RootEntry::Quest => Action::OpenCamp(CampScreenKind::Quest),
            RootEntry::Commu => Action::OpenCamp(CampScreenKind::Commu),
            RootEntry::Calendar => Action::OpenCamp(CampScreenKind::Calendar),
        }
    }

    fn key_root(&mut self, intent: Intent) -> Action {
        let n = RootEntry::ALL.len();
        let at = RootEntry::ALL.iter().position(|e| *e == self.selection).unwrap_or(0);
        if !self.pending_search.is_empty() {
            // Skill is already asked for; keys of the same event batch may only add letters.
            if let Intent::Text(t) = intent {
                self.pending_search.push_str(&t);
            }
            return Action::None;
        }
        match intent {
            Intent::Text(t) if !t.is_empty() => {
                self.pending_search = t;
                self.activate_root_entry(RootEntry::Skill)
            }
            Intent::Cancel => Action::Hide,
            Intent::Up | Intent::PrevTab => {
                self.selection = RootEntry::ALL[(at + n - 1) % n];
                self.policy.mark_dirty();
                self.pending_cues.push(UiCue::Cursor);
                Action::None
            }
            Intent::Down | Intent::NextTab => {
                self.selection = RootEntry::ALL[(at + 1) % n];
                self.policy.mark_dirty();
                self.pending_cues.push(UiCue::Cursor);
                Action::None
            }
            Intent::First => {
                self.selection = RootEntry::ALL[0];
                self.policy.mark_dirty();
                self.pending_cues.push(UiCue::Cursor);
                Action::None
            }
            Intent::Last => {
                self.selection = RootEntry::ALL[n - 1];
                self.policy.mark_dirty();
                self.pending_cues.push(UiCue::Cursor);
                Action::None
            }
            Intent::QuickSearch => self.activate_root_entry(RootEntry::Skill),
            Intent::JumpSlot(idx) if idx < n => self.activate_root_entry(RootEntry::ALL[idx]),
            Intent::Confirm => self.activate_root_entry(self.selection),
            _ => Action::None,
        }
    }

    /// A search row was chosen: start the app, go to the window, or open the page.
    fn choose(&mut self, id: String) -> Action {
        self.pending_cues.push(UiCue::Confirm);
        match parse_id(&id) {
            SearchTarget::App(id) => Action::Launch(id),
            SearchTarget::Window(id) => Action::RunCamp(CampCommand::FocusWindow(id)),
            SearchTarget::Go(target) => self.action_for_target(target),
        }
    }

    fn key_skill(&mut self, intent: Intent, now: Instant) -> Action {
        let Some(skill) = self.skill.as_mut() else { return Action::None };
        let visible_len = skill.visible().len();
        let cats_len = skill.categories().len();
        let filter_empty = skill.filter().is_empty();
        let had_preedit = skill.preedit().is_some();
        let event = match intent {
            Intent::Up => SkillEvent::Up,
            Intent::Down => SkillEvent::Down,
            Intent::PageUp => SkillEvent::PageUp,
            Intent::PageDown => SkillEvent::PageDown,
            Intent::First => SkillEvent::First,
            Intent::Last => SkillEvent::Last,
            Intent::Left | Intent::PrevTab => SkillEvent::PrevCategory,
            Intent::Right | Intent::NextTab => SkillEvent::NextCategory,
            Intent::ClearFilter => SkillEvent::ClearFilter,
            Intent::DeleteWord => SkillEvent::DeleteWord,
            Intent::Confirm => SkillEvent::Confirm,
            Intent::Cancel => SkillEvent::Back,
            Intent::Backspace => {
                let mut f = skill.filter().to_string();
                if f.pop().is_none() {
                    return Action::None;
                }
                SkillEvent::Filter(f)
            }
            Intent::Text(ref t) => SkillEvent::Filter(format!("{}{}", skill.filter(), t)),
            Intent::QuickSearch | Intent::JumpSlot(_) | Intent::Refresh | Intent::Mute | Intent::Info | Intent::Help | Intent::Delete => return Action::None,
        };
        let clock = self.opened.map_or(0.0, |o| now.saturating_duration_since(o).as_secs_f32());
        let outcome = skill.apply(event, clock);
        if had_preedit
            && matches!(
                intent,
                Intent::Left
                    | Intent::Right
                    | Intent::NextTab
                    | Intent::PrevTab
                    | Intent::Cancel
                    | Intent::ClearFilter
                    | Intent::DeleteWord
            )
        {
            self.needs_ime_reset = true;
        }
        match outcome {
            SkillOutcome::Launch(id) => self.choose(id),
            SkillOutcome::Back => {
                self.pending_cues.push(UiCue::Cancel);
                self.leave()
            }
            SkillOutcome::None => {
                match intent {
                    Intent::Up
                    | Intent::Down
                    | Intent::PageUp
                    | Intent::PageDown
                    | Intent::First
                    | Intent::Last
                        if visible_len > 1 =>
                    {
                        self.pending_cues.push(UiCue::Cursor);
                    }
                    Intent::Left | Intent::Right | Intent::NextTab | Intent::PrevTab
                        if cats_len > 1 =>
                    {
                        self.pending_cues.push(UiCue::Page);
                    }
                    Intent::Cancel | Intent::ClearFilter if !filter_empty => {
                        self.pending_cues.push(UiCue::Cancel);
                    }
                    _ => {}
                }
                self.touch(now);
                Action::None
            }
        }
    }

    fn key_system(&mut self, intent: Intent) -> Action {
        let Some(system) = self.system.as_mut() else { return Action::None };
        let had_confirm = system.pending_confirm().is_some();
        let event = match intent {
            Intent::Up | Intent::PrevTab => SystemEvent::Up,
            Intent::Down | Intent::NextTab => SystemEvent::Down,
            Intent::Left => SystemEvent::Left,
            Intent::Right => SystemEvent::Right,
            Intent::First => SystemEvent::SelectIndex(0),
            Intent::Last => SystemEvent::SelectIndex(p3r_ui::SYSTEM_ENTRIES.len() - 1),
            Intent::JumpSlot(idx) if idx < p3r_ui::SYSTEM_ENTRIES.len() => {
                SystemEvent::SelectIndex(idx)
            }
            Intent::Confirm => SystemEvent::Confirm,
            Intent::Cancel => SystemEvent::Back,
            Intent::Backspace
            | Intent::Text(_)
            | Intent::QuickSearch
            | Intent::ClearFilter
            | Intent::DeleteWord
            | Intent::PageUp
            | Intent::PageDown
            | Intent::Refresh
            | Intent::Mute
            | Intent::Info
            | Intent::Help
            | Intent::Delete
            | Intent::JumpSlot(_) => return Action::None,
        };
        let outcome = system.apply(event);
        let has_confirm = system.pending_confirm().is_some();
        match outcome {
            SystemOutcome::Back => {
                self.pending_cues.push(UiCue::Cancel);
                self.leave()
            }
            SystemOutcome::OpenConfig => {
                self.pending_cues.push(UiCue::Confirm);
                Action::OpenConfig(None)
            }
            SystemOutcome::OpenShortcuts => {
                self.pending_cues.push(UiCue::Confirm);
                Action::OpenShortcuts
            }
            SystemOutcome::ExecutePower(a) => {
                self.pending_cues.push(UiCue::Confirm);
                Action::ExecutePower(a)
            }
            SystemOutcome::None => {
                if had_confirm {
                    match intent {
                        Intent::Up
                        | Intent::Down
                        | Intent::Left
                        | Intent::Right
                        | Intent::NextTab
                        | Intent::PrevTab => {
                            self.pending_cues.push(UiCue::Cursor);
                        }
                        Intent::Confirm | Intent::Cancel => {
                            self.pending_cues.push(UiCue::Cancel);
                        }
                        _ => {}
                    }
                } else if matches!(
                    intent,
                    Intent::Up
                        | Intent::Down
                        | Intent::NextTab
                        | Intent::PrevTab
                        | Intent::First
                        | Intent::Last
                        | Intent::JumpSlot(_)
                ) {
                    self.pending_cues.push(UiCue::Cursor);
                } else if intent == Intent::Confirm && has_confirm {
                    self.pending_cues.push(UiCue::Confirm);
                }
                self.policy.mark_dirty();
                Action::None
            }
        }
    }

    fn key_config(&mut self, intent: Intent) -> Action {
        let Some(config) = self.config.as_mut() else { return Action::None };
        let was_in_detail = config.in_detail();
        let event = match intent {
            Intent::Up => ConfigEvent::Up,
            Intent::Down => ConfigEvent::Down,
            Intent::PrevTab => ConfigEvent::PrevGroup,
            Intent::NextTab => ConfigEvent::NextGroup,
            Intent::Delete => ConfigEvent::Reset,
            Intent::Mute => ConfigEvent::Mute,
            Intent::First if was_in_detail => ConfigEvent::SelectRow(0),
            Intent::Last if was_in_detail => ConfigEvent::SelectRow(config.entries().len() - 1),
            Intent::Left => ConfigEvent::Left,
            Intent::Right => ConfigEvent::Right,
            Intent::First if !was_in_detail => ConfigEvent::SelectGroup(0),
            Intent::Last if !was_in_detail => {
                ConfigEvent::SelectGroup(ConfigGroup::ALL.len() - 1)
            }
            Intent::JumpSlot(idx) if !was_in_detail && idx < ConfigGroup::ALL.len() => {
                ConfigEvent::SelectGroup(idx)
            }
            Intent::Confirm => ConfigEvent::Confirm,
            Intent::Cancel => ConfigEvent::Back,
            _ => return Action::None,
        };
        self.run_config(event, intent)
    }

    fn run_config(&mut self, event: ConfigEvent, intent: Intent) -> Action {
        let Some(config) = self.config.as_mut() else { return Action::None };
        let was_in_detail = config.in_detail();
        match config.apply(event) {
            ConfigOutcome::Back => {
                self.pending_cues.push(UiCue::Cancel);
                self.return_from_subscreen()
            }
            ConfigOutcome::Run(cmd) => {
                self.pending_cues.push(UiCue::ConfigSwitch);
                self.policy.mark_dirty();
                Action::RunConfig(cmd)
            }
            ConfigOutcome::Refused => {
                self.pending_cues.push(UiCue::Error);
                self.policy.mark_dirty();
                Action::None
            }
            ConfigOutcome::None => {
                if !was_in_detail {
                    match intent {
                        Intent::Up
                        | Intent::Down
                        | Intent::NextTab
                        | Intent::PrevTab
                        | Intent::First
                        | Intent::Last
                        | Intent::JumpSlot(_) => self.pending_cues.push(UiCue::Cursor),
                        Intent::Confirm | Intent::Right => self.pending_cues.push(UiCue::Confirm),
                        _ => {}
                    }
                } else if intent == Intent::Cancel {
                    self.pending_cues.push(UiCue::Cancel);
                } else if matches!(intent, Intent::NextTab | Intent::PrevTab) {
                    self.pending_cues.push(UiCue::Page);
                } else if matches!(intent, Intent::Up | Intent::Down | Intent::First | Intent::Last) {
                    self.pending_cues.push(UiCue::Cursor);
                }
                self.policy.mark_dirty();
                Action::None
            }
        }
    }

    /// The Shortcuts page waits for new keys: every key goes to `take_combo`, those of the session too.
    pub fn waits_for_keys(&self) -> bool {
        self.visible() && self.screen == Screen::Shortcuts && self.keys.listening()
    }

    /// The keys pressed while the page waits; `None` when there is no name for them. Escape alone leaves it as it was.
    pub fn take_combo(&mut self, keys: Result<String, ()>, now: Instant) -> Action {
        let Some(id) = self.keys.waiting() else { return Action::None };
        self.policy.mark_activity(now);
        if keys.as_deref() == Ok("Escape") {
            return self.key_shortcuts(Intent::Cancel);
        }
        let _ = self.keys.apply(KeysEvent::Cancel);
        match keys {
            Ok(k) => Action::SetKey(id, Some(k)),
            Err(()) => self.finish_action(Err("That key cannot be used here".into()), false, now),
        }
    }

    /// A key was changed, or not: says so either way.
    pub fn told_key(&mut self, result: Result<String, String>, now: Instant) {
        match result {
            Ok(said) => {
                let until = now + Duration::from_secs_f32(BANNER_SECONDS);
                self.banner = Some((said, until));
                self.policy.animate_until(until);
                self.pending_cues.push(UiCue::Confirm);
            }
            Err(e) => {
                let _ = self.finish_action(Err(e), false, now);
            }
        }
        self.policy.mark_dirty();
    }

    pub fn hover_keys(&mut self, row: Option<usize>, now: Instant) {
        // While it waits, a passing pointer must not end it.
        if self.waits_for_keys() {
            return;
        }
        if let Some(i) = row {
            if self.keys.apply(KeysEvent::Point(i)) == KeysOutcome::Moved {
                self.pending_cues.push(UiCue::Cursor);
                self.policy.mark_dirty();
                self.policy.mark_activity(now);
            }
        }
    }

    /// A tab of the Shortcuts page was clicked.
    pub fn click_key_group(&mut self, group: usize, now: Instant) -> Action {
        self.policy.mark_activity(now);
        self.policy.mark_dirty();
        match self.keys.apply(KeysEvent::Group(group)) {
            KeysOutcome::Moved => self.pending_cues.push(UiCue::Cursor),
            KeysOutcome::Stopped => self.pending_cues.push(UiCue::Cancel),
            _ => {}
        }
        Action::None
    }

    pub fn click_keys(&mut self, row: usize, now: Instant) -> Action {
        self.policy.mark_activity(now);
        self.banner = None;
        let waited = self.keys.apply(KeysEvent::Point(row)) == KeysOutcome::Stopped;
        self.policy.mark_dirty();
        if waited {
            self.pending_cues.push(UiCue::Cancel);
            return Action::None;
        }
        self.key_shortcuts(Intent::Confirm)
    }

    fn key_shortcuts(&mut self, intent: Intent) -> Action {
        let event = match intent {
            Intent::Up => KeysEvent::Up,
            Intent::Down => KeysEvent::Down,
            Intent::Left | Intent::PrevTab => KeysEvent::PrevGroup,
            Intent::Right | Intent::NextTab => KeysEvent::NextGroup,
            Intent::PageUp => KeysEvent::PageUp,
            Intent::PageDown => KeysEvent::PageDown,
            Intent::First => KeysEvent::First,
            Intent::Last => KeysEvent::Last,
            Intent::Confirm => KeysEvent::Confirm,
            Intent::Delete => KeysEvent::Reset,
            Intent::Cancel | Intent::Help => KeysEvent::Cancel,
            _ => return Action::None,
        };
        let out = self.keys.apply(event);
        self.policy.mark_dirty();
        let cue = match out {
            KeysOutcome::None => return Action::None,
            KeysOutcome::Moved => UiCue::Cursor,
            KeysOutcome::Listening => UiCue::Confirm,
            KeysOutcome::Stopped => UiCue::Cancel,
            KeysOutcome::Fixed => UiCue::Error,
            KeysOutcome::Reset(id) => return Action::SetKey(id, None),
            KeysOutcome::Back => {
            self.pending_cues.push(UiCue::Cancel);
            if let Some(from) = self.help_from.take() {
                self.screen = from;
                self.policy.mark_dirty();
                return Action::None;
            }
            return self.return_from_subscreen();
            }
        };
        self.banner = None;
        self.pending_cues.push(cue);
        Action::None
    }

    fn apply_camp_event(&mut self, ev: CampEvent) -> Action {
        let Some(camp) = self.camp.as_mut() else {
            return Action::None;
        };
        let old_tab = camp.tab();
        let old_sel = camp.selected();
        let old_day = (camp.cal_view_year(), camp.cal_view_month(), camp.cal_selected_day());
        let old_line = camp.cal_line();
        let old_card = camp.stats().on_card();
        let old_detail = (camp.detail().is_open(), camp.detail().act(), camp.detail().asks());
        let old_question = camp.asks_to_remove();
        let old_wish = (camp.wished(), camp.chosen_screen().map(|s| s.name.clone()));
        match camp.apply(ev) {
            CampOutcome::Back => {
                self.pending_cues.push(UiCue::Cancel);
                self.leave()
            }
            CampOutcome::Run(cmd) => {
                let cue = match &cmd {
                    CampCommand::SetVolume(_)
                    | CampCommand::ToggleMute
                    | CampCommand::SetSinkVolume { .. }
                    | CampCommand::ToggleSinkMute(_)
                    | CampCommand::SetBrightness(_)
                    | CampCommand::SetScreenBrightness { .. }
                    | CampCommand::SetNight(_)
                    | CampCommand::SetBluetooth { .. }
                    | CampCommand::PairBluetooth(_)
                    | CampCommand::SetPowerProfile(_)
                    | CampCommand::SetWifi(_)
                    | CampCommand::SetWarp(_)
                    | CampCommand::SetConnectionActive { .. } => UiCue::ConfigSwitch,
                    CampCommand::TakeBackScreen => UiCue::Cancel,
                    _ => UiCue::Confirm,
                };
                self.pending_cues.push(cue);
                Action::RunCamp(cmd)
            }
            CampOutcome::None if camp.stats().on_card() != old_card || (old_card && camp.selected() != old_sel) => {
                self.pending_cues.push(match (old_card, camp.stats().on_card()) {
                    (false, _) => UiCue::Confirm,
                    (_, true) => UiCue::Page,
                    _ => UiCue::Cancel,
                });
                self.policy.mark_dirty();
                Action::None
            }
            CampOutcome::None if camp.detail().is_open() != old_detail.0 || (old_detail.0 && camp.selected() != old_sel) => {
                self.pending_cues.push(match (old_detail.0, camp.detail().is_open()) {
                    (false, _) => UiCue::Confirm,
                    (_, true) => UiCue::Page,
                    _ => UiCue::Cancel,
                });
                self.policy.mark_dirty();
                Action::None
            }
            CampOutcome::None => {
                let changed = camp.tab() != old_tab
                    || (camp.detail().is_open(), camp.detail().act(), camp.detail().asks()) != old_detail
                    || camp.cal_line() != old_line
                    || old_wish != (camp.wished(), camp.chosen_screen().map(|s| s.name.clone()))
                    || camp.selected() != old_sel
                    || (camp.cal_view_year(), camp.cal_view_month(), camp.cal_selected_day()) != old_day;
                if changed {
                    let cue = if camp.tab() != old_tab || camp.cal_view_month() != old_day.1 {
                        UiCue::Page
                    } else {
                        UiCue::Cursor
                    };
                    self.pending_cues.push(cue);
                    self.policy.mark_dirty();
                } else if camp.asks_to_remove() != old_question {
                    self.pending_cues.push(if ev == CampEvent::Back { UiCue::Cancel } else { UiCue::Cursor });
                    self.policy.mark_dirty();
                } else if camp.kind() == CampScreenKind::Commu && matches!(ev, CampEvent::Confirm | CampEvent::Delete | CampEvent::Back | CampEvent::Refresh) {
                    // A field opened, a question, or a word that something else is still running.
                    self.pending_cues.push(if ev == CampEvent::Back { UiCue::Cancel } else { UiCue::Cursor });
                    self.policy.mark_dirty();
                }
                Action::None
            }
        }
    }

    /// Keys while a password is typed. Those that would leave the row by accident do nothing.
    fn key_typing(&mut self, intent: Intent) -> Action {
        let Some(camp) = self.camp.as_mut() else { return Action::None };
        match intent {
            Intent::Text(t) => camp.type_text(&t),
            Intent::Backspace => camp.erase(false),
            Intent::ClearFilter | Intent::DeleteWord => camp.erase(true),
            Intent::NextTab | Intent::PrevTab => camp.show_password(),
            Intent::Confirm => return self.apply_camp_event(CampEvent::Confirm),
            Intent::Cancel => return self.apply_camp_event(CampEvent::Back),
            _ => return Action::None,
        }
        self.policy.mark_dirty();
        Action::None
    }

    fn key_camp(&mut self, intent: Intent) -> Action {
        let ev = match intent {
            Intent::Up => CampEvent::Up,
            Intent::Down => CampEvent::Down,
            Intent::Left => CampEvent::Left,
            Intent::Right => CampEvent::Right,
            Intent::NextTab => CampEvent::NextTab,
            Intent::PrevTab => CampEvent::PrevTab,
            Intent::PageUp => CampEvent::PageUp,
            Intent::PageDown => CampEvent::PageDown,
            Intent::First => CampEvent::First,
            Intent::Last => CampEvent::Last,
            Intent::JumpSlot(slot) => CampEvent::JumpSlot(slot),
            Intent::Confirm => CampEvent::Confirm,
            Intent::Mute => CampEvent::Mute,
            Intent::Info => CampEvent::Info,
            Intent::Cancel => CampEvent::Back,
            Intent::Refresh => CampEvent::Refresh,
            Intent::Delete => CampEvent::Delete,
            Intent::Backspace
            | Intent::Text(_)
            | Intent::QuickSearch
            | Intent::ClearFilter
            | Intent::Help
            | Intent::DeleteWord => return Action::None,
        };
        self.apply_camp_event(ev)
    }

    /// Moves Root hover selection only if `hit` differs from current `selection` (zero redundant redraws).
    pub fn hover_root(&mut self, hit: Option<RootEntry>, now: Instant) {
        if self.screen != Screen::Root {
            return;
        }
        if let Some(entry) = hit {
            if entry != self.selection {
                self.selection = entry;
                self.policy.mark_dirty();
                self.policy.mark_activity(now);
                self.pending_cues.push(UiCue::Cursor);
            }
        }
    }

    pub fn click_root(&mut self, hit: RootEntry, now: Instant) -> Action {
        self.policy.mark_activity(now);
        self.activate_root_entry(hit)
    }

    /// Moves Skill hover selection only if category or row actually changed.
    pub fn hover_skill(&mut self, hit: Option<SkillHit>, now: Instant) {
        if self.screen != Screen::Skill {
            return;
        }
        let Some(sk) = self.skill.as_mut() else { return };
        let clock = self.opened.map_or(0.0, |o| now.saturating_duration_since(o).as_secs_f32());
        match hit {
            Some(SkillHit::Category(c)) if c < sk.categories().len() && c != sk.category_index() => {
                if sk.preedit().is_some() {
                    self.needs_ime_reset = true;
                }
                let _ = sk.apply(SkillEvent::SelectCategory(c), clock);
                if sk.categories().len() > 1 {
                    self.pending_cues.push(UiCue::Page);
                }
                self.touch(now);
            }
            Some(SkillHit::Row(r)) if r < sk.visible().len() && sk.selected() != Some(r) => {
                let _ = sk.apply(SkillEvent::SelectIndex(r), clock);
                self.pending_cues.push(UiCue::Cursor);
                self.touch(now);
            }
            _ => {}
        }
    }

    pub fn click_skill(&mut self, hit: SkillHit, now: Instant) -> Action {
        match hit {
            SkillHit::Category(c) => {
                self.hover_skill(Some(SkillHit::Category(c)), now);
                Action::None
            }
            SkillHit::Row(r) => {
                self.hover_skill(Some(SkillHit::Row(r)), now);
                let Some(sk) = self.skill.as_mut() else {
                    return Action::None;
                };
                if sk.selected() != Some(r) {
                    return Action::None;
                }
                let clock = self.opened.map_or(0.0, |o| now.saturating_duration_since(o).as_secs_f32());
                match sk.apply(SkillEvent::Confirm, clock) {
                    SkillOutcome::Launch(id) => self.choose(id),
                    _ => Action::None,
                }
            }
        }
    }

    pub fn hover_system(&mut self, hit: Option<SystemHit>, now: Instant) {
        if self.screen != Screen::System {
            return;
        }
        let Some(sys) = self.system.as_mut() else { return };
        match (hit, sys.pending_confirm()) {
            (Some(SystemHit::ConfirmCancel), Some(p)) if p.choice != ConfirmChoice::Cancel => {
                let _ = sys.apply(SystemEvent::SetConfirmChoice(ConfirmChoice::Cancel));
                self.pending_cues.push(UiCue::Cursor);
                self.policy.mark_dirty();
                self.policy.mark_activity(now);
            }
            (Some(SystemHit::ConfirmOk), Some(p)) if p.choice != ConfirmChoice::Confirm => {
                let _ = sys.apply(SystemEvent::SetConfirmChoice(ConfirmChoice::Confirm));
                self.pending_cues.push(UiCue::Cursor);
                self.policy.mark_dirty();
                self.policy.mark_activity(now);
            }
            (Some(SystemHit::Entry(i)), None) if i < SYSTEM_ENTRIES.len() && i != sys.selected() => {
                let _ = sys.apply(SystemEvent::SelectIndex(i));
                self.pending_cues.push(UiCue::Cursor);
                self.policy.mark_dirty();
                self.policy.mark_activity(now);
            }
            _ => {}
        }
    }

    pub fn click_system(&mut self, hit: SystemHit, now: Instant) -> Action {
        if self.screen != Screen::System {
            return Action::None;
        }
        self.hover_system(Some(hit), now);
        self.policy.mark_activity(now);
        self.key_system(Intent::Confirm)
    }

    pub fn hover_config(&mut self, hit: Option<ConfigHit>, now: Instant) {
        if self.screen != Screen::Config {
            return;
        }
        let Some(cfg) = self.config.as_mut() else { return };
        // Inside, a page is opened by a click only: the pointer passes over their names on its way.
        let event = match hit {
            Some(ConfigHit::Choice(_, v)) => {
                if cfg.popup().iter().any(|p| p.0 == v && p.2) {
                    return;
                }
                ConfigEvent::Mark(v)
            }
            Some(ConfigHit::Row(i) | ConfigHit::Level(i, _) | ConfigHit::Press(i) | ConfigHit::Pick(i, _)) if !cfg.in_detail() || i != cfg.setting_row() => ConfigEvent::SelectRow(i),
            Some(ConfigHit::Group(i)) if !cfg.in_detail() && ConfigGroup::ALL.get(i).is_some_and(|g| *g != cfg.selected_group()) => ConfigEvent::SelectGroup(i),
            _ => return,
        };
        let _ = cfg.apply(event);
        self.pending_cues.push(UiCue::Cursor);
        self.policy.mark_dirty();
        self.policy.mark_activity(now);
    }

    pub fn click_config(&mut self, hit: ConfigHit, now: Instant) -> Action {
        if self.screen != Screen::Config {
            return Action::None;
        }
        let Some(cfg) = self.config.as_mut() else { return Action::None };
        self.policy.mark_activity(now);
        self.policy.mark_dirty();
        let event = match hit {
            ConfigHit::Group(i) => ConfigEvent::OpenGroup(i),
            ConfigHit::Row(i) => ConfigEvent::SelectRow(i),
            // Beside the open list: it closes, as with Esc.
            ConfigHit::Beside => return self.key_config(Intent::Cancel),
            ConfigHit::Press(i) => {
                let _ = cfg.apply(ConfigEvent::SelectRow(i));
                return self.key_config(Intent::Confirm);
            }
            ConfigHit::Pick(i, v) | ConfigHit::Choice(i, v) => return self.run_config(ConfigEvent::Pick(i, v), Intent::Confirm),
            ConfigHit::Level(i, at) => {
                self.dragging = Some(i);
                return self.run_config(ConfigEvent::SetLevel(i, at), Intent::Confirm);
            }
        };
        let _ = cfg.apply(event);
        self.pending_cues.push(UiCue::Cursor);
        Action::None
    }

    /// A key as the keyboard sent it. On the page of the keyboard letters are written in the field to try them, also
    /// those that move elsewhere.
    pub fn press(&mut self, keymap: &KeyMap, k: &KeyPress, mods: KeyMods, now: Instant) -> Action {
        let plain = !mods.ctrl && !mods.alt && !mods.logo;
        if let Some(text) = k.text.as_deref().filter(|t| plain && self.screen == Screen::Config && !t.is_empty() && !t.chars().any(char::is_control)) {
            if let Some(c) = self.config.as_mut().filter(|c| c.selected_group() == ConfigGroup::Keyboard && c.in_detail() && c.popup().is_empty()) {
                c.live.type_in(text);
                self.policy.mark_activity(now);
                self.policy.mark_dirty();
                return Action::None;
            }
        }
        let intent = keymap.intent_for(self.key_screen(), k, mods);
        self.key_at(intent, now)
    }

    /// The slider that is held goes to the pointer, however far above or below it that is; `None` when none is held.
    pub fn drag_config(&mut self, x: f32, now: Instant) -> Option<Action> {
        let row = self.dragging.filter(|_| self.screen == Screen::Config)?;
        let [from, _, w, _] = p3r_ui::config::layout::track_rect(0.0);
        self.policy.mark_activity(now);
        Some(self.run_config(ConfigEvent::SetLevel(row, ((x - from) / w).clamp(0.0, 1.0)), Intent::Right))
    }

    pub fn release_pointer(&mut self) {
        self.dragging = None;
    }

    /// Whether a held key goes on counting. Not while a new screen mode waits for an answer: the Enter that tried it,
    /// held a moment too long, would also keep a picture that nobody can see.
    pub fn takes_repeats(&self) -> bool {
        self.camp.as_ref().is_none_or(|c| c.trial().is_none() && !c.asks_again())
    }

    fn typing(&self) -> bool {
        matches!(self.screen, Screen::Camp(_)) && self.camp.as_ref().is_some_and(|c| c.typing())
    }

    /// The screen whose keys count. While a password is typed, letters are letters, as on the search screen.
    pub fn key_screen(&self) -> Screen {
        if self.typing() { Screen::Skill } else { self.screen }
    }

    /// A slow command has ended and the page itself says how: only the sound of a failure is left to make.
    pub fn told_by_page(&mut self, ok: bool) {
        if !ok {
            self.pending_cues.push(UiCue::Error);
        }
        self.policy.mark_dirty();
    }

    pub fn hover_camp(&mut self, hit: Option<CampHit>, now: Instant) {
        if !matches!(self.screen, Screen::Camp(_)) {
            return;
        }
        let Some(camp) = self.camp.as_mut().filter(|c| !c.typing()) else {
            return;
        };
        if let Some(CampHit::Act(n)) = hit {
            if n != camp.detail().act() {
                let _ = camp.apply(CampEvent::Choose(n));
                self.pending_cues.push(UiCue::Cursor);
                self.policy.mark_dirty();
                self.policy.mark_activity(now);
            }
        }
        if let Some(CampHit::Row(r)) = hit {
            if r < camp.row_count() && r != camp.selected() {
                let _ = camp.apply(CampEvent::SelectRow(r));
                // The cursor stays while a new screen mode waits for an answer.
                if camp.selected() == r {
                    self.pending_cues.push(UiCue::Cursor);
                    self.policy.mark_dirty();
                    self.policy.mark_activity(now);
                }
            }
        }
    }

    pub fn click_camp(&mut self, hit: CampHit, now: Instant) -> Action {
        if !matches!(self.screen, Screen::Camp(_)) {
            return Action::None;
        }
        self.policy.mark_activity(now);
        // Many people click twice. On Social Link the second click would answer a question or undo the first.
        let again = self.last_click.replace((hit, now)).is_some_and(|(h, t)| h == hit && now.saturating_duration_since(t) < DOUBLE_CLICK);
        if again && self.screen == Screen::Camp(CampScreenKind::Commu) {
            return Action::None;
        }
        match hit {
            CampHit::Tab(t) => self.apply_camp_event(CampEvent::SelectTab(t)),
            CampHit::Beside(n) => self.apply_camp_event(CampEvent::Choose(n)),
            CampHit::Turn(on) => self.apply_camp_event(if on { CampEvent::Right } else { CampEvent::Left }),
            CampHit::Act(n) => {
                // A second click is the answer to the question, so choosing the same one again must not take it back.
                if self.camp.as_ref().is_some_and(|c| c.detail().act() != n) {
                    let _ = self.apply_camp_event(CampEvent::Choose(n));
                }
                self.apply_camp_event(CampEvent::Confirm)
            }
            CampHit::Day(d) => self.apply_camp_event(CampEvent::SelectCalendarDay(d)),
            CampHit::Row(r) => {
                let _ = self.apply_camp_event(CampEvent::SelectRow(r));
                // A click beside the row that asks a question is not an answer to it.
                if self.camp.as_ref().is_some_and(|c| c.selected() != r) {
                    return Action::None;
                }
                self.apply_camp_event(CampEvent::Confirm)
            }
        }
    }

    pub fn scroll_active(&mut self, steps: i32, now: Instant) {
        if !self.visible() || steps == 0 || self.typing() || self.waits_for_keys() {
            return;
        }
        if self.screen == Screen::Camp(CampScreenKind::Calendar) {
            let intent = if steps > 0 { Intent::NextTab } else { Intent::PrevTab };
            let _ = self.key_at(Some(intent), now);
            return;
        }
        let count = steps.unsigned_abs().min(5);
        let intent = if steps > 0 { Intent::Down } else { Intent::Up };
        for _ in 0..count {
            let _ = self.key_at(Some(intent.clone()), now);
        }
    }
}
