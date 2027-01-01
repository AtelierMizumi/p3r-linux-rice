pub mod device;
pub mod target;
pub use target::{OffscreenTarget, Renderer};
pub use device::{enumerate, select_device, DeviceInfo, DeviceKind, Policy, SelectError};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RenderError {
    #[error("vulkan: {0}")]
    Vulkan(String),
    #[error(transparent)]
    Select(#[from] SelectError),
    #[error("no vulkan loader or device: {0}")]
    NoLoader(String),
    #[error("invalid shader: {0}")]
    ShaderInvalid(String),
}
pub mod shader;
pub use shader::SpirvModule;
pub mod mesh_gpu;
pub mod cbuffers;
pub mod skinned;
pub use skinned::{Cull, RenderedImage, SkinnedDraw};
pub mod ui_pass;
pub use ui_pass::{Blend, FLAT_U, KeptUi, StencilMode, UiItem, UiVertex};
pub mod present;
pub mod text;
pub(crate) mod vk_util;
pub mod backdrop_pass;
pub use backdrop_pass::{tone_range, ToneRange, BackdropParams, BackdropPass, BackdropTextures, BACKDROP_FINAL_UI_ID};
pub mod camp_light;
pub mod hero_pass;
pub use hero_pass::{CardPose, GlassFace, HeroAssets, HeroBlitParams, HeroCamera, HeroPass, PersonaLight, PersonaSkin, supersample_for, HERO_FINAL_UI_ID};
