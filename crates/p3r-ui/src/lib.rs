//! Menu scenes of the P3R desktop, described without any graphics API.
pub mod root;
pub use root::{root_scene, ColourOrder, RootBindings, RootData, RootEntry, RootParams, RootScene, SceneError, SceneItem, SceneVertex};

pub mod skill;
pub use skill::{categories_from, skill_scene, AppRef, Category, Crosshair, CrosshairParams, SkillData, SkillEvent, SkillOutcome, SkillScene, SkillState, TextRun};
