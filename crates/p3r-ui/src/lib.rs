//! Menu scenes of the P3R desktop, described without any graphics API.
pub mod root;
pub use root::{
    evaluate_anim_frames, root_scene, root_vfx_scene, ColourOrder, RootAnimClock, RootBindings,
    RootCursorAnim, RootData, RootEntry, RootParams, RootScene, RootSpritePlacement,
    RootStatusText, RootVfxSpec, SceneError, SceneItem, SceneVertex, ROOT_CRISP_SPRITES,
};

pub mod art;
pub mod keys;
mod letters;
pub use art::{plg_shape, Art, IconAt, PartyPicture, PictureAt, Piece, SpriteAt, Word, ICON_SIDE};
mod camp_art;
pub mod skill;
pub use skill::{
    categories_from, delete_last_word, fuzzy_score, skill_scene, AppRef, Category, Crosshair,
    CrosshairParams, SkillData, SkillEvent, SkillOutcome, SkillScene, SkillState, TextRun,
};

pub mod system;
pub use system::{system_scene, ConfirmChoice, PendingConfirm, SystemData, SystemEntry, SystemEntryKind, SystemEvent, SystemOutcome, SystemParams, SystemState, SYSTEM_ENTRIES};

pub mod config;
mod config_front;
pub mod config_preview;
pub use keys::{key_group_at, key_row_at, shortcuts_scene, KeyRow, KeysEvent, KeysOutcome, KeysState};
pub use config_preview::{warm_white, Live, BARS};
pub use config::{config_scene, ConfigCommand, ConfigEvent, ConfigGroup, ConfigOutcome, ConfigState};
pub mod camp;
mod links;
pub mod thing;
mod thing_art;
pub use thing_art::{beside_at, beside_rect, item_act_rect, FLASH_SECONDS, FRAME};
pub mod item_icon;
pub mod detail;
pub mod stats;
mod detail_art;
mod quest_art;
pub use detail_art::{act_rect, turn_at};
pub use quest_art::{quest_act_rect, quest_turn_at};
mod stats_art;
pub use stats_art::{ease_out, neighbour_at, MEMBERS, SHEET_ANGLE};
mod shared;
pub use shared::Shared;
pub use camp::{camp_scene, CampCommand, CampEvent, CampOutcome, CampScene, CampScreenKind, CampSnapshot, CampState, DisplayRow};
pub use p3r_actions::settings::MotionMode;
