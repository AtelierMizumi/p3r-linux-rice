//! Persistent Vulkan 3D render pass for Makoto Yuki (`PC0051`) in Camp menus:
//! 4x MSAA cel-shaded toon + distance-scaled ink outline -> resolve -> `chara_blit` (`RT_HeroFinal`),
//! plus exact skeletal bone-to-canvas projection for Evoker crosshair alignment.
use crate::camp_light::ShardWindow;
use crate::vk_util::{
    image_barrier, shader_module, submit_flying, upload_texture_2d, vk_err, Flew, OwnedBuffer,
    OwnedImage,
};
use crate::{RenderError, Renderer};
use ash::vk;
use glam::{EulerRot, Mat4, Quat, Vec3, Vec4};
use p3r_data::{
    bone_worlds, pose_at, CampCameraRow, CampCharaLookAdjustEntry, Clip, MaterialInstance, Pack,
    SkinnedMesh, Texture,
};
use std::collections::{BTreeMap, HashMap};

pub const HERO_FINAL_UI_ID: u64 = (1 << 61) | 1;

const MODELS: &str = "Xrd777/Characters/Player/PC0051/Models";
const COMMON_TEXTURES: &str = "Xrd777/Characters/Common/Textures";
const EXCLUDED_BONES: &str = "Jnt_C_AttachRoot";
const STATUS_TEXTURES: &str = "Xrd777/UI/Camp/Status/Textures";
/// The picture inside the broken glass, and the material of the black polygon it is painted on.
const GLASS_FACE: &str = "T_UI_Camp_Status_Character_Glass_0001";
const GLASS_MATERIAL: &str = "_C002_01_";
const CM_PER_M: f32 = 100.0;
const CAMP_FOV_H_DEG: f32 = 37.35;
const MAX_BONES_PER_MESH: usize = 256;

const TOON_VERT: &[u8] = include_bytes!("../shaders/chara_toon.vert.spv");
const TOON_FRAG: &[u8] = include_bytes!("../shaders/chara_toon.frag.spv");
const OUTLINE_VERT: &[u8] = include_bytes!("../shaders/chara_outline.vert.spv");
const OUTLINE_FRAG: &[u8] = include_bytes!("../shaders/chara_outline.frag.spv");
const FULLSCREEN_VERT: &[u8] = include_bytes!("../shaders/fullscreen.vert.spv");
const BLIT_FRAG: &[u8] = include_bytes!("../shaders/chara_blit.frag.spv");

fn data_err(e: impl std::fmt::Display) -> RenderError {
    RenderError::Vulkan(format!("hero assets: {e}"))
}

fn bytes_of<T: Copy>(v: &T) -> &[u8] {
    unsafe { std::slice::from_raw_parts((v as *const T) as *const u8, std::mem::size_of::<T>()) }
}

pub(crate) fn slice_bytes<T: Copy>(s: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(s.as_ptr() as *const u8, std::mem::size_of_val(s)) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShaderMode {
    CaBaOp,
    CaRtOp,
    CaFiOp,
    CaEyOp,
    /// The tarot card: its picture without any light on it.
    Card,
    /// A Persona, `MB_CH_SiBaMkPs`.
    Persona,
    /// The other side of the card: one of the pictures in a sheet of them.
    CardFront,
}

/// Names the tarot card and the Personas get for their one material.
const CARD_MATERIAL: &str = "Soul_Card";
const CARD_FRONT_MATERIAL: &str = "Soul_Card_Front";
const PERSONA_MATERIAL: &str = "Soul_Persona";

impl ShaderMode {
    fn from_material_name(name: &str, inst: &MaterialInstance) -> Self {
        if name == CARD_MATERIAL {
            Self::Card
        } else if name == CARD_FRONT_MATERIAL {
            Self::CardFront
        } else if name == PERSONA_MATERIAL {
            Self::Persona
        } else if name.contains("OlOp") {
            Self::CaFiOp
        } else if name.contains("CaEyOp") || name.contains("EyBaMk") {
            Self::CaEyOp
        } else if name.contains("CaRtOp") || inst.parent.contains("CaRtOp") {
            Self::CaRtOp
        } else if name.contains("CaFiOp") || inst.parent.contains("CaFiOp") {
            Self::CaFiOp
        } else {
            Self::CaBaOp
        }
    }

    fn as_f32(self) -> f32 {
        match self {
            Self::CaBaOp => 0.0,
            Self::CaRtOp => 1.0,
            Self::CaFiOp => 2.0,
            Self::CaEyOp => 3.0, // 4 is the broken glass of Status
            Self::Card => 5.0,
            Self::Persona => 6.0,
            Self::CardFront => 7.0,
        }
    }
}

pub struct HeroSectionAsset {
    pub material: String,
    pub indices: Vec<u32>,
}

pub struct HeroMeshAsset {
    pub name: String,
    pub mesh: SkinnedMesh,
    pub sections: Vec<HeroSectionAsset>,
    /// The ways the card moves by itself, as numbered in [`CardPose`]. Empty for the other parts, which move with Makoto.
    pub own_clips: Vec<Clip>,
}

pub struct HeroAssets {
    pub meshes: Vec<HeroMeshAsset>,
    pub materials: BTreeMap<String, MaterialInstance>,
    pub textures: BTreeMap<String, Texture>,
    pub outline_material: Option<MaterialInstance>,
    /// Faces for the broken glass, under each other in one picture.
    pub faces: usize,
}

/// Columns and rows of the sheet of fronts.
pub const CARD_SHEET: [usize; 2] = [7, 3];
/// The part of the texture the front shows from left to right; from top to bottom it is all of it.
const CARD_U: [f32; 2] = [0.15, 0.85];

/// How the tarot card is held.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardPose {
    /// Which of its clips it begins with and which one goes on after that.
    pub clips: [usize; 2],
    /// Seconds since the first of them began.
    pub t: f32,
    /// Which front it has.
    pub front: usize,
    /// Turned about its long axis, in radians.
    pub spin: f32,
}

impl CardPose {
    /// In his hand, its back to the viewer.
    pub fn held(t: f32) -> Self {
        Self { clips: [0, 1], t, front: 0, spin: 0.0 }
    }
}

/// One picture for the whole mesh.
fn painted(name: &str, material: &str, mesh: SkinnedMesh, own_clips: Vec<Clip>) -> (HeroMeshAsset, MaterialInstance) {
    let sections = vec![HeroSectionAsset { material: material.into(), indices: mesh.indices.clone() }];
    let inst = MaterialInstance {
        name: material.into(),
        parent: String::new(),
        scalars: BTreeMap::new(),
        colors: BTreeMap::new(),
        textures: [("ColorTex".to_string(), material.to_string())].into(),
        shading_model: None,
    };
    (HeroMeshAsset { name: name.into(), mesh, sections, own_clips }, inst)
}

fn find_tex(pack: &Pack, name: &str) -> Result<Option<Texture>, RenderError> {
    for dir in [MODELS, COMMON_TEXTURES, STATUS_TEXTURES] {
        let png_id = format!("{dir}/{name}.png");
        if pack.entry(&png_id).is_some() {
            let png = pack.read(&png_id).map_err(data_err)?;
            let meta = pack.read(&format!("{dir}/{name}.tex.json")).map_err(data_err)?;
            return Ok(Some(Texture::from_png_and_meta(&png, &meta).map_err(data_err)?));
        }
    }
    Ok(None)
}

fn visible_section_indices(mesh: &SkinnedMesh, first: u32, count: u32) -> Vec<u32> {
    let excluded: Vec<bool> = mesh
        .bones
        .iter()
        .map(|b| b.name.starts_with(EXCLUDED_BONES))
        .collect();
    let is_excluded = |v: u32| {
        (0..4).any(|k| {
            let j = mesh.joints[v as usize][k] as usize;
            mesh.weights[v as usize][k] >= 0.5 && excluded.get(j).copied().unwrap_or(false)
        })
    };
    let slice = &mesh.indices[first as usize..(first + count) as usize];
    let mut out = Vec::with_capacity(slice.len());
    for tri in slice.chunks_exact(3) {
        if !tri.iter().any(|&v| is_excluded(v)) {
            out.extend_from_slice(tri);
        }
    }
    out
}

/// The three pictures of a Persona's material.
pub struct PersonaSkin {
    /// `ColorTex`: alpha is the shade painted by hand.
    pub color: Texture,
    /// `ShadowColorTex`: what the colour is multiplied with in the shade.
    pub shade: Texture,
    /// `MaskTex_A`, linear: rim light, gloss, strength of the gloss.
    pub mask: Texture,
}

/// The `Environment` of a row of `PersonaListLayoutDataAsset`. Colours are linear.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PersonaLight {
    /// Towards the light, in view space.
    pub direction: [f32; 3],
    pub light: [f32; 3],
    pub shadow: [f32; 3],
    pub high: [f32; 3],
    pub rim: [f32; 3],
    /// `RimHiLightBias`: how far the bright edge is turned towards the light.
    pub high_bias: f32,
}

impl HeroAssets {
    /// A Persona, to stand on the stage alone.
    pub fn persona(mesh: SkinnedMesh, skin: PersonaSkin, light: PersonaLight) -> Self {
        let (mesh, mut material) = painted("persona", PERSONA_MATERIAL, mesh, Vec::new());
        let mut textures = BTreeMap::new();
        for (slot, picture) in [("ColorTex", skin.color), ("ShadowColorTex", skin.shade), ("MaskTex_A", skin.mask)] {
            material.textures.insert(slot.into(), slot.into());
            textures.insert(slot.to_string(), picture);
        }
        let l = light;
        for (name, [r, g, b]) in [("DirectionalLight", l.direction), ("LightColor", l.light), ("ShadowColor", l.shadow), ("HiLightColor", l.high), ("RimLightColor", l.rim)] {
            material.colors.insert(name.into(), [r, g, b, 0.0]);
        }
        material.scalars.insert("RimHiLightBias".into(), l.high_bias);
        Self { meshes: vec![mesh], materials: [(PERSONA_MATERIAL.to_string(), material)].into(), textures, outline_material: None, faces: 0 }
    }

    /// Puts the tarot card in his hand. It is drawn where [`HeroCamera::card`] asks for it.
    ///
    /// `clips`: how it comes up and how it goes on, then, for the page of one link, how it leaves the hand, how it goes on
    /// there and how it comes back. `fronts` is a sheet of [`CARD_SHEET`] pictures.
    pub fn add_card(&mut self, mesh: SkinnedMesh, picture: Texture, fronts: Option<Texture>, clips: Vec<Clip>) {
        let front = mesh.sections.iter().find(|s| s.material == "M_Front").map(|s| (s.first_index as usize, s.index_count as usize));
        let (mut mesh, material) = painted("card", CARD_MATERIAL, mesh, clips);
        if let (Some(sheet), Some((first, count))) = (fronts, front) {
            let indices: Vec<u32> = mesh.sections[0].indices.drain(first..first + count).collect();
            mesh.sections.push(HeroSectionAsset { material: CARD_FRONT_MATERIAL.into(), indices });
            let mut m = material.clone();
            m.name = CARD_FRONT_MATERIAL.into();
            m.textures = [("ColorTex".to_string(), CARD_FRONT_MATERIAL.to_string())].into();
            self.materials.insert(CARD_FRONT_MATERIAL.into(), m);
            self.textures.insert(CARD_FRONT_MATERIAL.into(), sheet);
        }
        self.meshes.push(mesh);
        self.materials.insert(CARD_MATERIAL.into(), material);
        self.textures.insert(CARD_MATERIAL.into(), picture);
    }

    /// Loads Makoto (`PC0051`) meshes (`C002`, `F000`, `H000`), Camp material instances, and textures.
    pub fn load(pack: &Pack) -> Result<Self, RenderError> {
        let mut meshes = Vec::with_capacity(3);
        let mut materials = BTreeMap::new();
        let mut textures = BTreeMap::new();

        for part in ["C002", "F000", "H000"] {
            let glb = pack
                .read(&format!("{MODELS}/SK_PC0051_{part}.glb"))
                .map_err(data_err)?;
            let mesh = SkinnedMesh::from_glb(&glb).map_err(data_err)?;
            let mut sections = Vec::new();
            for sec in &mesh.sections {
                let indices = visible_section_indices(&mesh, sec.first_index, sec.index_count);
                if indices.is_empty() {
                    continue;
                }
                if !materials.contains_key(&sec.material) {
                    let sm_id = format!("{MODELS}/{}/shadermap.json", sec.material);
                    let inst_id = format!("{MODELS}/{}.json", sec.material);
                    if pack.entry(&sm_id).is_some() && pack.entry(&inst_id).is_some() {
                        let inst = MaterialInstance::from_json(
                            &pack.read(&sm_id).map_err(data_err)?,
                            &pack.read(&inst_id).map_err(data_err)?,
                        )
                        .map_err(data_err)?;
                        for tex_name in inst.textures.values() {
                            if !textures.contains_key(tex_name) {
                                if let Some(t) = find_tex(pack, tex_name)? {
                                    textures.insert(tex_name.clone(), t);
                                }
                            }
                        }
                        materials.insert(sec.material.clone(), inst);
                    }
                }
                sections.push(HeroSectionAsset {
                    material: sec.material.clone(),
                    indices,
                });
            }
            meshes.push(HeroMeshAsset {
                name: part.to_string(),
                mesh,
                sections,
                own_clips: Vec::new(),
            });
        }

        // Ensure standard PC0051 color textures are loaded even if referenced indirectly.
        for fallback in [
            "T_PC0051_C002_00_Col",
            "T_PC0051_F000_00_Col",
            "T_PC0051_E000_00_Col",
            "T_CH_White_00_Col",
            "T_CH_Black_00_Col",
            // Absent from older packs: the glass then stays black.
            GLASS_FACE,
        ] {
            if !textures.contains_key(fallback) {
                if let Some(t) = find_tex(pack, fallback)? {
                    textures.insert(fallback.to_string(), t);
                }
            }
        }

        let faces = stack_faces(pack, &mut textures)?;

        let outline_material = {
            let sm_id = format!("{MODELS}/MI_PC0051_OlOpCamp/shadermap.json");
            let inst_id = format!("{MODELS}/MI_PC0051_OlOpCamp.json");
            if pack.entry(&sm_id).is_some() && pack.entry(&inst_id).is_some() {
                Some(
                    MaterialInstance::from_json(
                        &pack.read(&sm_id).map_err(data_err)?,
                        &pack.read(&inst_id).map_err(data_err)?,
                    )
                    .map_err(data_err)?,
                )
            } else {
                None
            }
        };

        Ok(Self {
            meshes,
            materials,
            textures,
            outline_material,
            faces,
        })
    }
}

/// Puts the faces for the glass under each other in the place of the first. Returns how many there are.
fn stack_faces(pack: &Pack, textures: &mut BTreeMap<String, Texture>) -> Result<usize, RenderError> {
    let Some(first) = textures.get_mut(GLASS_FACE) else { return Ok(0) };
    let mut n = 1;
    while let Some(t) = find_tex(pack, &format!("{}{:04}", GLASS_FACE.trim_end_matches("0001"), n + 1))? {
        if (t.width, t.height * n as u32) != (first.width, first.height) {
            break;
        }
        first.rgba8.extend(t.rgba8);
        first.height += t.height;
        n += 1;
    }
    Ok(n)
}

/// The face in the broken glass of the Status screen. White runs over the old one from the right, then the new one comes
/// out of the white the same way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassFace {
    /// Counted from 0, in the order of the game's pictures. One the pack lacks is the protagonist.
    pub who: usize,
    /// 0 to 1: how far the white has run.
    pub white: f32,
    /// 0 to 1: how far the face has come out of it again.
    pub shown: f32,
}

impl Default for GlassFace {
    fn default() -> Self {
        Self { who: 0, white: 0.0, shown: 1.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeroCamera {
    pub fov_h_deg: f32,
    pub camera_pos: Vec3,
    pub camera_rot_deg: [f32; 3],
    pub chara_pos: Vec3,
    pub chara_rot_deg: [f32; 3],
    /// Added to the direction towards the camera, in view space (see [`camp_light_offset`]).
    pub light_offset_view: Vec3,
    pub contour: Option<OutlineParams>,
    /// The Status screen, where the broken glass shows a face.
    pub glass_face: bool,
    /// Whose face it is, and how far it has changed from another one.
    pub face: GlassFace,
    /// The tarot card, where he has one.
    pub card: Option<CardPose>,
}

impl Default for HeroCamera {
    fn default() -> Self {
        Self {
            fov_h_deg: CAMP_FOV_H_DEG,
            camera_pos: Vec3::ZERO,
            camera_rot_deg: [0.0; 3],
            chara_pos: Vec3::ZERO,
            chara_rot_deg: [0.0; 3],
            light_offset_view: camp_light_offset("Top"),
            contour: camp_contour("Top"),
            glass_face: false,
            face: GlassFace::default(),
            card: None,
        }
    }
}

impl HeroCamera {
    pub fn from_camp_row(row: &CampCameraRow, screen: &str) -> Self {
        Self {
            fov_h_deg: CAMP_FOV_H_DEG,
            camera_pos: Vec3::new(
                row.camera_pos[0] / CM_PER_M,
                row.camera_pos[2] / CM_PER_M,
                -row.camera_pos[1] / CM_PER_M,
            ),
            camera_rot_deg: [row.camera_rot[0], row.camera_rot[1], row.camera_rot[2]],
            chara_pos: Vec3::new(
                row.chara_pos[0] / CM_PER_M,
                row.chara_pos[2] / CM_PER_M,
                -row.chara_pos[1] / CM_PER_M,
            ),
            chara_rot_deg: [row.chara_rot[0], row.chara_rot[1], row.chara_rot[2]],
            light_offset_view: camp_light_offset(screen),
            contour: camp_contour(screen),
            glass_face: screen == "Status",
            face: GlassFace::default(),
            card: None,
        }
    }

    pub fn view_matrix(&self) -> Mat4 {
        let rot = Quat::from_euler(
            EulerRot::XYZ,
            self.camera_rot_deg[0].to_radians(),
            (-self.camera_rot_deg[1]).to_radians(),
            self.camera_rot_deg[2].to_radians(),
        );
        Mat4::from_rotation_translation(rot, self.camera_pos).inverse()
    }

    pub fn chara_world(&self) -> Mat4 {
        let rot = Quat::from_euler(
            EulerRot::XYZ,
            self.chara_rot_deg[0].to_radians(),
            (-self.chara_rot_deg[1]).to_radians(),
            self.chara_rot_deg[2].to_radians(),
        );
        Mat4::from_rotation_translation(rot, self.chara_pos)
    }

    pub fn proj_matrix(&self, extent: (u32, u32)) -> Mat4 {
        let aspect = (extent.0.max(1) as f32) / (extent.1.max(1) as f32);
        // The angle is that of a 16:9 picture. Such a picture, as large as it fits, stands in the middle of the screen with
        // the menu drawn on it: on a wider screen he must not grow, on a narrower one not shrink away from it.
        let fov_y = 2.0 * ((self.fov_h_deg.to_radians() * 0.5).tan() / aspect.min(16.0 / 9.0)).atan();
        Mat4::perspective_rh(fov_y, aspect, 0.05, 50.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeroBlitParams {
    pub shadow_offset_px: [f32; 2],
    pub shadow_color: [f32; 3],
    pub shadow_opacity: f32,
    pub clip_top_x: f32,
    pub clip_bot_x: f32,
    pub clip_feather: f32,
    pub mask_strength: f32,
    /// 1 draws the whole figure as the flat dark silhouette of the Item screen.
    pub silhouette: f32,
}

impl Default for HeroBlitParams {
    fn default() -> Self {
        Self {
            shadow_offset_px: [18.0, 12.0],
            shadow_color: [0.008, 0.032, 0.14],
            // None: a copy of the whole figure behind him also draws the parts that are meant to vanish into the water.
            shadow_opacity: 0.0,
            clip_top_x: 1.0,
            clip_bot_x: 1.0,
            clip_feather: 0.015,
            mask_strength: 0.0,
            silhouette: 0.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct HeroVertex {
    pos: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    joints: [u32; 4],
    weights: [f32; 4],
    /// Share of the line width drawn here (see [`outline_weights`]); of a Persona how much of its edge is ink.
    line: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FrameUbo {
    view_proj: [[f32; 4]; 4],
    view: [[f32; 4]; 4],
    chara_world: [[f32; 4]; 4],
    light_offset_view: [f32; 4],
    camera_pos: [f32; 4],
    viewport_and_px: [f32; 4],
    glass: ShardWindow,
    face: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MaterialUbo {
    light_color: [f32; 4],
    shadow_color: [f32; 4],
    fill_color: [f32; 4],
    shadow2_color: [f32; 4],
    toon: [f32; 4],
    rim_and_bg: [f32; 4],
    grad_a: [f32; 4],
    grad_b: [f32; 4],
    sphere_color: [f32; 4],
    sphere_params: [f32; 4],
    extra: [f32; 4],
}

/// The model carries its own contour: a hull with inverted faces around the shirt and the face only. Hair, jacket and
/// accessories have none, so nothing else may be drawn as a line.
pub fn is_outline_material(name: &str) -> bool {
    name.contains("OlOp")
}

/// `DT_CampParamCommon` `LightVecOfs<screen>`: the light sits at the camera, moved by this much in view space
/// (converted to X right, Y up, looking down -Z). The table is not in the asset pack, so the rows are kept here.
pub fn camp_light_offset(screen: &str) -> Vec3 {
    let [r, g, b] = match screen {
        "Top" => [0.019, 0.2, 0.8],
        "Skill" => [0.924983, -1.822039, -3.102031],
        "Equip" => [-2.6272, 0.720352, -9.75043],
        "Status" => [0.030713, 1.0, 0.029557],
        "Quest" => [1.6, 0.9, -0.3],
        "Commu" => [359.74295, 36.61006, -132.63817],
        "System" | "Config" => [0.285715, 0.899283, -0.304762], // Config has no row of its own
        _ => [0.0; 3], // Item, Persona and Calendar carry zeros
    };
    Vec3::new(r, g, -b)
}

/// Contour of one screen: `DT_CampParamCommon` `Edit_<screen>_FillColor/Near/Far` (linear colour, centimetres). `None`
/// leaves the values of the outline material.
pub fn camp_contour(screen: &str) -> Option<OutlineParams> {
    let (color_linear, near, far) = match screen {
        // The table says [0.332, 0.543, 0.807]; the game multiplies it further. This is the line itself, sRGB
        // (94, 126, 153): drawn at the size of the Root footage it is as dark as the line on the white neck there.
        "Top" => ([0.112, 0.209, 0.319], 0.08, 0.65),
        // The table says [0.079888, 0.103164, 0.161458] and the footage shows just that, (20, 26, 41), round the evoker.
        "Skill" => ([0.00718, 0.010521, 0.02234], 0.09, 0.6),
        "Item" => ([0.027746, 0.082817, 0.255208], 0.06, 0.1),
        "Equip" => ([0.572086, 0.666188, 0.791667], 0.18, 0.1),
        "Status" => ([0.594618, 0.639159, 0.713542], 0.07, 0.1),
        "Quest" => ([0.230578, 0.350557, 0.651042], 0.1, 0.1),
        "Commu" => ([0.052084, 0.638404, 0.666667], 0.001, 1.3),
        "System" => ([0.0, 0.222931, 0.78125], 0.1, 0.45),
        "Config" => ([0.390784, 0.441357, 0.568], 0.1, 0.1),
        _ => return None,
    };
    Some(OutlineParams { color_linear, near_width_m: near / CM_PER_M, far_width_m: far / CM_PER_M })
}

/// Outline colour and widths exactly as `MI_PC0051_OlOpCamp` carries them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutlineParams {
    /// `FillColor` rgb (linear, as stored in the material).
    pub color_linear: [f32; 3],
    /// `LineWidthNear`, converted from centimetres to metres.
    pub near_width_m: f32,
    /// `LineWidthFar`, converted from centimetres to metres.
    pub far_width_m: f32,
}

/// Reads the outline parameters from the extracted outline material. A missing parameter is
/// an error naming it; nothing is defaulted and no minimum width is imposed.
pub fn outline_params(m: &MaterialInstance) -> Result<OutlineParams, RenderError> {
    let missing = |name: &str| data_err(format!("{}: missing outline parameter {name}", m.name));
    let fc = m.colors.get("FillColor").copied().ok_or_else(|| missing("FillColor"))?;
    let near = m.scalars.get("LineWidthNear").copied().ok_or_else(|| missing("LineWidthNear"))?;
    let far = m.scalars.get("LineWidthFar").copied().ok_or_else(|| missing("LineWidthFar"))?;
    Ok(OutlineParams {
        color_linear: [fc[0], fc[1], fc[2]],
        near_width_m: near / CM_PER_M,
        far_width_m: far / CM_PER_M,
    })
}

/// Share of the way from the near to the far width gained per metre of depth, for a horizontal view angle. From the
/// game's vertex shader (`MB_CH_OlOpCamp`): clamp(depth in cm * 4 / (1000 pi) * half the view angle, 0, 1).
pub fn outline_far_per_metre(fov_h_deg: f32) -> f32 {
    CM_PER_M * 4.0 / (1000.0 * std::f32::consts::PI) * (fov_h_deg.to_radians() * 0.5)
}

/// Share of the line width at each vertex: twice the red of its colour. The artists painted the lips and other inner
/// folds black, which leaves them without a line. (The shader also adds
/// 0.2 * 0.2 * terms of the view and the light, at most 3% of a full line: left out.)
pub fn outline_weights(colors: &[[f32; 4]], vertices: usize) -> Result<Vec<f32>, RenderError> {
    if colors.len() != vertices {
        return Err(data_err(format!("outline mesh: {} values of _UE_COLOR_0 for {vertices} vertices", colors.len())));
    }
    Ok(colors.iter().map(|c| c[0] * 2.0).collect())
}

#[repr(C)]
#[derive(Clone, Copy)]
struct OutlinePush {
    line_color_and_near: [f32; 4],
    far_and_sign: [f32; 4],
}

impl OutlinePush {
    fn new(p: OutlineParams, fov_h_deg: f32) -> Self {
        let [r, g, b] = p.color_linear;
        // The hull's normals point inwards, so a negative width makes it larger.
        Self {
            line_color_and_near: [r, g, b, p.near_width_m],
            far_and_sign: [p.far_width_m, -1.0, outline_far_per_metre(fov_h_deg), 0.0],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct BlitPush {
    viewport_size: [f32; 2],
    shadow_offset_px: [f32; 2],
    shadow_color_opacity: [f32; 4],
    clip_top_x: f32,
    clip_bot_x: f32,
    clip_feather: f32,
    mask_strength: f32,
    silhouette: f32,
}

struct GpuSection {
    ibuf: OwnedBuffer,
    index_count: u32,
    mat_idx: usize,
    is_outline: bool,
}

struct GpuMesh {
    vbuf: OwnedBuffer,
    bones_ssbo: OwnedBuffer,
    set0: vk::DescriptorSet,
    bone_count: usize,
    sections: Vec<GpuSection>,
    own_clips: bool,
}

/// Everything of one character on the GPU.
struct Figure {
    pool: vk::DescriptorPool,
    textures: Vec<OwnedImage>,
    materials: Vec<GpuMaterial>,
    meshes: Vec<GpuMesh>,
    outline: Option<OutlineParams>,
    bound_backdrop_view: Option<vk::ImageView>,
}

/// What every [`Figure`] is hung on.
struct Rig {
    set0_layout: vk::DescriptorSetLayout,
    set1_layout: vk::DescriptorSetLayout,
    clamp_sampler: vk::Sampler,
    repeat_sampler: vk::Sampler,
    white: vk::ImageView,
    backdrop: vk::ImageView,
    glass: vk::ImageView,
    frame_ubo: vk::Buffer,
}

struct GpuMaterial {
    ubo: OwnedBuffer,
    set1: vk::DescriptorSet,
    base: MaterialUboData,
}

#[derive(Clone)]
struct MaterialUboData {
    light_color: [f32; 4],
    shadow_color: [f32; 4],
    fill_color: [f32; 4],
    shadow2_color: [f32; 4],
    toon: [f32; 4],
    mode: ShaderMode,
    has_color_tex: f32,
    has_shadow_tex: f32,
    glass: bool,
    /// Middle and half size of a Persona as it was modelled.
    size: Option<[Vec3; 2]>,
}

fn box_of(m: &SkinnedMesh) -> [Vec3; 2] {
    let all = || m.positions.iter().map(|p| Vec3::from(*p));
    let (low, high) = (all().reduce(Vec3::min).unwrap_or_default(), all().reduce(Vec3::max).unwrap_or_default());
    [(low + high) * 0.5, (high - low) * 0.5]
}

pub struct HeroPass<'r> {
    r: &'r Renderer,
    flew: Flew,
    clamp_sampler: vk::Sampler,
    repeat_sampler: vk::Sampler,
    pool: vk::DescriptorPool,
    set0_layout: vk::DescriptorSetLayout,
    set1_layout: vk::DescriptorSetLayout,
    toon_layout: vk::PipelineLayout,
    toon_pipe: vk::Pipeline,
    outline_layout: vk::PipelineLayout,
    outline_pipe: vk::Pipeline,
    blit_set_layout: vk::DescriptorSetLayout,
    blit_layout: vk::PipelineLayout,
    blit_pipe: vk::Pipeline,
    blit_set: vk::DescriptorSet,
    frame_ubo: OwnedBuffer,
    white_tex: OwnedImage,
    fallback_backdrop: OwnedImage,
    empty_mask: OwnedImage,
    hero_mask: Option<(u64, OwnedImage)>,
    glass: Option<OwnedImage>,
    window: Option<ShardWindow>,
    makoto: Option<Figure>,
    /// Stands in his place while there is one.
    guest: Option<Figure>,
    samples: vk::SampleCountFlags,
    supersample: Option<f32>,
    rt_hero_msaa: Option<OwnedImage>,
    rt_hero_depth: Option<OwnedImage>,
    rt_hero_resolved: Option<OwnedImage>,
    rt_hero_final: Option<OwnedImage>,
}

fn color_tex_name_for(mat_name: &str, inst: &MaterialInstance) -> Option<String> {
    if let Some(c) = inst.textures.get("ColorTex") {
        return Some(c.clone());
    }
    if mat_name.contains("CaEyOp") {
        Some("T_PC0051_E000_00_Col".to_string())
    } else if mat_name.contains("_C002_00_CaBaOp") {
        Some("T_PC0051_C002_00_Col".to_string())
    } else if mat_name.contains("_F000_00_CaBaOp") {
        Some("T_PC0051_F000_00_Col".to_string())
    } else if mat_name.contains("_H000_00_CaBaOp") {
        Some("T_CH_White_00_Col".to_string())
    } else if mat_name.contains("_C002_01_") {
        Some("T_CH_Black_00_Col".to_string())
    } else {
        None
    }
}

/// Premultiplied colour in linear light, stored as sRGB so eight bits are enough.
const DRAWN_FORMAT: vk::Format = vk::Format::R8G8B8A8_SRGB;
/// What the UI pass reads: straight colour, already sRGB.
const FINAL_FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;

/// 1.5 times the size at 1080p: 2 is a little finer still but takes 4.8 ms a frame on the Intel GPU instead of 2.9
/// (`examples/bench_hero.rs`). Larger screens have finer pixels.
pub fn supersample_for((w, h): (u32, u32)) -> f32 {
    match w as u64 * h as u64 {
        0..=2_500_000 => 1.5,
        _ => 1.0,
    }
}

/// Two samples where the card has them. Vulkan only promises 1 and 4: asking for two regardless leaves him out.
fn hero_samples(screen: vk::SampleCountFlags, offered: vk::SampleCountFlags) -> vk::SampleCountFlags {
    if screen == vk::SampleCountFlags::TYPE_1 || !offered.contains(vk::SampleCountFlags::TYPE_2) {
        screen
    } else {
        vk::SampleCountFlags::TYPE_2
    }
}

impl Figure {
    fn new(r: &Renderer, rig: &Rig, assets: &HeroAssets) -> Result<Self, RenderError> {
        let d = &r.device;
        // Upload named textures once cleanly (sRGB for colour maps).
        let mut tex_map: HashMap<String, usize> = HashMap::new();
        let mut textures = Vec::new();
        for (name, tex) in &assets.textures {
            let gpu_img = upload_texture_2d(r, tex, tex.srgb)?;
            tex_map.insert(name.clone(), textures.len());
            textures.push(gpu_img);
        }

        // Build per-material UBO metadata.
        let mat_count = assets.materials.len().max(1);
        let mesh_count = assets.meshes.len().max(1);
        let max_sets = (mesh_count + mat_count) as u32;
        let pool_sizes = [
            vk::DescriptorPoolSize::default()
                .ty(vk::DescriptorType::UNIFORM_BUFFER)
                .descriptor_count(mesh_count as u32 + mat_count as u32),
            vk::DescriptorPoolSize::default()
                .ty(vk::DescriptorType::STORAGE_BUFFER)
                .descriptor_count(mesh_count as u32),
            vk::DescriptorPoolSize::default()
                .ty(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .descriptor_count(mesh_count as u32 * 2 + mat_count as u32 * 3),
        ];
        let pool = unsafe {
            d.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(max_sets)
                    .pool_sizes(&pool_sizes),
                None,
            )
        }
        .map_err(vk_err)?;

        let glass_face = GLASS_FACE.to_string();
        // Prepare descriptor sets and UBOs for all unique materials.
        let mut mat_index: HashMap<String, usize> = HashMap::new();
        let mut materials = Vec::new();
        for (mat_name, inst) in &assets.materials {
            let layouts = [rig.set1_layout];
            let set1 = unsafe {
                d.allocate_descriptor_sets(
                    &vk::DescriptorSetAllocateInfo::default()
                        .descriptor_pool(pool)
                        .set_layouts(&layouts),
                )
            }
            .map_err(vk_err)?[0];
            let ubo = OwnedBuffer::create_host_visible(
                r,
                vk::BufferUsageFlags::UNIFORM_BUFFER,
                std::mem::size_of::<MaterialUbo>(),
            )?;

            let mode = ShaderMode::from_material_name(mat_name, inst);
            let c_name = color_tex_name_for(mat_name, inst);
            let color_view = c_name
                .as_deref()
                .and_then(|n| tex_map.get(n))
                .map(|&i| textures[i].view)
                .unwrap_or(rig.white);
            let has_color = if c_name.as_deref().and_then(|n| tex_map.get(n)).is_some() {
                1.0
            } else {
                0.0
            };

            let glass = mat_name.contains(GLASS_MATERIAL) && tex_map.contains_key(GLASS_FACE);
            let s_name = if glass { Some(&glass_face) } else { inst.textures.get("ShadowColorTex") };
            let shadow_view = s_name
                .and_then(|n| tex_map.get(n))
                .map(|&i| textures[i].view)
                .unwrap_or(rig.white);
            let has_shadow = if s_name.and_then(|n| tex_map.get(n)).is_some() {
                1.0
            } else {
                0.0
            };

            let c_info = [vk::DescriptorImageInfo::default()
                .sampler(rig.repeat_sampler)
                .image_view(color_view)
                .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
            let s_info = [vk::DescriptorImageInfo::default()
                .sampler(rig.repeat_sampler)
                .image_view(shadow_view)
                .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
            let b_info = [vk::DescriptorBufferInfo::default()
                .buffer(ubo.buffer)
                .offset(0)
                .range(std::mem::size_of::<MaterialUbo>() as u64)];
            let mask_view = inst.textures.get("MaskTex_A").and_then(|n| tex_map.get(n)).map_or(rig.white, |&i| textures[i].view);
            let m_info = [vk::DescriptorImageInfo::default()
                .sampler(rig.repeat_sampler)
                .image_view(mask_view)
                .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
            let writes = [
                vk::WriteDescriptorSet::default()
                    .dst_set(set1)
                    .dst_binding(3)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .image_info(&m_info),
                vk::WriteDescriptorSet::default()
                    .dst_set(set1)
                    .dst_binding(0)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .image_info(&c_info),
                vk::WriteDescriptorSet::default()
                    .dst_set(set1)
                    .dst_binding(1)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .image_info(&s_info),
                vk::WriteDescriptorSet::default()
                    .dst_set(set1)
                    .dst_binding(2)
                    .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                    .buffer_info(&b_info),
            ];
            unsafe { d.update_descriptor_sets(&writes, &[]) };

            let light = inst.colors.get("LightColor").copied().unwrap_or([1.0; 4]);
            let shadow = inst
                .colors
                .get("ShadowColor")
                .copied()
                .unwrap_or([0.62, 0.72, 0.90, 1.0]);
            let fill = inst
                .colors
                .get("FillColor")
                .copied()
                .unwrap_or([0.05, 0.08, 0.16, 0.0]);
            let desat = inst
                .scalars
                .get("ShadowColorDesaturation")
                .copied()
                .unwrap_or(0.0);
            let paint = inst
                .scalars
                .get("PaintIntensity_TS")
                .copied()
                .unwrap_or(0.0);
            let threshold = inst
                .scalars
                .get("ToonThreshold_TS")
                .copied()
                .unwrap_or(0.0);

            let scalar = |name: &str, base: f32| inst.scalars.get(name).copied().unwrap_or(base);
            let shadow2 = inst.colors.get("Shadow2Color").copied().unwrap_or(shadow);

            mat_index.insert(mat_name.clone(), materials.len());
            if mode == ShaderMode::Persona {
                // The slots `persona` of chara_toon.frag reads them from.
                let slot = |name: &str, w: f32| inst.colors.get(name).map_or([0.0; 4], |c| [c[0], c[1], c[2], w]);
                let base = MaterialUboData {
                    light_color: slot("LightColor", 0.0),
                    shadow_color: slot("ShadowColor", 0.0),
                    fill_color: slot("HiLightColor", scalar("RimHiLightBias", 0.0)),
                    shadow2_color: slot("RimLightColor", 0.0),
                    toon: slot("DirectionalLight", 0.0),
                    mode,
                    has_color_tex: has_color,
                    has_shadow_tex: has_shadow,
                    glass: false,
                    size: assets.meshes.first().map(|m| box_of(&m.mesh)),
                };
                materials.push(GpuMaterial { ubo, set1, base });
                continue;
            }
            materials.push(GpuMaterial {
                ubo,
                set1,
                base: MaterialUboData {
                    light_color: [light[0], light[1], light[2], paint],
                    shadow_color: [shadow[0], shadow[1], shadow[2], desat],
                    fill_color: fill,
                    shadow2_color: [shadow2[0], shadow2[1], shadow2[2], scalar("BaseSoftness_TS", 0.1)],
                    toon: [
                        threshold,
                        scalar("ToonSoftness_TS", 0.1),
                        scalar("Toon2Softness_TS", 0.1),
                        scalar("ToonDarkness_TS", 0.0),
                    ],
                    mode,
                    has_color_tex: has_color,
                    has_shadow_tex: has_shadow,
                    glass,
                    size: None,
                },
            });
        }

        // Upload mesh vertex/index buffers and allocate bone SSBOs + set0 descriptor sets.
        let mut meshes = Vec::with_capacity(assets.meshes.len());
        for ma in &assets.meshes {
            let m = &ma.mesh;
            let lines = if ma.sections.iter().any(|s| s.material == PERSONA_MATERIAL) {
                (0..m.positions.len()).map(|i| m.colors.get(i).map_or(0.0, |c| c[1])).collect()
            } else if ma.sections.iter().any(|s| is_outline_material(&s.material)) {
                outline_weights(&m.colors, m.positions.len())?
            } else {
                vec![0.0; m.positions.len()]
            };
            let verts: Vec<HeroVertex> = (0..m.positions.len())
                .map(|i| HeroVertex {
                    pos: m.positions[i],
                    normal: m.normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]),
                    uv: m.uv0.get(i).copied().unwrap_or([0.0, 0.0]),
                    joints: m.joints.get(i).map(|j| [j[0] as u32, j[1] as u32, j[2] as u32, j[3] as u32]).unwrap_or([0; 4]),
                    weights: m.weights.get(i).copied().unwrap_or([1.0, 0.0, 0.0, 0.0]),
                    line: lines[i],
                })
                .collect();
            let vbuf = OwnedBuffer::create_host_visible(
                r,
                vk::BufferUsageFlags::VERTEX_BUFFER,
                std::mem::size_of_val(verts.as_slice()),
            )?;
            vbuf.write_bytes(d, slice_bytes(&verts))?;

            if m.bones.len() > MAX_BONES_PER_MESH {
                return Err(RenderError::Vulkan(format!(
                    "hero mesh '{}' has {} bones (max {MAX_BONES_PER_MESH})",
                    ma.name,
                    m.bones.len()
                )));
            }
            let bone_slots = m.bones.len().max(1);
            let bones_ssbo = OwnedBuffer::create_host_visible(
                r,
                vk::BufferUsageFlags::STORAGE_BUFFER,
                bone_slots * std::mem::size_of::<Mat4>(),
            )?;

            let layouts = [rig.set0_layout];
            let set0 = unsafe {
                d.allocate_descriptor_sets(
                    &vk::DescriptorSetAllocateInfo::default()
                        .descriptor_pool(pool)
                        .set_layouts(&layouts),
                )
            }
            .map_err(vk_err)?[0];

            let f_info = [vk::DescriptorBufferInfo::default()
                .buffer(rig.frame_ubo)
                .offset(0)
                .range(std::mem::size_of::<FrameUbo>() as u64)];
            let b_info = [vk::DescriptorBufferInfo::default()
                .buffer(bones_ssbo.buffer)
                .offset(0)
                .range((bone_slots * std::mem::size_of::<Mat4>()) as u64)];
            let bg_info = [vk::DescriptorImageInfo::default()
                .sampler(rig.clamp_sampler)
                .image_view(rig.backdrop)
                .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
            let glass_info = [vk::DescriptorImageInfo::default()
                .sampler(rig.clamp_sampler)
                .image_view(rig.glass)
                .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
            let writes = [
                vk::WriteDescriptorSet::default()
                    .dst_set(set0)
                    .dst_binding(3)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .image_info(&glass_info),
                vk::WriteDescriptorSet::default()
                    .dst_set(set0)
                    .dst_binding(0)
                    .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                    .buffer_info(&f_info),
                vk::WriteDescriptorSet::default()
                    .dst_set(set0)
                    .dst_binding(1)
                    .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                    .buffer_info(&b_info),
                vk::WriteDescriptorSet::default()
                    .dst_set(set0)
                    .dst_binding(2)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .image_info(&bg_info),
            ];
            unsafe { d.update_descriptor_sets(&writes, &[]) };

            let mut sections = Vec::with_capacity(ma.sections.len());
            for s in &ma.sections {
                let Some(&mat_idx) = mat_index.get(&s.material) else { continue };
                let ibuf = OwnedBuffer::create_host_visible(
                    r,
                    vk::BufferUsageFlags::INDEX_BUFFER,
                    std::mem::size_of_val(s.indices.as_slice()),
                )?;
                ibuf.write_bytes(d, slice_bytes(&s.indices))?;
                let is_outline = is_outline_material(&s.material);
                sections.push(GpuSection {
                    ibuf,
                    index_count: s.indices.len() as u32,
                    mat_idx,
                    is_outline,
                });
            }

            meshes.push(GpuMesh {
                vbuf,
                bones_ssbo,
                set0,
                bone_count: m.bones.len(),
                sections,
                own_clips: !ma.own_clips.is_empty(),
            });
        }

        // No outline material in the pack: no outline is drawn (never invented values).
        let outline = assets.outline_material.as_ref().map(outline_params).transpose()?;

        Ok(Self { pool, textures, materials, meshes, outline, bound_backdrop_view: None })
    }

    /// The GPU must be done with it.
    fn destroy(mut self, d: &ash::Device) {
        for mut t in self.textures.drain(..) {
            t.destroy(d);
        }
        for mut m in self.materials.drain(..) {
            m.ubo.destroy(d);
        }
        for mut m in self.meshes.drain(..) {
            m.vbuf.destroy(d);
            m.bones_ssbo.destroy(d);
            for mut s in m.sections.drain(..) {
                s.ibuf.destroy(d);
            }
        }
        unsafe { d.destroy_descriptor_pool(self.pool, None) };
    }
}

impl<'r> HeroPass<'r> {
    pub fn new(r: &'r Renderer, assets: &HeroAssets) -> Result<Self, RenderError> {
        let d = &r.device;
        // Two samples at 1.5 times the size are 4.5 for a pixel of the screen, and the inside is finer too.
        let limits = unsafe { r.instance.get_physical_device_properties(r.phys) }.limits;
        let samples = hero_samples(r.msaa_samples, limits.framebuffer_color_sample_counts & limits.framebuffer_depth_sample_counts);
        let clamp_sampler = unsafe {
            d.create_sampler(
                &vk::SamplerCreateInfo::default()
                    .mag_filter(vk::Filter::LINEAR)
                    .min_filter(vk::Filter::LINEAR)
                    .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
                    .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE),
                None,
            )
        }
        .map_err(vk_err)?;
        let repeat_sampler = unsafe {
            d.create_sampler(
                &vk::SamplerCreateInfo::default()
                    .mag_filter(vk::Filter::LINEAR)
                    .min_filter(vk::Filter::LINEAR)
                    .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
                    .address_mode_u(vk::SamplerAddressMode::REPEAT)
                    .address_mode_v(vk::SamplerAddressMode::REPEAT)
                    .address_mode_w(vk::SamplerAddressMode::REPEAT),
                None,
            )
        }
        .map_err(vk_err)?;

        let white_tex = upload_texture_2d(
            r,
            &Texture {
                width: 1,
                height: 1,
                srgb: false,
                rgba8: vec![255, 255, 255, 255],
            },
            false,
        )?;
        let fallback_backdrop = upload_texture_2d(
            r,
            &Texture {
                width: 1,
                height: 1,
                srgb: false,
                rgba8: vec![18, 62, 178, 255],
            },
            false,
        )?;
        let empty_mask = upload_texture_2d(
            r,
            &Texture {
                width: 1,
                height: 1,
                srgb: false,
                rgba8: vec![0, 0, 0, 0],
            },
            false,
        )?;

        let set0_binds = [
            vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT),
            vk::DescriptorSetLayoutBinding::default()
                .binding(1)
                .descriptor_type(vk::DescriptorType::STORAGE_BUFFER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::VERTEX),
            vk::DescriptorSetLayoutBinding::default()
                .binding(2)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            vk::DescriptorSetLayoutBinding::default()
                .binding(3)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
        ];
        let set0_layout = unsafe {
            d.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&set0_binds),
                None,
            )
        }
        .map_err(vk_err)?;

        let set1_binds = [
            vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            vk::DescriptorSetLayoutBinding::default()
                .binding(1)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            vk::DescriptorSetLayoutBinding::default()
                .binding(2)
                .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            vk::DescriptorSetLayoutBinding::default()
                .binding(3)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT),
        ];
        let set1_layout = unsafe {
            d.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&set1_binds),
                None,
            )
        }
        .map_err(vk_err)?;

        let blit_binds = [0u32, 1].map(|b| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(b)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT)
        });
        let blit_set_layout = unsafe {
            d.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&blit_binds),
                None,
            )
        }
        .map_err(vk_err)?;

        let toon_sets = [set0_layout, set1_layout];
        let toon_layout = unsafe {
            d.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default().set_layouts(&toon_sets),
                None,
            )
        }
        .map_err(vk_err)?;

        let outline_push_range = [vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT)
            .offset(0)
            .size(std::mem::size_of::<OutlinePush>() as u32)];
        let outline_sets = [set0_layout];
        let outline_layout = unsafe {
            d.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&outline_sets)
                    .push_constant_ranges(&outline_push_range),
                None,
            )
        }
        .map_err(vk_err)?;

        let blit_push_range = [vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::FRAGMENT)
            .offset(0)
            .size(std::mem::size_of::<BlitPush>() as u32)];
        let blit_sets = [blit_set_layout];
        let blit_layout = unsafe {
            d.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&blit_sets)
                    .push_constant_ranges(&blit_push_range),
                None,
            )
        }
        .map_err(vk_err)?;

        let toon_vs = shader_module(d, TOON_VERT)?;
        let toon_fs = shader_module(d, TOON_FRAG)?;
        let out_vs = shader_module(d, OUTLINE_VERT)?;
        let out_fs = shader_module(d, OUTLINE_FRAG)?;
        let fs_vs = shader_module(d, FULLSCREEN_VERT)?;
        let blit_fs = shader_module(d, BLIT_FRAG)?;

        let vtx_binding = [vk::VertexInputBindingDescription::default()
            .binding(0)
            .stride(std::mem::size_of::<HeroVertex>() as u32)
            .input_rate(vk::VertexInputRate::VERTEX)];
        let vtx_attrs = [
            vk::VertexInputAttributeDescription::default()
                .location(0)
                .binding(0)
                .format(vk::Format::R32G32B32_SFLOAT)
                .offset(0),
            vk::VertexInputAttributeDescription::default()
                .location(1)
                .binding(0)
                .format(vk::Format::R32G32B32_SFLOAT)
                .offset(12),
            vk::VertexInputAttributeDescription::default()
                .location(2)
                .binding(0)
                .format(vk::Format::R32G32_SFLOAT)
                .offset(24),
            vk::VertexInputAttributeDescription::default()
                .location(3)
                .binding(0)
                .format(vk::Format::R32G32B32A32_UINT)
                .offset(32),
            vk::VertexInputAttributeDescription::default()
                .location(4)
                .binding(0)
                .format(vk::Format::R32G32B32A32_SFLOAT)
                .offset(48),
            vk::VertexInputAttributeDescription::default()
                .location(5)
                .binding(0)
                .format(vk::Format::R32_SFLOAT)
                .offset(64),
        ];

        let mk_3d_pipe =
            |vs: vk::ShaderModule,
             fs: vk::ShaderModule,
             layout: vk::PipelineLayout,
             cull: vk::CullModeFlags|
             -> Result<vk::Pipeline, RenderError> {
                let stages = [
                    vk::PipelineShaderStageCreateInfo::default()
                        .stage(vk::ShaderStageFlags::VERTEX)
                        .module(vs)
                        .name(c"main"),
                    vk::PipelineShaderStageCreateInfo::default()
                        .stage(vk::ShaderStageFlags::FRAGMENT)
                        .module(fs)
                        .name(c"main"),
                ];
                let vi = vk::PipelineVertexInputStateCreateInfo::default()
                    .vertex_binding_descriptions(&vtx_binding)
                    .vertex_attribute_descriptions(&vtx_attrs);
                let ia = vk::PipelineInputAssemblyStateCreateInfo::default()
                    .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
                let vp = vk::PipelineViewportStateCreateInfo::default()
                    .viewport_count(1)
                    .scissor_count(1);
                let rs = vk::PipelineRasterizationStateCreateInfo::default()
                    .polygon_mode(vk::PolygonMode::FILL)
                    .cull_mode(cull)
                    .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
                    .line_width(1.0);
                let ms = vk::PipelineMultisampleStateCreateInfo::default()
                    .rasterization_samples(samples);
                let ds = vk::PipelineDepthStencilStateCreateInfo::default()
                    .depth_test_enable(true)
                    .depth_write_enable(true)
                    .depth_compare_op(vk::CompareOp::LESS);
                let att = [vk::PipelineColorBlendAttachmentState::default()
                    .color_write_mask(vk::ColorComponentFlags::RGBA)];
                let cb = vk::PipelineColorBlendStateCreateInfo::default().attachments(&att);
                let dyn_s = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
                let dynamic =
                    vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dyn_s);
                let fmts = [DRAWN_FORMAT];
                let mut rendering = vk::PipelineRenderingCreateInfo::default()
                    .color_attachment_formats(&fmts)
                    .depth_attachment_format(vk::Format::D32_SFLOAT);
                let pci = vk::GraphicsPipelineCreateInfo::default()
                    .stages(&stages)
                    .vertex_input_state(&vi)
                    .input_assembly_state(&ia)
                    .viewport_state(&vp)
                    .rasterization_state(&rs)
                    .multisample_state(&ms)
                    .depth_stencil_state(&ds)
                    .color_blend_state(&cb)
                    .dynamic_state(&dynamic)
                    .layout(layout)
                    .push_next(&mut rendering);
                let p = unsafe { d.create_graphics_pipelines(r.pipeline_cache, &[pci], None) }
                    .map_err(|(_, er)| vk_err(er))?[0];
                Ok(p)
            };

        let toon_pipe = mk_3d_pipe(toon_vs, toon_fs, toon_layout, vk::CullModeFlags::BACK)?;
        let outline_pipe = mk_3d_pipe(out_vs, out_fs, outline_layout, vk::CullModeFlags::BACK)?;

        let blit_pipe = {
            let stages = [
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::VERTEX)
                    .module(fs_vs)
                    .name(c"main"),
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(blit_fs)
                    .name(c"main"),
            ];
            let vin = vk::PipelineVertexInputStateCreateInfo::default();
            let ia = vk::PipelineInputAssemblyStateCreateInfo::default()
                .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
            let vp = vk::PipelineViewportStateCreateInfo::default()
                .viewport_count(1)
                .scissor_count(1);
            let rs = vk::PipelineRasterizationStateCreateInfo::default()
                .polygon_mode(vk::PolygonMode::FILL)
                .cull_mode(vk::CullModeFlags::NONE)
                .line_width(1.0);
            let ms = vk::PipelineMultisampleStateCreateInfo::default()
                .rasterization_samples(vk::SampleCountFlags::TYPE_1);
            let att = [vk::PipelineColorBlendAttachmentState::default()
                .color_write_mask(vk::ColorComponentFlags::RGBA)];
            let cb = vk::PipelineColorBlendStateCreateInfo::default().attachments(&att);
            let dyn_s = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
            let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dyn_s);
            let fmts = [FINAL_FORMAT];
            let mut rendering =
                vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&fmts);
            let pci = vk::GraphicsPipelineCreateInfo::default()
                .stages(&stages)
                .vertex_input_state(&vin)
                .input_assembly_state(&ia)
                .viewport_state(&vp)
                .rasterization_state(&rs)
                .multisample_state(&ms)
                .color_blend_state(&cb)
                .dynamic_state(&dynamic)
                .layout(blit_layout)
                .push_next(&mut rendering);
            unsafe { d.create_graphics_pipelines(r.pipeline_cache, &[pci], None) }
                .map_err(|(_, er)| vk_err(er))?[0]
        };

        unsafe {
            d.destroy_shader_module(blit_fs, None);
            d.destroy_shader_module(fs_vs, None);
            d.destroy_shader_module(out_fs, None);
            d.destroy_shader_module(out_vs, None);
            d.destroy_shader_module(toon_fs, None);
            d.destroy_shader_module(toon_vs, None);
        }

        let frame_ubo = OwnedBuffer::create_host_visible(
            r,
            vk::BufferUsageFlags::UNIFORM_BUFFER,
            std::mem::size_of::<FrameUbo>(),
        )?;

        let pool_sizes = [vk::DescriptorPoolSize::default().ty(vk::DescriptorType::COMBINED_IMAGE_SAMPLER).descriptor_count(2)];
        let pool = unsafe { d.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&pool_sizes), None) }.map_err(vk_err)?;

        let blit_layouts = [blit_set_layout];
        let blit_set = unsafe {
            d.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(pool)
                    .set_layouts(&blit_layouts),
            )
        }
        .map_err(vk_err)?[0];

        let mut pass = Self {
            r,
            flew: Flew::default(),
            clamp_sampler,
            repeat_sampler,
            pool,
            set0_layout,
            set1_layout,
            toon_layout,
            toon_pipe,
            outline_layout,
            outline_pipe,
            blit_set_layout,
            blit_layout,
            blit_pipe,
            blit_set,
            frame_ubo,
            white_tex,
            fallback_backdrop,
            empty_mask,
            hero_mask: None,
            glass: None,
            window: None,
            makoto: None,
            guest: None,
            samples,
            supersample: None,
            rt_hero_msaa: None,
            rt_hero_depth: None,
            rt_hero_resolved: None,
            rt_hero_final: None,
        };
        pass.makoto = Some(Figure::new(r, &pass.rig(), assets)?);
        Ok(pass)
    }

    fn rig(&self) -> Rig {
        Rig {
            set0_layout: self.set0_layout,
            set1_layout: self.set1_layout,
            clamp_sampler: self.clamp_sampler,
            repeat_sampler: self.repeat_sampler,
            white: self.white_tex.view,
            backdrop: self.fallback_backdrop.view,
            glass: self.glass.as_ref().unwrap_or(&self.empty_mask).view,
            frame_ubo: self.frame_ubo.buffer,
        }
    }

    /// Lets someone else stand in Makoto's place, or him again with `None`. `render` then wants the assets of that one.
    pub fn set_guest(&mut self, assets: Option<&HeroAssets>) -> Result<(), RenderError> {
        if let Some(old) = self.guest.take() {
            unsafe { self.r.device.device_wait_idle() }.map_err(vk_err)?;
            old.destroy(&self.r.device);
        }
        self.guest = assets.map(|a| Figure::new(self.r, &self.rig(), a)).transpose()?;
        Ok(())
    }

    /// How many times larger than the screen he is drawn before averaging, 1 to 2. Chosen by size when not set.
    pub fn set_supersample(&mut self, factor: f32) {
        self.supersample = Some(factor.clamp(1.0, 2.0));
    }

    pub fn upload_hero_mask(&mut self, id: u64, tex: &Texture) -> Result<(), RenderError> {
        if self.hero_mask.as_ref().is_some_and(|(cur, _)| *cur == id) {
            return Ok(());
        }
        let next = upload_texture_2d(self.r, tex, false)?;
        self.r.settle()?;
        if let Some((_, mut old)) = self.hero_mask.take() {
            old.destroy(&self.r.device);
        }
        self.hero_mask = Some((id, next));
        Ok(())
    }

    /// Hands over the pieces of glass, `camp_light::shard_sheet`, once.
    pub fn set_glass(&mut self, sheet: &Texture) -> Result<(), RenderError> {
        if self.glass.is_some() {
            return Ok(());
        }
        let img = upload_texture_2d(self.r, sheet, false)?;
        let info = [vk::DescriptorImageInfo::default()
            .sampler(self.clamp_sampler)
            .image_view(img.view)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
        let meshes = [&self.makoto, &self.guest].into_iter().flatten().flat_map(|f| &f.meshes);
        let writes: Vec<_> = meshes
            .map(|gm| {
                vk::WriteDescriptorSet::default()
                    .dst_set(gm.set0)
                    .dst_binding(3)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .image_info(&info)
            })
            .collect();
        unsafe {
            self.r.device.device_wait_idle().map_err(vk_err)?;
            self.r.device.update_descriptor_sets(&writes, &[]);
        }
        self.glass = Some(img);
        Ok(())
    }

    /// The glass inside his hair and clothes from now on. Nothing shows before `set_glass`.
    pub fn set_window(&mut self, window: Option<ShardWindow>) {
        self.window = window;
    }

    fn ensure_targets(&mut self, extent: (u32, u32), drawn: (u32, u32)) -> Result<bool, RenderError> {
        if self.rt_hero_final.as_ref().is_some_and(|rt| rt.extent == extent) && self.rt_hero_resolved.as_ref().is_some_and(|rt| rt.extent == drawn) {
            return Ok(false);
        }
        self.r.settle()?;
        self.r.unregister_external_ui_view(HERO_FINAL_UI_ID);
        let d = &self.r.device;
        if let Some(mut old) = self.rt_hero_msaa.take() {
            old.destroy(d);
        }
        if let Some(mut old) = self.rt_hero_depth.take() {
            old.destroy(d);
        }
        if let Some(mut old) = self.rt_hero_resolved.take() {
            old.destroy(d);
        }
        if let Some(mut old) = self.rt_hero_final.take() {
            old.destroy(d);
        }

        self.rt_hero_msaa = Some(OwnedImage::create(
            self.r,
            DRAWN_FORMAT,
            drawn,
            self.samples,
            vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSIENT_ATTACHMENT,
            vk::ImageAspectFlags::COLOR,
        )?);
        self.rt_hero_depth = Some(OwnedImage::create(
            self.r,
            vk::Format::D32_SFLOAT,
            drawn,
            self.samples,
            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::TRANSIENT_ATTACHMENT,
            vk::ImageAspectFlags::DEPTH,
        )?);
        self.rt_hero_resolved = Some(OwnedImage::create(
            self.r,
            DRAWN_FORMAT,
            drawn,
            vk::SampleCountFlags::TYPE_1,
            vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED,
            vk::ImageAspectFlags::COLOR,
        )?);
        self.rt_hero_final = Some(OwnedImage::create(
            self.r,
            FINAL_FORMAT,
            extent,
            vk::SampleCountFlags::TYPE_1,
            vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED,
            vk::ImageAspectFlags::COLOR,
        )?);
        Ok(true)
    }

    pub fn final_view(&self) -> Option<(vk::ImageView, (u32, u32))> {
        self.rt_hero_final.as_ref().map(|rt| (rt.view, rt.extent))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        assets: &HeroAssets,
        clip: Option<&Clip>,
        t: f32,
        camera: &HeroCamera,
        look: Option<&CampCharaLookAdjustEntry>,
        backdrop_view: Option<vk::ImageView>,
        blit: &HeroBlitParams,
        extent: (u32, u32),
    ) -> Result<u64, RenderError> {
        self.r.settle_for(&self.flew)?;
        let extent = (extent.0.max(1), extent.1.max(1));
        let factor = self.supersample.unwrap_or_else(|| supersample_for(extent));
        let largest = self.r.max_dim as f32;
        let drawn = [extent.0, extent.1].map(|v| (v as f32 * factor).round().min(largest) as u32);
        let drawn = (drawn[0], drawn[1]);
        self.ensure_targets(extent, drawn)?;
        let d = &self.r.device;

        // 1. Update shared camera/light FrameUbo.
        let view = camera.view_matrix();
        let proj = camera.proj_matrix(extent);
        let chara_world = camera.chara_world();
        let view_proj = proj * view;
        let frame = FrameUbo {
            view_proj: view_proj.to_cols_array_2d(),
            view: view.to_cols_array_2d(),
            chara_world: chara_world.to_cols_array_2d(),
            light_offset_view: camera.light_offset_view.extend(0.0).to_array(),
            camera_pos: camera.camera_pos.extend(1.0).to_array(),
            viewport_and_px: [drawn.0 as f32, drawn.1 as f32, 0.0, 0.0],
            glass: self.window.filter(|_| self.glass.is_some()).unwrap_or_default(),
            face: [camera.face.who.min(assets.faces.max(1) - 1) as f32, assets.faces.max(1) as f32, camera.face.white, camera.face.shown],
        };
        self.frame_ubo.write_bytes(d, bytes_of(&frame))?;

        let guest = self.guest.is_some();
        let Some(figure) = self.guest.as_mut().or(self.makoto.as_mut()) else { return Err(data_err("nobody on the stage")) };
        if figure.meshes.len() != assets.meshes.len() {
            return Err(data_err(if guest { "the guest is somebody else" } else { "these are not his parts" }));
        }

        // 2. Update the bones of every part.
        for (gm, ma) in figure.meshes.iter().zip(&assets.meshes) {
            let (clip, t) = match camera.card {
                _ if ma.own_clips.is_empty() => (clip, t),
                None => continue,
                Some(c) => {
                    let [start, on] = c.clips.map(|i| ma.own_clips.get(i));
                    match start {
                        Some(s) if c.t < s.duration => (start, c.t),
                        _ => (on, on.map_or(0.0, |on| on.looped(c.t - start.map_or(0.0, |s| s.duration)))),
                    }
                }
            };
            let spin = if ma.own_clips.is_empty() { 0.0 } else { camera.card.map_or(0.0, |c| c.spin) };
            let mut pose = pose_at(&ma.mesh, clip, t);
            if spin != 0.0 {
                // Its long axis is z in its own space.
                pose.skin.iter_mut().for_each(|m| *m *= Mat4::from_rotation_z(spin));
            }
            let mut mats = vec![Mat4::IDENTITY.to_cols_array_2d(); gm.bone_count.clamp(1, MAX_BONES_PER_MESH)];
            for (bi, m) in pose.skin.iter().take(mats.len()).enumerate() {
                mats[bi] = m.to_cols_array_2d();
            }
            gm.bones_ssbo.write_bytes(d, slice_bytes(&mats))?;
        }

        // 3. Rebind backdrop view into set0 binding 2 if changed.
        let bg_view = backdrop_view.unwrap_or(self.fallback_backdrop.view);
        if figure.bound_backdrop_view != Some(bg_view) {
            let bg_info = [vk::DescriptorImageInfo::default()
                .sampler(self.clamp_sampler)
                .image_view(bg_view)
                .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
            let writes: Vec<_> = figure
                .meshes
                .iter()
                .map(|gm| {
                    vk::WriteDescriptorSet::default()
                        .dst_set(gm.set0)
                        .dst_binding(2)
                        .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                        .image_info(&bg_info)
                })
                .collect();
            unsafe { d.update_descriptor_sets(&writes, &[]) };
            figure.bound_backdrop_view = Some(bg_view);
        }

        // 4. Update per-material LookAdjust parameters.
        let has_bg = if backdrop_view.is_some() { 1.0 } else { 0.0 };
        let grad_a = look.map_or([0.10, 0.45, 0.95], |l| [l.gradation_color_a[0], l.gradation_color_a[1], l.gradation_color_a[2]]);
        let grad_b = look.map_or([0.04, 0.16, 0.60], |l| [l.gradation_color_b[0], l.gradation_color_b[1], l.gradation_color_b[2]]);
        let grad_off = look.map_or(0.0, |l| l.gradation_off);
        let rim = look.map_or([0.12, 0.65, 1.0], |l| [l.rim_light_color[0], l.rim_light_color[1], l.rim_light_color[2]]);
        for mat in &figure.materials {
            let b = &mat.base;
            let (sphere_color, sphere_params) = match b.size {
                Some([middle, half]) => {
                    let turn = |v: Vec3| glam::Mat3::from_mat4(chara_world).abs() * v;
                    (chara_world.transform_point3(middle).extend(0.0).to_array(), turn(half).extend(0.0).to_array())
                }
                // Where its picture is in the sheet, and the part of the width the front shows.
                None if matches!(b.mode, ShaderMode::CardFront) => {
                    let [cols, rows] = CARD_SHEET;
                    let n = camera.card.map_or(0, |c| c.front) % (cols * rows);
                    let (w, h) = (1.0 / cols as f32, 1.0 / rows as f32);
                    ([(n % cols) as f32 * w, (n / cols) as f32 * h, w, h], [CARD_U[0], CARD_U[1], 0.0, 0.0])
                }
                None => ([0.15, 0.62, 1.0, 0.8], [0.30, 0.45, 620.0 / 1080.0 * drawn.1 as f32, 0.55]),
            };
            let ubo = MaterialUbo {
                light_color: b.light_color,
                shadow_color: b.shadow_color,
                fill_color: b.fill_color,
                shadow2_color: b.shadow2_color,
                toon: b.toon,
                rim_and_bg: [rim[0], rim[1], rim[2], has_bg],
                grad_a: [grad_a[0], grad_a[1], grad_a[2], grad_off],
                grad_b: [grad_b[0], grad_b[1], grad_b[2], if b.glass && camera.glass_face { 4.0 } else { b.mode.as_f32() }],
                sphere_color,
                sphere_params,
                extra: [b.has_color_tex, b.has_shadow_tex, 0.015, 1.0],
            };
            mat.ubo.write_bytes(d, bytes_of(&ubo))?;
        }

        // 5. Update blit descriptor set (RT_HeroResolved + HeroGaussMask).
        let (mask_view, mask_strength) = match &self.hero_mask {
            Some((_, img)) => (img.view, blit.mask_strength),
            None => (self.empty_mask.view, -1.0),
        };
        let chara_info = [vk::DescriptorImageInfo::default()
            .sampler(self.clamp_sampler)
            .image_view(self.rt_hero_resolved.as_ref().unwrap().view)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
        let mask_info = [vk::DescriptorImageInfo::default()
            .sampler(self.clamp_sampler)
            .image_view(mask_view)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)];
        let blit_writes = [
            vk::WriteDescriptorSet::default()
                .dst_set(self.blit_set)
                .dst_binding(0)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .image_info(&chara_info),
            vk::WriteDescriptorSet::default()
                .dst_set(self.blit_set)
                .dst_binding(1)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .image_info(&mask_info),
        ];
        unsafe { d.update_descriptor_sets(&blit_writes, &[]) };

        let msaa_img = self.rt_hero_msaa.as_ref().unwrap();
        let depth_img = self.rt_hero_depth.as_ref().unwrap();
        let res_img = self.rt_hero_resolved.as_ref().unwrap();
        let final_img = self.rt_hero_final.as_ref().unwrap();
        let blit_push = BlitPush {
            viewport_size: [extent.0 as f32, extent.1 as f32],
            shadow_offset_px: blit.shadow_offset_px,
            shadow_color_opacity: [
                blit.shadow_color[0],
                blit.shadow_color[1],
                blit.shadow_color[2],
                blit.shadow_opacity,
            ],
            clip_top_x: blit.clip_top_x,
            clip_bot_x: blit.clip_bot_x,
            clip_feather: blit.clip_feather,
            mask_strength,
            silhouette: blit.silhouette,
        };
        let outline_push = figure.outline.map(|p| OutlinePush::new(camera.contour.unwrap_or(p), camera.fov_h_deg));
        let figure = &*figure;
        let shown = |m: &&GpuMesh| !m.own_clips || camera.card.is_some();
        let use_msaa = self.samples != vk::SampleCountFlags::TYPE_1;

        submit_flying(self.r, &self.flew, |cb| {
            let area = vk::Rect2D {
                offset: vk::Offset2D::default(),
                extent: vk::Extent2D {
                    width: extent.0,
                    height: extent.1,
                },
            };

            let drawn_area = vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width: drawn.0, height: drawn.1 } };
            // Pass 1: supersampled 3D Makoto (Toon + Outline) -> resolved into RT_HeroResolved.
            image_barrier(
                d,
                cb,
                depth_img.image,
                vk::ImageAspectFlags::DEPTH,
                vk::ImageLayout::UNDEFINED,
                vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL,
                vk::AccessFlags::empty(),
                vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS,
            );
            if use_msaa {
                image_barrier(
                    d,
                    cb,
                    msaa_img.image,
                    vk::ImageAspectFlags::COLOR,
                    vk::ImageLayout::UNDEFINED,
                    vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                    vk::AccessFlags::empty(),
                    vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
                    vk::PipelineStageFlags::TOP_OF_PIPE,
                    vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                );
            }
            image_barrier(
                d,
                cb,
                res_img.image,
                vk::ImageAspectFlags::COLOR,
                vk::ImageLayout::UNDEFINED,
                vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                vk::AccessFlags::empty(),
                vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
            );

            let catt = if use_msaa {
                [vk::RenderingAttachmentInfo::default()
                    .image_view(msaa_img.view)
                    .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                    .resolve_mode(vk::ResolveModeFlags::AVERAGE)
                    .resolve_image_view(res_img.view)
                    .resolve_image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .store_op(vk::AttachmentStoreOp::DONT_CARE)
                    .clear_value(vk::ClearValue {
                        color: vk::ClearColorValue { float32: [0.0, 0.0, 0.0, 0.0] },
                    })]
            } else {
                [vk::RenderingAttachmentInfo::default()
                    .image_view(res_img.view)
                    .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .store_op(vk::AttachmentStoreOp::STORE)
                    .clear_value(vk::ClearValue {
                        color: vk::ClearColorValue { float32: [0.0, 0.0, 0.0, 0.0] },
                    })]
            };
            let datt = vk::RenderingAttachmentInfo::default()
                .image_view(depth_img.view)
                .image_layout(vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::DONT_CARE)
                .clear_value(vk::ClearValue {
                    depth_stencil: vk::ClearDepthStencilValue { depth: 1.0, stencil: 0 },
                });
            let ri = vk::RenderingInfo::default()
                .render_area(drawn_area)
                .layer_count(1)
                .color_attachments(&catt)
                .depth_attachment(&datt);

            let vp_3d = [vk::Viewport {
                x: 0.0,
                y: drawn.1 as f32,
                width: drawn.0 as f32,
                height: -(drawn.1 as f32),
                min_depth: 0.0,
                max_depth: 1.0,
            }];
            unsafe {
                d.cmd_begin_rendering(cb, &ri);
                d.cmd_set_viewport(cb, 0, &vp_3d);
                d.cmd_set_scissor(cb, 0, &[drawn_area]);

                // Draw Toon surfaces.
                d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, self.toon_pipe);
                for gm in figure.meshes.iter().filter(shown) {
                    d.cmd_bind_vertex_buffers(cb, 0, &[gm.vbuf.buffer], &[0]);
                    for sec in &gm.sections {
                        if sec.is_outline {
                            continue;
                        }
                        let sets = [gm.set0, figure.materials[sec.mat_idx].set1];
                        d.cmd_bind_descriptor_sets(
                            cb,
                            vk::PipelineBindPoint::GRAPHICS,
                            self.toon_layout,
                            0,
                            &sets,
                            &[],
                        );
                        d.cmd_bind_index_buffer(cb, sec.ibuf.buffer, 0, vk::IndexType::UINT32);
                        d.cmd_draw_indexed(cb, sec.index_count, 1, 0, 0, 0);
                    }
                }

                // Draw backface-extruded outlines (only when the pack has the outline material).
                if let Some(outline_push) = &outline_push {
                    d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, self.outline_pipe);
                    d.cmd_push_constants(
                        cb,
                        self.outline_layout,
                        vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                        0,
                        bytes_of(outline_push),
                    );
                    for gm in &figure.meshes {
                        let sets = [gm.set0];
                        d.cmd_bind_descriptor_sets(
                            cb,
                            vk::PipelineBindPoint::GRAPHICS,
                            self.outline_layout,
                            0,
                            &sets,
                            &[],
                        );
                        d.cmd_bind_vertex_buffers(cb, 0, &[gm.vbuf.buffer], &[0]);
                        for sec in &gm.sections {
                            if !sec.is_outline {
                                continue;
                            }
                            d.cmd_bind_index_buffer(cb, sec.ibuf.buffer, 0, vk::IndexType::UINT32);
                            d.cmd_draw_indexed(cb, sec.index_count, 1, 0, 0, 0);
                        }
                    }
                }
                d.cmd_end_rendering(cb);
            }

            // Pass 2: Blit + HeroGaussMask + hard drop-shadow + linear->sRGB -> RT_HeroFinal.
            image_barrier(
                d,
                cb,
                res_img.image,
                vk::ImageAspectFlags::COLOR,
                vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
                vk::AccessFlags::SHADER_READ,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::PipelineStageFlags::FRAGMENT_SHADER,
            );
            image_barrier(
                d,
                cb,
                final_img.image,
                vk::ImageAspectFlags::COLOR,
                vk::ImageLayout::UNDEFINED,
                vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                vk::AccessFlags::empty(),
                vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
            );
            let batt = [vk::RenderingAttachmentInfo::default()
                .image_view(final_img.view)
                .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::DONT_CARE)
                .store_op(vk::AttachmentStoreOp::STORE)];
            let bri = vk::RenderingInfo::default()
                .render_area(area)
                .layer_count(1)
                .color_attachments(&batt);
            let vp_fs = [vk::Viewport {
                x: 0.0,
                y: 0.0,
                width: extent.0 as f32,
                height: extent.1 as f32,
                min_depth: 0.0,
                max_depth: 1.0,
            }];
            unsafe {
                d.cmd_begin_rendering(cb, &bri);
                d.cmd_set_viewport(cb, 0, &vp_fs);
                d.cmd_set_scissor(cb, 0, &[area]);
                d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, self.blit_pipe);
                d.cmd_bind_descriptor_sets(
                    cb,
                    vk::PipelineBindPoint::GRAPHICS,
                    self.blit_layout,
                    0,
                    &[self.blit_set],
                    &[],
                );
                d.cmd_push_constants(
                    cb,
                    self.blit_layout,
                    vk::ShaderStageFlags::FRAGMENT,
                    0,
                    bytes_of(&blit_push),
                );
                d.cmd_draw(cb, 3, 1, 0, 0);
                d.cmd_end_rendering(cb);
            }
            image_barrier(
                d,
                cb,
                final_img.image,
                vk::ImageAspectFlags::COLOR,
                vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
                vk::AccessFlags::SHADER_READ,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::PipelineStageFlags::FRAGMENT_SHADER,
            );
            Ok(())
        })?;

        self.r
            .register_external_ui_view(HERO_FINAL_UI_ID, final_img.view, extent);
        Ok(HERO_FINAL_UI_ID)
    }

    /// Projects a skeleton joint name onto canvas coordinates (`top-left (0,0)`, Y down).
    pub fn project_bone_to_canvas(
        &self,
        assets: &HeroAssets,
        clip: Option<&Clip>,
        t: f32,
        camera: &HeroCamera,
        bone_name: &str,
        canvas: (f32, f32),
    ) -> Option<[f32; 2]> {
        for ma in &assets.meshes {
            if let Some(bi) = ma.mesh.bones.iter().position(|b| b.name == bone_name) {
                let worlds = bone_worlds(&ma.mesh, clip, t);
                let bone_world = camera.chara_world() * worlds[bi];
                let view_proj =
                    camera.proj_matrix((canvas.0.max(1.0) as u32, canvas.1.max(1.0) as u32))
                        * camera.view_matrix();
                let clip_pt = view_proj * bone_world * Vec4::W;
                if clip_pt.w > 1e-5 {
                    let ndc = clip_pt.truncate() / clip_pt.w;
                    return Some([
                        (ndc.x * 0.5 + 0.5) * canvas.0,
                        (0.5 - 0.5 * ndc.y) * canvas.1,
                    ]);
                }
            }
        }
        None
    }
}

impl Drop for HeroPass<'_> {
    fn drop(&mut self) {
        self.r.unregister_external_ui_view(HERO_FINAL_UI_ID);
        let d = &self.r.device;
        unsafe {
            let _ = d.device_wait_idle();
            if let Some(mut i) = self.rt_hero_final.take() {
                i.destroy(d);
            }
            if let Some(mut i) = self.rt_hero_resolved.take() {
                i.destroy(d);
            }
            if let Some(mut i) = self.rt_hero_depth.take() {
                i.destroy(d);
            }
            if let Some(mut i) = self.rt_hero_msaa.take() {
                i.destroy(d);
            }
            if let Some((_, mut i)) = self.hero_mask.take() {
                i.destroy(d);
            }
            if let Some(mut i) = self.glass.take() {
                i.destroy(d);
            }
            self.empty_mask.destroy(d);
            self.fallback_backdrop.destroy(d);
            self.white_tex.destroy(d);
            for f in [self.makoto.take(), self.guest.take()].into_iter().flatten() {
                f.destroy(d);
            }
            self.frame_ubo.destroy(d);
            d.destroy_descriptor_pool(self.pool, None);
            d.destroy_pipeline(self.blit_pipe, None);
            d.destroy_pipeline_layout(self.blit_layout, None);
            d.destroy_descriptor_set_layout(self.blit_set_layout, None);
            d.destroy_pipeline(self.outline_pipe, None);
            d.destroy_pipeline_layout(self.outline_layout, None);
            d.destroy_pipeline(self.toon_pipe, None);
            d.destroy_pipeline_layout(self.toon_layout, None);
            d.destroy_descriptor_set_layout(self.set1_layout, None);
            d.destroy_descriptor_set_layout(self.set0_layout, None);
            d.destroy_sampler(self.repeat_sampler, None);
            d.destroy_sampler(self.clamp_sampler, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_keeps_his_size_on_a_screen_of_another_shape() {
        let cam = HeroCamera::default();
        // Pixels a point 1 to the side and 1 up lies from the middle, for a menu 1080 high or 1920 wide.
        let at = |w: u32, h: u32| {
            let p = cam.proj_matrix((w, h)).project_point3(glam::Vec3::new(1.0, 1.0, -8.0));
            [(p.x * w as f32 / 2.0).round(), (p.y * h as f32 / 2.0).round()]
        };
        assert_eq!(at(1920, 1080), at(2560, 1080));
        assert_eq!(at(1920, 1080), at(1920, 1200));
        assert_eq!(at(1920, 1080), at(1920, 2400));
    }

    #[test]
    fn two_samples_only_where_the_card_has_them() {
        use vk::SampleCountFlags as S;
        assert_eq!(hero_samples(S::TYPE_4, S::TYPE_1 | S::TYPE_2 | S::TYPE_4), S::TYPE_2);
        assert_eq!(hero_samples(S::TYPE_4, S::TYPE_1 | S::TYPE_4 | S::TYPE_8), S::TYPE_4);
        assert_eq!(hero_samples(S::TYPE_1, S::TYPE_1 | S::TYPE_2), S::TYPE_1);
    }
}
