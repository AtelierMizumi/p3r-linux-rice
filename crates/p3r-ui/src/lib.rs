//! Menu scenes of the P3R desktop, described without any graphics API.
pub mod root;
pub use root::{
    evaluate_anim_frames, root_scene, root_vfx_scene, ColourOrder, RootAnimClock, RootBindings,
    RootCursorAnim, RootData, RootEntry, RootParams, RootScene, RootSpritePlacement,
    RootStatusText, RootVfxSpec, SceneError, SceneItem, SceneVertex, ROOT_CMD_FG_SPRITE,
    ROOT_CRISP_SPRITES, ROOT_LINE_FG_SPRITE, ROOT_SUITEKI_FRAMES, ROOT_SUITEKI_START,
};

pub mod art;
pub use art::{plg_shape, Art, IconAt, Piece, SpriteAt, ICON_SIDE};
mod camp_art;
pub mod skill;
pub use skill::{
    categories_from, delete_last_word, fuzzy_score, skill_scene, AppRef, Category, Crosshair,
    CrosshairParams, SkillData, SkillEvent, SkillOutcome, SkillScene, SkillState, TextRun,
};

pub mod system;
pub use system::{system_scene, ConfirmChoice, PendingConfirm, SystemData, SystemEntry, SystemEntryKind, SystemEvent, SystemOutcome, SystemParams, SystemScene, SystemState, SYSTEM_ENTRIES};

pub mod config;
pub use config::{config_scene, shortcuts_scene, ConfigCommand, ConfigData, ConfigEvent, ConfigGroup, ConfigOutcome, ConfigScene, ConfigState};
pub mod camp;
pub use camp::{camp_scene, CampCommand, CampEvent, CampOutcome, CampScene, CampScreenKind, CampSnapshot, CampState};
pub use p3r_actions::settings::MotionMode;
