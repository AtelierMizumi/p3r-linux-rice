//! Flat 2D pass: textured, vertex-coloured triangles on a canvas measured in pixels (origin top left, y down).
//! The shaders are ours (`shaders/ui.*`, rebuilt by `scripts/build-ui-shaders.sh`); the game's native UI draw
//! state is not in the assets, so the blend mode is a parameter (`ui.sprite_draw_state` in `data/unknown.json`).
use crate::hero_pass::slice_bytes;
use crate::skinned::{f16_to_f32, CachedTexture, RenderedImage, Scope};
use crate::vk_util::OwnedImage;
use crate::{RenderError, Renderer};
use ash::vk;
use p3r_data::Texture;
use std::collections::HashMap;
use std::sync::Arc;

/// Cache keys of UI textures carry this bit so they never meet the skinned pass's ids (which count up from 1).
const UI_NAMESPACE: u64 = 1 << 63;
const _: () = assert!(std::mem::size_of::<UiVertex>() == 20);
const VERT: &[u8] = include_bytes!("../shaders/ui.vert.spv");
const FRAG: &[u8] = include_bytes!("../shaders/ui.frag.spv");
const GLASS: &[u8] = include_bytes!("../shaders/glass.frag.spv");

/// Mapped memory for the corners and indices of a UI pass, kept from frame to frame.
pub(crate) struct UiStream {
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    at: *mut u8,
    size: u64,
}

impl UiStream {
    fn create(r: &Renderer, size: u64) -> Result<UiStream, RenderError> {
        let d = &r.device;
        let usage = vk::BufferUsageFlags::VERTEX_BUFFER | vk::BufferUsageFlags::INDEX_BUFFER;
        let buffer = unsafe { d.create_buffer(&vk::BufferCreateInfo::default().size(size).usage(usage), None) }.map_err(e)?;
        let mut stream = UiStream { buffer, memory: vk::DeviceMemory::null(), at: std::ptr::null_mut(), size };
        let made = (|| {
            let req = unsafe { d.get_buffer_memory_requirements(buffer) };
            let mt = r.memory_type(req.memory_type_bits, vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT)?;
            unsafe {
                stream.memory = d.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(mt), None).map_err(e)?;
                d.bind_buffer_memory(buffer, stream.memory, 0).map_err(e)?;
                stream.at = d.map_memory(stream.memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()).map_err(e)? as *mut u8;
            }
            Ok(())
        })();
        match made {
            Ok(()) => Ok(stream),
            Err(err) => {
                stream.destroy(d);
                Err(err)
            }
        }
    }

    pub(crate) fn destroy(self, d: &ash::Device) {
        // Freeing the memory also ends its mapping.
        unsafe {
            d.destroy_buffer(self.buffer, None);
            d.free_memory(self.memory, None);
        }
    }
}

/// Copied to the vertex buffer as it is: 20 bytes, no padding.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub rgba: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Blend {
    /// `src * a + dst * (1 - a)`
    Alpha,
    /// `src + dst * (1 - a)` (colour already multiplied by alpha)
    Premultiplied,
    /// `src * a + dst`
    Additive,
    /// `dst * (1 - src)`: takes the colour of the source away, whatever its alpha.
    Absorb,
    /// The glass of the Camp pages in two passes, drawn by `shaders/glass.frag`: first `dst * (1 - src)`, then `src + dst`.
    GlassShade,
    GlassLight,
    /// Leaves nothing, not even coverage: what is behind the surface shows.
    Erase,
}

/// Added to `u`, it makes a quad a flat silhouette: the vertex colour in the shape of the texture's alpha. Far above any
/// `u` of a picture shown small on a large quad; the shader draws the line at half of it.
pub const FLAT_U: f32 = 64.0;

/// Stencil test/write mode for `UiItem` (used for dual-color label cutouts inside cursor wedges).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum StencilMode {
    #[default]
    None,
    WriteRef(u32),
    TestEqual(u32),
    TestNotEqual(u32),
}

#[derive(Debug, Clone)]
pub struct UiItem {
    pub vertices: Vec<UiVertex>,
    /// Triangle list into `vertices`.
    pub indices: Vec<u32>,
    pub texture: Arc<Texture>,
    /// Caller-chosen id that lets the renderer keep this texture on the GPU between calls (same id, same
    /// bytes). `None` uploads afresh.
    pub texture_id: Option<u64>,
    pub blend: Blend,
    pub stencil: StencilMode,
}

/// The part of the output, left top right bottom in canvas pixels, where the glass `item` asks for can lie. The quad is as
/// large as the screen and the pieces are few. `None` when there is none of it.
fn glass_box(item: &UiItem) -> Option<[f32; 4]> {
    thread_local!(static PIECES: std::cell::RefCell<Vec<(Arc<Texture>, [Option<[f32; 4]>; 16])>> = const { std::cell::RefCell::new(Vec::new()) });
    let [a, b, c] = [0, 1, 2].map(|k| item.vertices[item.indices[k] as usize]);
    let boxes = PIECES.with_borrow_mut(|known| {
        if let Some((_, b)) = known.iter().find(|(t, _)| Arc::ptr_eq(t, &item.texture)) {
            return *b;
        }
        known.truncate(7);
        let (w, h) = (item.texture.width as usize, item.texture.height as usize - 2);
        let mut boxes = [None; 16];
        for (i, texel) in item.texture.rgba8.chunks_exact(4).take(w * h).enumerate().filter(|(_, t)| (1..=16).contains(&t[1])) {
            let (x, y) = ((i % w) as f32, (i / w) as f32);
            let [l, t, r, d] = boxes[texel[1] as usize - 1].get_or_insert([x, y, x, y]);
            (*l, *t, *r, *d) = (l.min(x), t.min(y), r.max(x), d.max(y));
        }
        // In parts of the picture, a texel more on each side.
        let boxes = boxes.map(|b| b.map(|[l, t, r, d]: [f32; 4]| [(l - 1.0) / w as f32, (t - 1.0) / h as f32, (r + 2.0) / w as f32, (d + 2.0) / h as f32]));
        known.insert(0, (item.texture.clone(), boxes));
        boxes
    });
    let wanted = u32::from(a.rgba[2]) << 8 | u32::from(a.rgba[3]);
    let [l, t, r, d] = boxes.iter().enumerate().filter(|(i, _)| wanted >> i & 1 == 1).filter_map(|(_, b)| *b).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])?;
    let (e, f) = ([b.uv[0] - a.uv[0], b.uv[1] - a.uv[1]], [c.uv[0] - a.uv[0], c.uv[1] - a.uv[1]]);
    let det = e[0] * f[1] - e[1] * f[0];
    if det == 0.0 {
        return None;
    }
    let at = |u: f32, v: f32| {
        let (u, v) = (u - a.uv[0], v - a.uv[1]);
        let (s, t) = ((u * f[1] - v * f[0]) / det, (e[0] * v - e[1] * u) / det);
        [0, 1].map(|k| a.pos[k] + s * (b.pos[k] - a.pos[k]) + t * (c.pos[k] - a.pos[k]))
    };
    Some([at(l, t), at(r, t), at(l, d), at(r, d)].into_iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |o, p| [o[0].min(p[0]), o[1].min(p[1]), o[2].max(p[0]), o[3].max(p[1])]))
}

pub(crate) struct UiPipelineCache {
    vsm: vk::ShaderModule,
    fsm: vk::ShaderModule,
    glass: vk::ShaderModule,
    set_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    sampler: vk::Sampler,
    pipelines: HashMap<(vk::Format, vk::SampleCountFlags, Blend, StencilMode), vk::Pipeline>,
}

impl UiPipelineCache {
    fn create(d: &ash::Device) -> Result<Self, RenderError> {
        let module = |bytes: &[u8]| -> Result<vk::ShaderModule, RenderError> {
            let w = words(bytes);
            unsafe { d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&w), None) }.map_err(e)
        };
        let vsm = module(VERT)?;
        let fsm = match module(FRAG) {
            Ok(m) => m,
            Err(err) => {
                unsafe { d.destroy_shader_module(vsm, None) };
                return Err(err);
            }
        };
        let glass = match module(GLASS) {
            Ok(m) => m,
            Err(err) => {
                unsafe {
                    d.destroy_shader_module(fsm, None);
                    d.destroy_shader_module(vsm, None);
                }
                return Err(err);
            }
        };
        let bind = [vk::DescriptorSetLayoutBinding::default()
            .binding(0)
            .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .descriptor_count(1)
            .stage_flags(vk::ShaderStageFlags::FRAGMENT)];
        let set_layout = match unsafe {
            d.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bind), None)
        } {
            Ok(l) => l,
            Err(err) => {
                unsafe {
                    d.destroy_shader_module(glass, None);
                    d.destroy_shader_module(fsm, None);
                    d.destroy_shader_module(vsm, None);
                }
                return Err(e(err));
            }
        };
        let layouts = [set_layout];
        let push = [vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::VERTEX).offset(0).size(8)];
        let layout = match unsafe {
            d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts).push_constant_ranges(&push), None)
        } {
            Ok(l) => l,
            Err(err) => {
                unsafe {
                    d.destroy_descriptor_set_layout(set_layout, None);
                    d.destroy_shader_module(glass, None);
                    d.destroy_shader_module(fsm, None);
                    d.destroy_shader_module(vsm, None);
                }
                return Err(e(err));
            }
        };
        let sampler = match unsafe {
            d.create_sampler(
                &vk::SamplerCreateInfo::default()
                    .mag_filter(vk::Filter::LINEAR)
                    .min_filter(vk::Filter::LINEAR)
                    .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
                    .min_lod(0.0)
                    .max_lod(vk::LOD_CLAMP_NONE)
                    .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                    .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE),
                None,
            )
        } {
            Ok(s) => s,
            Err(err) => {
                unsafe {
                    d.destroy_pipeline_layout(layout, None);
                    d.destroy_descriptor_set_layout(set_layout, None);
                    d.destroy_shader_module(glass, None);
                    d.destroy_shader_module(fsm, None);
                    d.destroy_shader_module(vsm, None);
                }
                return Err(e(err));
            }
        };
        Ok(Self { vsm, fsm, glass, set_layout, layout, sampler, pipelines: HashMap::new() })
    }

    fn pipeline_for(
        &mut self,
        d: &ash::Device,
        pipeline_cache: vk::PipelineCache,
        color_format: vk::Format,
        depth_stencil_format: vk::Format,
        samples: vk::SampleCountFlags,
        blend: Blend,
        stencil: StencilMode,
    ) -> Result<vk::Pipeline, RenderError> {
        if let Some(&p) = self.pipelines.get(&(color_format, samples, blend, stencil)) {
            return Ok(p);
        }
        let (src, dst) = match blend {
            Blend::Alpha => (vk::BlendFactor::SRC_ALPHA, vk::BlendFactor::ONE_MINUS_SRC_ALPHA),
            Blend::Premultiplied => (vk::BlendFactor::ONE, vk::BlendFactor::ONE_MINUS_SRC_ALPHA),
            Blend::Additive => (vk::BlendFactor::SRC_ALPHA, vk::BlendFactor::ONE),
            Blend::Absorb | Blend::GlassShade => (vk::BlendFactor::ZERO, vk::BlendFactor::ONE_MINUS_SRC_COLOR),
            Blend::GlassLight => (vk::BlendFactor::ONE, vk::BlendFactor::ONE),
            Blend::Erase => (vk::BlendFactor::ZERO, vk::BlendFactor::ZERO),
        };
        let adds_light = vk::Bool32::from(blend == Blend::GlassLight).to_ne_bytes();
        let entries = [vk::SpecializationMapEntry::default().constant_id(0).offset(0).size(4)];
        let which = vk::SpecializationInfo::default().map_entries(&entries).data(&adds_light);
        let mut frag = vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(self.fsm).name(c"main");
        if matches!(blend, Blend::GlassShade | Blend::GlassLight) {
            frag = frag.module(self.glass).specialization_info(&which);
        }
        let stages = [
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(self.vsm).name(c"main"),
            frag,
        ];
        let binding = [vk::VertexInputBindingDescription::default().binding(0).stride(20).input_rate(vk::VertexInputRate::VERTEX)];
        let attrs = [
            vk::VertexInputAttributeDescription::default().location(0).binding(0).format(vk::Format::R32G32_SFLOAT).offset(0),
            vk::VertexInputAttributeDescription::default().location(1).binding(0).format(vk::Format::R32G32_SFLOAT).offset(8),
            vk::VertexInputAttributeDescription::default().location(2).binding(0).format(vk::Format::R8G8B8A8_UNORM).offset(16),
        ];
        let vin = vk::PipelineVertexInputStateCreateInfo::default().vertex_binding_descriptions(&binding).vertex_attribute_descriptions(&attrs);
        let ia = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let vp = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
        let rs = vk::PipelineRasterizationStateCreateInfo::default().polygon_mode(vk::PolygonMode::FILL).cull_mode(vk::CullModeFlags::NONE).front_face(vk::FrontFace::COUNTER_CLOCKWISE).line_width(1.0);
        let ms = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(samples);
        let (stencil_enable, stencil_op) = match stencil {
            StencilMode::None => (false, vk::StencilOpState::default()),
            StencilMode::WriteRef(r) => (
                true,
                vk::StencilOpState {
                    fail_op: vk::StencilOp::KEEP,
                    pass_op: vk::StencilOp::REPLACE,
                    depth_fail_op: vk::StencilOp::REPLACE,
                    compare_op: vk::CompareOp::ALWAYS,
                    compare_mask: 0xff,
                    write_mask: 0xff,
                    reference: r,
                },
            ),
            StencilMode::TestEqual(r) => (
                true,
                vk::StencilOpState {
                    fail_op: vk::StencilOp::KEEP,
                    pass_op: vk::StencilOp::KEEP,
                    depth_fail_op: vk::StencilOp::KEEP,
                    compare_op: vk::CompareOp::EQUAL,
                    compare_mask: 0xff,
                    write_mask: 0x00,
                    reference: r,
                },
            ),
            StencilMode::TestNotEqual(r) => (
                true,
                vk::StencilOpState {
                    fail_op: vk::StencilOp::KEEP,
                    pass_op: vk::StencilOp::KEEP,
                    depth_fail_op: vk::StencilOp::KEEP,
                    compare_op: vk::CompareOp::NOT_EQUAL,
                    compare_mask: 0xff,
                    write_mask: 0x00,
                    reference: r,
                },
            ),
        };
        let ds = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(false)
            .depth_write_enable(false)
            .stencil_test_enable(stencil_enable)
            .front(stencil_op)
            .back(stencil_op);
        // Coverage adds up the same way for every mode except light and shade, which cover nothing.
        let (src_a, dst_a) = if matches!(blend, Blend::Additive | Blend::Absorb | Blend::GlassShade | Blend::GlassLight) {
            (vk::BlendFactor::ZERO, vk::BlendFactor::ONE)
        } else if blend == Blend::Erase {
            (vk::BlendFactor::ZERO, vk::BlendFactor::ZERO)
        } else {
            (vk::BlendFactor::ONE, vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
        };
        let att = [vk::PipelineColorBlendAttachmentState::default().blend_enable(true).src_color_blend_factor(src).dst_color_blend_factor(dst).color_blend_op(vk::BlendOp::ADD).src_alpha_blend_factor(src_a).dst_alpha_blend_factor(dst_a).alpha_blend_op(vk::BlendOp::ADD).color_write_mask(vk::ColorComponentFlags::RGBA)];
        let cb = vk::PipelineColorBlendStateCreateInfo::default().attachments(&att);
        let dyn_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dyn_states);
        let formats = [color_format];
        let mut rendering = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(&formats)
            .depth_attachment_format(depth_stencil_format)
            .stencil_attachment_format(depth_stencil_format);
        let pci = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vin)
            .input_assembly_state(&ia)
            .viewport_state(&vp)
            .rasterization_state(&rs)
            .multisample_state(&ms)
            .depth_stencil_state(&ds)
            .color_blend_state(&cb)
            .dynamic_state(&dynamic)
            .layout(self.layout)
            .push_next(&mut rendering);
        let p = unsafe { d.create_graphics_pipelines(pipeline_cache, &[pci], None) }.map_err(|(_, r)| e(r))?[0];
        self.pipelines.insert((color_format, samples, blend, stencil), p);
        Ok(p)
    }

    pub(crate) fn destroy(&mut self, d: &ash::Device) {
        unsafe {
            for (_, p) in self.pipelines.drain() {
                d.destroy_pipeline(p, None);
            }
            d.destroy_sampler(self.sampler, None);
            d.destroy_pipeline_layout(self.layout, None);
            d.destroy_descriptor_set_layout(self.set_layout, None);
            d.destroy_shader_module(self.glass, None);
            d.destroy_shader_module(self.fsm, None);
            d.destroy_shader_module(self.vsm, None);
        }
    }
}

/// Where `draw_ui_inner` puts its pixels.
pub(crate) enum Sink {
    /// A private RGBA16F image read back to the CPU; the canvas is the image.
    Readback,
    /// An RGBA8 image of the caller, left ready for sampling.
    Keep(vk::Image, vk::ImageView),
    /// An already-acquired swapchain image.
    Present(PresentSlot),
}

pub(crate) struct PresentSlot {
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub msaa_color: Option<(vk::Image, vk::ImageView)>,
    pub depth_stencil: (vk::Image, vk::ImageView),
    pub format: vk::Format,
    pub extent: (u32, u32),
    /// x, y, width, height in target pixels that the canvas maps onto.
    pub viewport: [f32; 4],
    /// Canvas size in UI pixels.
    pub canvas: [f32; 2],
    pub wait: vk::Semaphore,
    pub signal: vk::Semaphore,
}

fn e(r: vk::Result) -> RenderError {
    RenderError::Vulkan(r.to_string())
}

fn words(bytes: &[u8]) -> Vec<u32> {
    bytes.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

fn validate_items(
    items: &[UiItem],
    external_views: &HashMap<u64, (vk::ImageView, (u32, u32))>,
) -> Result<(), RenderError> {
    for (n, it) in items.iter().enumerate() {
        if it.indices.len() % 3 != 0 {
            return Err(RenderError::ShaderInvalid(format!(
                "item {n}: {} indices do not make whole triangles",
                it.indices.len()
            )));
        }
        if let Some(bad) = it.indices.iter().find(|i| **i as usize >= it.vertices.len()) {
            return Err(RenderError::ShaderInvalid(format!(
                "item {n}: index {bad} past {} vertices",
                it.vertices.len()
            )));
        }
        if it.vertices.iter().any(|v| !v.pos.iter().chain(v.uv.iter()).all(|c| c.is_finite())) {
            return Err(RenderError::ShaderInvalid(format!(
                "item {n}: a vertex has a non-finite position or uv"
            )));
        }
        if it
            .texture_id
            .is_some_and(|id| external_views.contains_key(&(UI_NAMESPACE | id)))
        {
            continue;
        }
        let t = &it.texture;
        if t.width == 0 || t.height == 0 || t.rgba8.len() as u64 != t.width as u64 * t.height as u64 * 4 {
            return Err(RenderError::ShaderInvalid(format!(
                "item {n}: texture {}x{} with {} bytes",
                t.width,
                t.height,
                t.rgba8.len()
            )));
        }
    }
    Ok(())
}

/// A finished picture that stays on the GPU; items draw it through `texture_id: Some(id())` until it is dropped.
pub struct KeptUi<'r> {
    r: &'r Renderer,
    id: u64,
    image: OwnedImage,
}

impl KeptUi<'_> {
    pub fn id(&self) -> u64 {
        self.id
    }
}

impl Drop for KeptUi<'_> {
    fn drop(&mut self) {
        // Every draw waits for the GPU, so nothing in flight still reads it.
        self.r.unregister_external_ui_view(self.id);
        self.image.destroy(&self.r.device);
    }
}

impl Renderer {
    /// Draws `items` as `draw_ui` does, into a picture that stays on the GPU under `id`.
    pub fn keep_ui(&self, id: u64, width: u32, height: u32, items: &[UiItem]) -> Result<KeptUi<'_>, RenderError> {
        validate_items(items, &self.resources.borrow().external_views)?;
        let image = OwnedImage::create(
            self,
            vk::Format::R8G8B8A8_UNORM,
            (width, height),
            vk::SampleCountFlags::TYPE_1,
            vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::SAMPLED,
            vk::ImageAspectFlags::COLOR,
        )?;
        let kept = KeptUi { r: self, id, image };
        let mut sc = Scope::default();
        let r = self.draw_ui_inner(&mut sc, width, height, [0.0, 0.0, 0.0, 1.0], items, &Sink::Keep(kept.image.image, kept.image.view));
        sc.destroy(&self.device);
        r?;
        self.register_external_ui_view(id, kept.image.view, kept.image.extent);
        Ok(kept)
    }

    /// Registers an external GPU-resident UI texture view (e.g. `RT_BackdropFinal` or `RT_HeroFinal`).
    /// The caller retains ownership of the `vk::Image` and `vk::ImageView`.
    pub(crate) fn register_external_ui_view(&self, id: u64, view: vk::ImageView, extent: (u32, u32)) {
        self.resources
            .borrow_mut()
            .external_views
            .insert(UI_NAMESPACE | id, (view, extent));
    }

    /// Unregisters a previously registered external UI texture view.
    pub(crate) fn unregister_external_ui_view(&self, id: u64) {
        self.resources.borrow_mut().external_views.remove(&(UI_NAMESPACE | id));
    }

    /// Frees the GPU copy of a UI texture cached under `id` (a superseded glyph atlas, for example). Safe between
    /// draws: every draw waits for the GPU, so nothing in flight still uses it. Unknown ids are ignored.
    pub fn forget_ui_texture(&self, id: u64) {
        if let Some(t) = self.resources.borrow_mut().textures.remove(&(UI_NAMESPACE | id, false)) {
            unsafe {
                self.device.destroy_image_view(t.view, None);
                self.device.destroy_image(t.image, None);
                self.device.free_memory(t.memory, None);
            }
        }
    }

    /// Draws `items` in order over `clear` into a `width` x `height` RGBA16F image whose canvas is the same size.
    pub fn draw_ui(&self, width: u32, height: u32, clear: [f32; 4], items: &[UiItem]) -> Result<RenderedImage, RenderError> {
        if width == 0 || height == 0 {
            return Err(RenderError::Vulkan("zero-sized target".into()));
        }
        validate_items(items, &self.resources.borrow().external_views)?;
        let mut sc = Scope::default();
        let r = self.draw_ui_inner(&mut sc, width, height, clear, items, &Sink::Readback);
        sc.destroy(&self.device);
        r.map(|x| x.expect("readback sink returns an image"))
    }

    /// Draws `items` into an acquired swapchain image and waits until the GPU is done with it.
    pub(crate) fn draw_ui_present(&self, slot: PresentSlot, clear: [f32; 4], items: &[UiItem]) -> Result<(), RenderError> {
        validate_items(items, &self.resources.borrow().external_views)?;
        let (w, h) = slot.extent;
        let mut sc = Scope::default();
        let r = self.draw_ui_inner(&mut sc, w, h, clear, items, &Sink::Present(slot));
        sc.destroy(&self.device);
        r.map(|_| ())
    }

    /// Puts the corners and then the indices of all items into the one buffer that every UI pass uses, and says where the
    /// indices begin. New memory in each frame cost more than drawing what was in it. Every pass waits for its fence, so
    /// nothing reads the buffer any more when the next one writes it.
    fn fill_stream(&self, items: &[UiItem]) -> Result<Option<(vk::Buffer, u64)>, RenderError> {
        let drawn = || items.iter().filter(|i| !i.indices.is_empty());
        let corners: usize = drawn().map(|i| std::mem::size_of_val(i.vertices.as_slice())).sum();
        let order: usize = drawn().map(|i| std::mem::size_of_val(i.indices.as_slice())).sum();
        let need = (corners + order) as u64;
        if need == 0 {
            return Ok(None);
        }
        let mut cache = self.resources.borrow_mut();
        if cache.ui_stream.as_ref().is_none_or(|s| s.size < need) {
            if let Some(old) = cache.ui_stream.take() {
                old.destroy(&self.device);
            }
            cache.ui_stream = Some(UiStream::create(self, need.next_power_of_two().max(1 << 16))?);
        }
        let stream = cache.ui_stream.as_ref().expect("made above");
        let (mut v, mut i) = (0, corners);
        for item in drawn() {
            for (bytes, at) in [(slice_bytes(&item.vertices), &mut v), (slice_bytes(&item.indices), &mut i)] {
                // SAFETY: the two ranges were summed from the same items and fit in `size`, which is mapped whole.
                unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), stream.at.add(*at), bytes.len()) };
                *at += bytes.len();
            }
        }
        Ok(Some((stream.buffer, corners as u64)))
    }

    fn draw_ui_inner(&self, sc: &mut Scope, width: u32, height: u32, clear: [f32; 4], items: &[UiItem], sink: &Sink) -> Result<Option<RenderedImage>, RenderError> {
        use vk::ImageLayout as L;
        let d = &self.device;
        let samples = self.msaa_samples;
        let ds_format = self.depth_stencil_format;
        let range = vk::ImageSubresourceRange { aspect_mask: vk::ImageAspectFlags::COLOR, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: 1 };
        let ds_range = vk::ImageSubresourceRange {
            aspect_mask: vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL,
            base_mip_level: 0,
            level_count: 1,
            base_array_layer: 0,
            layer_count: 1,
        };
        let readback = matches!(sink, Sink::Readback);
        let (color_img, color_view, msaa_color, (ds_img, ds_view), color_format) = match sink {
            Sink::Readback | Sink::Keep(..) => {
                let fmt = if readback { vk::Format::R16G16B16A16_SFLOAT } else { vk::Format::R8G8B8A8_UNORM };
                let (img, v) = if let Sink::Keep(img, v) = sink {
                    (*img, *v)
                } else {
                let img = self.device_image(
                    sc,
                    vk::ImageCreateInfo::default()
                        .image_type(vk::ImageType::TYPE_2D)
                        .format(fmt)
                        .extent(vk::Extent3D { width, height, depth: 1 })
                        .mip_levels(1)
                        .array_layers(1)
                        .samples(vk::SampleCountFlags::TYPE_1)
                        .usage(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC),
                )?;
                let v = unsafe { d.create_image_view(&vk::ImageViewCreateInfo::default().image(img).view_type(vk::ImageViewType::TYPE_2D).format(fmt).subresource_range(range), None) }.map_err(e)?;
                sc.views.push(v);
                (img, v)
                };
                let msaa = if samples != vk::SampleCountFlags::TYPE_1 {
                    let m_img = self.device_image(
                        sc,
                        vk::ImageCreateInfo::default()
                            .image_type(vk::ImageType::TYPE_2D)
                            .format(fmt)
                            .extent(vk::Extent3D { width, height, depth: 1 })
                            .mip_levels(1)
                            .array_layers(1)
                            .samples(samples)
                            .usage(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSIENT_ATTACHMENT),
                    )?;
                    let m_view = unsafe { d.create_image_view(&vk::ImageViewCreateInfo::default().image(m_img).view_type(vk::ImageViewType::TYPE_2D).format(fmt).subresource_range(range), None) }.map_err(e)?;
                    sc.views.push(m_view);
                    Some((m_img, m_view))
                } else {
                    None
                };
                let d_img = self.device_image(
                    sc,
                    vk::ImageCreateInfo::default()
                        .image_type(vk::ImageType::TYPE_2D)
                        .format(ds_format)
                        .extent(vk::Extent3D { width, height, depth: 1 })
                        .mip_levels(1)
                        .array_layers(1)
                        .samples(samples)
                        .usage(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::TRANSIENT_ATTACHMENT),
                )?;
                let d_view = unsafe { d.create_image_view(&vk::ImageViewCreateInfo::default().image(d_img).view_type(vk::ImageViewType::TYPE_2D).format(ds_format).subresource_range(ds_range), None) }.map_err(e)?;
                sc.views.push(d_view);
                (img, v, msaa, (d_img, d_view), fmt)
            }
            Sink::Present(p) => (p.image, p.view, p.msaa_color, p.depth_stencil, p.format),
        };

        // Reuse cached UI shader modules, layouts, sampler, and per-(format, samples, blend, stencil) pipelines across frames.
        let (set_layout, layout, sampler, pipelines) = {
            let mut cache = self.resources.borrow_mut();
            if cache.ui_pipeline.is_none() {
                cache.ui_pipeline = Some(UiPipelineCache::create(d)?);
            }
            let ui_cache = cache.ui_pipeline.as_mut().expect("initialized");
            let mut pipes: Vec<((Blend, StencilMode), vk::Pipeline)> = Vec::new();
            for it in items {
                let key = (it.blend, it.stencil);
                if pipes.iter().any(|(k, _)| *k == key) {
                    continue;
                }
                let p = ui_cache.pipeline_for(
                    d,
                    self.pipeline_cache,
                    color_format,
                    ds_format,
                    samples,
                    it.blend,
                    it.stencil,
                )?;
                pipes.push((key, p));
            }
            (ui_cache.set_layout, ui_cache.layout, ui_cache.sampler, pipes)
        };
        let layouts = [set_layout];

        struct Prepared {
            blend: Blend,
            stencil: StencilMode,
            /// Only there, when not everywhere.
            within: Option<vk::Rect2D>,
            first_vertex: i32,
            first_index: u32,
            index_count: u32,
            set: vk::DescriptorSet,
            texture_image: vk::Image,
            staging: Option<vk::Buffer>,
            extent: (u32, u32),
            mip_levels: u32,
        }
        let pool_sizes = [vk::DescriptorPoolSize::default().ty(vk::DescriptorType::COMBINED_IMAGE_SAMPLER).descriptor_count(items.len().max(1) as u32)];
        let pool = unsafe { d.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(items.len().max(1) as u32).pool_sizes(&pool_sizes), None) }.map_err(e)?;
        sc.pools.push(pool);
        let mut prepared: Vec<Prepared> = Vec::new();
        let (canvas, vp) = match sink {
            Sink::Readback | Sink::Keep(..) => ([width as f32, height as f32], [0.0, 0.0, width as f32, height as f32]),
            Sink::Present(p) => (p.canvas, p.viewport),
        };
        let mut pending: Vec<((u64, bool), CachedTexture)> = Vec::new();
        let drawn = || items.iter().filter(|i| !i.indices.is_empty());
        let stream = self.fill_stream(items)?;
        let (mut next_vertex, mut next_index) = (0i32, 0u32);
        for it in drawn() {
            let (first_vertex, first_index) = (next_vertex, next_index);
            next_vertex += it.vertices.len() as i32;
            next_index += it.indices.len() as u32;
            let mut within = None;
            if matches!(it.blend, Blend::GlassShade | Blend::GlassLight) {
                let Some(b) = glass_box(it) else { continue };
                let on = |v: f32, k: usize, end: u32, pad: f32| (vp[k] + v / canvas[k] * vp[k + 2] + pad).clamp(0.0, end as f32) as u32;
                let (l, t) = (on(b[0], 0, width, -1.0), on(b[1], 1, height, -1.0));
                let (r, d) = (on(b[2], 0, width, 2.0), on(b[3], 1, height, 2.0));
                if r <= l || d <= t {
                    continue;
                }
                within = Some(vk::Rect2D { offset: vk::Offset2D { x: l as i32, y: t as i32 }, extent: vk::Extent2D { width: r - l, height: d - t } });
            }
            let t = &it.texture;
            let key = it.texture_id.map(|id| (UI_NAMESPACE | id, false));
            let ext_view = it
                .texture_id
                .and_then(|id| self.resources.borrow().external_views.get(&(UI_NAMESPACE | id)).copied());
            let (timg, tview, staging, mip_levels) = if let Some((view, _)) = ext_view {
                (vk::Image::null(), view, None, 1)
            } else {
                // Also what an earlier item of this very frame brings: the sheet of sprites is large, and dozens share it.
                let cached = key.and_then(|k| {
                    let cache = self.resources.borrow();
                    let new = pending.iter().filter(|p| p.0 == k).map(|p| &p.1);
                    let found = cache.textures.get(&k).into_iter().chain(new).find(|x| x.extent == (t.width, t.height));
                    found.map(|x| (x.image, x.view))
                });
                match cached {
                    Some((img, view)) => (img, view, None, 1),
                    None => {
                        let mips = if self.mipmap_blit_supported && (t.width > 1 || t.height > 1) {
                            (t.width.max(t.height) as f32).log2().floor() as u32 + 1
                        } else {
                            1
                        };
                        let mip_range = vk::ImageSubresourceRange {
                            aspect_mask: vk::ImageAspectFlags::COLOR,
                            base_mip_level: 0,
                            level_count: mips,
                            base_array_layer: 0,
                            layer_count: 1,
                        };
                        let usage = if mips > 1 {
                            vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::TRANSFER_SRC
                        } else {
                            vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST
                        };
                        let img = self.device_image(
                            sc,
                            vk::ImageCreateInfo::default()
                                .image_type(vk::ImageType::TYPE_2D)
                                .format(vk::Format::R8G8B8A8_UNORM)
                                .extent(vk::Extent3D { width: t.width, height: t.height, depth: 1 })
                                .mip_levels(mips)
                                .array_layers(1)
                                .samples(vk::SampleCountFlags::TYPE_1)
                                .usage(usage),
                        )?;
                        let mem = *sc.memories.last().expect("device_image registered its memory");
                        let view = unsafe { d.create_image_view(&vk::ImageViewCreateInfo::default().image(img).view_type(vk::ImageViewType::TYPE_2D).format(vk::Format::R8G8B8A8_UNORM).subresource_range(mip_range), None) }.map_err(e)?;
                        sc.views.push(view);
                        let staging = self.host_buffer(sc, vk::BufferUsageFlags::TRANSFER_SRC, &t.rgba8)?;
                        if let Some(k) = key {
                            pending.push((k, CachedTexture { image: img, view, memory: mem, extent: (t.width, t.height) }));
                        }
                        (img, view, Some(staging), mips)
                    }
                }
            };
            let set = unsafe { d.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&layouts)) }.map_err(e)?[0];
            let info = [vk::DescriptorImageInfo::default().image_view(tview).sampler(sampler).image_layout(L::SHADER_READ_ONLY_OPTIMAL)];
            let write = vk::WriteDescriptorSet::default().dst_set(set).dst_binding(0).descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER).image_info(&info);
            unsafe { d.update_descriptor_sets(&[write], &[]) };
            prepared.push(Prepared {
                blend: it.blend,
                stencil: it.stencil,
                within,
                first_vertex,
                first_index,
                index_count: it.indices.len() as u32,
                set,
                texture_image: timg,
                staging,
                extent: (t.width, t.height),
                mip_levels,
            });
        }

        let out_size = if readback { (width as u64) * (height as u64) * 8 } else { 0 };
        let (out_buf, out_mem) = if readback {
            let out_buf = unsafe { d.create_buffer(&vk::BufferCreateInfo::default().size(out_size).usage(vk::BufferUsageFlags::TRANSFER_DST), None) }.map_err(e)?;
            sc.buffers.push(out_buf);
            let req = unsafe { d.get_buffer_memory_requirements(out_buf) };
            let mt = self.memory_type(req.memory_type_bits, vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT)?;
            let out_mem = unsafe { d.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(mt), None) }.map_err(e)?;
            sc.memories.push(out_mem);
            unsafe { d.bind_buffer_memory(out_buf, out_mem, 0) }.map_err(e)?;
            (out_buf, out_mem)
        } else {
            (vk::Buffer::null(), vk::DeviceMemory::null())
        };

        let cb = unsafe { d.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(self.pool).level(vk::CommandBufferLevel::PRIMARY).command_buffer_count(1)) }.map_err(e)?[0];
        let fence = unsafe { d.create_fence(&vk::FenceCreateInfo::default(), None) }.map_err(e)?;
        let result = (|| -> Result<(), RenderError> {
            let barrier_range = |img, subrange, old, new, src_acc, dst_acc, src_stage, dst_stage| unsafe {
                let b = vk::ImageMemoryBarrier::default()
                    .old_layout(old)
                    .new_layout(new)
                    .src_access_mask(src_acc)
                    .dst_access_mask(dst_acc)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(img)
                    .subresource_range(subrange);
                d.cmd_pipeline_barrier(cb, src_stage, dst_stage, vk::DependencyFlags::empty(), &[], &[], &[b]);
            };
            let barrier = |img, old, new, src_acc, dst_acc, src_stage, dst_stage| {
                barrier_range(img, range, old, new, src_acc, dst_acc, src_stage, dst_stage);
            };
            unsafe { d.begin_command_buffer(cb, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT)) }.map_err(e)?;
            for p in prepared.iter().filter(|p| p.staging.is_some()) {
                let full_mips = vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: p.mip_levels,
                    base_array_layer: 0,
                    layer_count: 1,
                };
                barrier_range(p.texture_image, full_mips, L::UNDEFINED, L::TRANSFER_DST_OPTIMAL, vk::AccessFlags::empty(), vk::AccessFlags::TRANSFER_WRITE, vk::PipelineStageFlags::TOP_OF_PIPE, vk::PipelineStageFlags::TRANSFER);
                let region = vk::BufferImageCopy::default().image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 }).image_extent(vk::Extent3D { width: p.extent.0, height: p.extent.1, depth: 1 });
                unsafe { d.cmd_copy_buffer_to_image(cb, p.staging.expect("filtered to uploads"), p.texture_image, L::TRANSFER_DST_OPTIMAL, &[region]) };
                let mut mw = p.extent.0 as i32;
                let mut mh = p.extent.1 as i32;
                for level in 1..p.mip_levels {
                    let prev_sub = vk::ImageSubresourceRange { aspect_mask: vk::ImageAspectFlags::COLOR, base_mip_level: level - 1, level_count: 1, base_array_layer: 0, layer_count: 1 };
                    barrier_range(p.texture_image, prev_sub, L::TRANSFER_DST_OPTIMAL, L::TRANSFER_SRC_OPTIMAL, vk::AccessFlags::TRANSFER_WRITE, vk::AccessFlags::TRANSFER_READ, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::TRANSFER);
                    let nw = (mw / 2).max(1);
                    let nh = (mh / 2).max(1);
                    let blit = vk::ImageBlit::default()
                        .src_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: level - 1, base_array_layer: 0, layer_count: 1 })
                        .src_offsets([vk::Offset3D { x: 0, y: 0, z: 0 }, vk::Offset3D { x: mw, y: mh, z: 1 }])
                        .dst_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: level, base_array_layer: 0, layer_count: 1 })
                        .dst_offsets([vk::Offset3D { x: 0, y: 0, z: 0 }, vk::Offset3D { x: nw, y: nh, z: 1 }]);
                    unsafe {
                        d.cmd_blit_image(cb, p.texture_image, L::TRANSFER_SRC_OPTIMAL, p.texture_image, L::TRANSFER_DST_OPTIMAL, &[blit], vk::Filter::LINEAR);
                    }
                    barrier_range(p.texture_image, prev_sub, L::TRANSFER_SRC_OPTIMAL, L::SHADER_READ_ONLY_OPTIMAL, vk::AccessFlags::TRANSFER_READ, vk::AccessFlags::SHADER_READ, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::FRAGMENT_SHADER);
                    mw = nw;
                    mh = nh;
                }
                let last_sub = vk::ImageSubresourceRange { aspect_mask: vk::ImageAspectFlags::COLOR, base_mip_level: p.mip_levels - 1, level_count: 1, base_array_layer: 0, layer_count: 1 };
                barrier_range(p.texture_image, last_sub, L::TRANSFER_DST_OPTIMAL, L::SHADER_READ_ONLY_OPTIMAL, vk::AccessFlags::TRANSFER_WRITE, vk::AccessFlags::SHADER_READ, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::FRAGMENT_SHADER);
            }
            barrier(color_img, L::UNDEFINED, L::COLOR_ATTACHMENT_OPTIMAL, vk::AccessFlags::empty(), vk::AccessFlags::COLOR_ATTACHMENT_WRITE, vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT, vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT);
            if let Some((m_img, _)) = msaa_color {
                barrier(m_img, L::UNDEFINED, L::COLOR_ATTACHMENT_OPTIMAL, vk::AccessFlags::empty(), vk::AccessFlags::COLOR_ATTACHMENT_WRITE, vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT, vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT);
            }
            barrier_range(
                ds_img,
                ds_range,
                L::UNDEFINED,
                L::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
                vk::AccessFlags::empty(),
                vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_READ,
                vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS | vk::PipelineStageFlags::LATE_FRAGMENT_TESTS,
                vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS | vk::PipelineStageFlags::LATE_FRAGMENT_TESTS,
            );

            let catt = [if let Some((_, m_view)) = msaa_color {
                vk::RenderingAttachmentInfo::default()
                    .image_view(m_view)
                    .image_layout(L::COLOR_ATTACHMENT_OPTIMAL)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .store_op(vk::AttachmentStoreOp::DONT_CARE)
                    .resolve_mode(vk::ResolveModeFlags::AVERAGE)
                    .resolve_image_view(color_view)
                    .resolve_image_layout(L::COLOR_ATTACHMENT_OPTIMAL)
                    .clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: clear } })
            } else {
                vk::RenderingAttachmentInfo::default()
                    .image_view(color_view)
                    .image_layout(L::COLOR_ATTACHMENT_OPTIMAL)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .store_op(vk::AttachmentStoreOp::STORE)
                    .clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: clear } })
            }];
            let ds_att = vk::RenderingAttachmentInfo::default()
                .image_view(ds_view)
                .image_layout(L::DEPTH_STENCIL_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::DONT_CARE)
                .clear_value(vk::ClearValue { depth_stencil: vk::ClearDepthStencilValue { depth: 1.0, stencil: 0 } });
            let ri = vk::RenderingInfo::default()
                .render_area(vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width, height } })
                .layer_count(1)
                .color_attachments(&catt)
                .depth_attachment(&ds_att)
                .stencil_attachment(&ds_att);
            let mut canvas_bytes = [0u8; 8];
            canvas_bytes[..4].copy_from_slice(&canvas[0].to_le_bytes());
            canvas_bytes[4..].copy_from_slice(&canvas[1].to_le_bytes());
            unsafe {
                d.cmd_begin_rendering(cb, &ri);
                d.cmd_set_viewport(cb, 0, &[vk::Viewport { x: vp[0], y: vp[1], width: vp[2], height: vp[3], min_depth: 0.0, max_depth: 1.0 }]);
                let whole = vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width, height } };
                d.cmd_set_scissor(cb, 0, &[whole]);
                let mut last = whole;
                d.cmd_push_constants(cb, layout, vk::ShaderStageFlags::VERTEX, 0, &canvas_bytes);
                if let Some((buffer, indices_at)) = stream {
                    d.cmd_bind_vertex_buffers(cb, 0, &[buffer], &[0]);
                    d.cmd_bind_index_buffer(cb, buffer, indices_at, vk::IndexType::UINT32);
                }
                for p in &prepared {
                    let pipe = pipelines.iter().find(|(k, _)| *k == (p.blend, p.stencil)).expect("pipeline per used blend/stencil").1;
                    let area = p.within.unwrap_or(whole);
                    if area != last {
                        d.cmd_set_scissor(cb, 0, &[area]);
                        last = area;
                    }
                    d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, pipe);
                    d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, layout, 0, &[p.set], &[]);
                    d.cmd_draw_indexed(cb, p.index_count, 1, p.first_index, p.first_vertex, 0);
                }
                d.cmd_end_rendering(cb);
            }
            if readback {
                barrier(color_img, L::COLOR_ATTACHMENT_OPTIMAL, L::TRANSFER_SRC_OPTIMAL, vk::AccessFlags::COLOR_ATTACHMENT_WRITE, vk::AccessFlags::TRANSFER_READ, vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT, vk::PipelineStageFlags::TRANSFER);
                let region = vk::BufferImageCopy::default().image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 }).image_extent(vk::Extent3D { width, height, depth: 1 });
                unsafe {
                    d.cmd_copy_image_to_buffer(cb, color_img, L::TRANSFER_SRC_OPTIMAL, out_buf, &[region]);
                    let host = vk::BufferMemoryBarrier::default().src_access_mask(vk::AccessFlags::TRANSFER_WRITE).dst_access_mask(vk::AccessFlags::HOST_READ).src_queue_family_index(vk::QUEUE_FAMILY_IGNORED).dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED).buffer(out_buf).offset(0).size(vk::WHOLE_SIZE);
                    d.cmd_pipeline_barrier(cb, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::HOST, vk::DependencyFlags::empty(), &[], &[host], &[]);
                }
            } else if let Sink::Keep(..) = sink {
                barrier(color_img, L::COLOR_ATTACHMENT_OPTIMAL, L::SHADER_READ_ONLY_OPTIMAL, vk::AccessFlags::COLOR_ATTACHMENT_WRITE, vk::AccessFlags::SHADER_READ, vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT, vk::PipelineStageFlags::FRAGMENT_SHADER);
            } else {
                barrier(color_img, L::COLOR_ATTACHMENT_OPTIMAL, L::PRESENT_SRC_KHR, vk::AccessFlags::COLOR_ATTACHMENT_WRITE, vk::AccessFlags::empty(), vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT, vk::PipelineStageFlags::BOTTOM_OF_PIPE);
            }
            unsafe {
                d.end_command_buffer(cb).map_err(e)?;
                let cbs = [cb];
                let (waits, wait_stages, signals) = match sink {
                    Sink::Present(p) => ([p.wait], [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT], [p.signal]),
                    Sink::Readback | Sink::Keep(..) => ([vk::Semaphore::null()], [vk::PipelineStageFlags::empty()], [vk::Semaphore::null()]),
                };
                let mut si = vk::SubmitInfo::default().command_buffers(&cbs);
                if matches!(sink, Sink::Present(_)) {
                    si = si.wait_semaphores(&waits).wait_dst_stage_mask(&wait_stages).signal_semaphores(&signals);
                }
                d.queue_submit(self.queue, &[si], fence).map_err(e)?;
                d.wait_for_fences(&[fence], true, u64::MAX).map_err(e)?;
            }
            Ok(())
        })();
        unsafe {
            d.destroy_fence(fence, None);
            d.free_command_buffers(self.pool, &[cb]);
        }
        result?;
        // Its fence stands for everything before it on the queue too.
        self.settle()?;
        {
            let mut cache = self.resources.borrow_mut();
            for (k, t) in pending {
                if let std::collections::hash_map::Entry::Vacant(slot) = cache.textures.entry(k) {
                    sc.images.retain(|i| *i != t.image);
                    sc.views.retain(|v| *v != t.view);
                    sc.memories.retain(|m| *m != t.memory);
                    slot.insert(t);
                }
            }
        }
        if !readback {
            return Ok(None);
        }
        let rgba = unsafe {
            let p = d.map_memory(out_mem, 0, out_size, vk::MemoryMapFlags::empty()).map_err(e)?;
            let halves = std::slice::from_raw_parts(p as *const u16, (out_size / 2) as usize);
            let v: Vec<f32> = halves.iter().map(|h| f16_to_f32(*h)).collect();
            d.unmap_memory(out_mem);
            v
        };
        Ok(Some(RenderedImage { width, height, rgba }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Policy;

    #[test]
    fn forget_ui_texture_frees_the_cache_entry_and_the_id_can_be_reused() {
        let r = match Renderer::new(Policy::intel_igpu()) {
            Ok(r) => r,
            Err(e) => {
                assert!(std::env::var("P3R_REQUIRE_GPU").as_deref() != Ok("1"), "no gpu: {e}");
                return;
            }
        };
        let tex = |v| Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![v; 4] });
        let v = |x: f32, y: f32| UiVertex { pos: [x, y], uv: [0.0, 0.0], rgba: [255; 4] };
        let item = |t| UiItem { vertices: vec![v(0.0, 0.0), v(4.0, 0.0), v(0.0, 4.0)], indices: vec![0, 1, 2], texture: t, texture_id: Some(77), blend: Blend::Alpha, stencil: StencilMode::None };
        r.draw_ui(4, 4, [0.0; 4], &[item(tex(255))]).unwrap();
        assert_eq!(r.resources.borrow().textures.len(), 1);
        r.forget_ui_texture(77);
        assert_eq!(r.resources.borrow().textures.len(), 0);
        r.forget_ui_texture(77); // unknown id: no panic
        let img = r.draw_ui(4, 4, [0.0; 4], &[item(tex(0))]).unwrap();
        assert_eq!(r.resources.borrow().textures.len(), 1, "uploaded afresh after being forgotten");
        assert!(img.rgba[0..3].iter().all(|c| *c == 0.0), "the new bytes are used, not the freed texture");
    }

    #[test]
    fn a_texture_many_items_share_is_uploaded_once_in_its_first_frame() {
        let r = match Renderer::new(Policy::intel_igpu()) {
            Ok(r) => r,
            Err(e) => {
                assert!(std::env::var("P3R_REQUIRE_GPU").as_deref() != Ok("1"), "no gpu: {e}");
                return;
            }
        };
        // An id stands for one picture. Giving it two shows which of them went to the GPU.
        let square = |x: f32, c: [u8; 4]| {
            let v = |x: f32, y: f32| UiVertex { pos: [x, y], uv: [0.0, 0.0], rgba: [255; 4] };
            let texture = Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: c.to_vec() });
            UiItem { vertices: vec![v(x, 0.0), v(x + 4.0, 0.0), v(x, 8.0), v(x + 4.0, 8.0)], indices: vec![0, 1, 2, 2, 1, 3], texture, texture_id: Some(5), blend: Blend::Alpha, stencil: StencilMode::None }
        };
        let img = r.draw_ui(8, 8, [0.0; 4], &[square(0.0, [255, 0, 0, 255]), square(4.0, [0, 0, 255, 255])]).unwrap();
        assert_eq!(&img.rgba[7 * 4..7 * 4 + 3], &[1.0, 0.0, 0.0]);
    }

    #[test]
    fn glass_is_only_looked_for_where_its_pieces_lie() {
        let mut rgba8 = vec![0; 10 * 12 * 4];
        for (x, y, piece) in [(2, 3, 1), (4, 3, 1), (7, 8, 2)] {
            rgba8[(y * 10 + x) * 4 + 1] = piece;
        }
        let texture = Arc::new(Texture { width: 10, height: 12, srgb: false, rgba8 });
        let v = |x: f32, y: f32, pieces| UiVertex { pos: [100.0 + x * 50.0, y * 100.0], uv: [x, y], rgba: [0, 0, 0, pieces] };
        let glass = |p| UiItem { vertices: vec![v(0.0, 0.0, p), v(1.0, 0.0, p), v(0.0, 1.0, p), v(1.0, 1.0, p)], indices: vec![0, 1, 2, 2, 1, 3], texture: texture.clone(), texture_id: None, blend: Blend::GlassShade, stencil: StencilMode::None };
        let near = |p, want: [f32; 4]| {
            let got = glass_box(&glass(p)).expect("a piece is there");
            assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 0.01), "{got:?}");
        };
        // A texel is 5 wide and 10 high here, and one more is left on each side.
        near(1, [105.0, 20.0, 130.0, 50.0]);
        near(2, [130.0, 70.0, 145.0, 100.0]);
        near(3, [105.0, 20.0, 145.0, 100.0]);
        assert_eq!((glass_box(&glass(0)), glass_box(&glass(4))), (None, None), "nothing asked for, or nothing there");
    }

    #[test]
    fn a_later_pass_with_more_corners_leaves_nothing_of_the_one_before() {
        let r = match Renderer::new(Policy::intel_igpu()) {
            Ok(r) => r,
            Err(e) => {
                assert!(std::env::var("P3R_REQUIRE_GPU").as_deref() != Ok("1"), "no gpu: {e}");
                return;
            }
        };
        let white = Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] });
        let square = |x: f32, rgba| {
            let v = |x: f32, y: f32| UiVertex { pos: [x, y], uv: [0.0, 0.0], rgba };
            UiItem { vertices: vec![v(x, 0.0), v(x + 4.0, 0.0), v(x, 8.0), v(x + 4.0, 8.0)], indices: vec![0, 1, 2, 2, 1, 3], texture: Arc::clone(&white), texture_id: Some(1), blend: Blend::Alpha, stencil: StencilMode::None }
        };
        let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
        let two = [square(0.0, red), square(4.0, blue)];
        let small = r.draw_ui(8, 8, [0.0; 4], &two).unwrap();
        // Enough to outgrow the first buffer, all under the two squares.
        let many: Vec<UiItem> = (0..2000).map(|_| square(0.0, blue)).chain(two.clone()).collect();
        assert_eq!(r.draw_ui(8, 8, [0.0; 4], &many).unwrap().rgba, small.rgba);
        assert_eq!(r.draw_ui(8, 8, [0.0; 4], &two).unwrap().rgba, small.rgba);
        assert_eq!(&small.rgba[..3], &[1.0, 0.0, 0.0]);
        assert_eq!(&small.rgba[7 * 4..7 * 4 + 3], &[0.0, 0.0, 1.0]);
    }

    #[test]
    fn ui_textures_live_in_their_own_cache_namespace() {
        let r = match Renderer::new(Policy::intel_igpu()) {
            Ok(r) => r,
            Err(e) => {
                assert!(std::env::var("P3R_REQUIRE_GPU").as_deref() != Ok("1"), "no gpu: {e}");
                return;
            }
        };
        let white = Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] });
        let v = |x: f32, y: f32| UiVertex { pos: [x, y], uv: [0.0, 0.0], rgba: [255; 4] };
        let item = UiItem { vertices: vec![v(0.0, 0.0), v(4.0, 0.0), v(0.0, 4.0)], indices: vec![0, 1, 2], texture: white, texture_id: Some(1), blend: Blend::Alpha, stencil: StencilMode::None };
        r.draw_ui(4, 4, [0.0; 4], &[item]).unwrap();
        let cache = r.resources.borrow();
        // The skinned pass numbers its textures from 1 upwards: a UI texture must never share its key.
        assert!(!cache.textures.contains_key(&(1, false)) && !cache.textures.contains_key(&(1, true)), "{:?}", cache.textures.keys().collect::<Vec<_>>());
        assert_eq!(cache.textures.len(), 1);
    }

    #[test]
    fn ui_pipeline_cache_reuses_pipelines_across_calls() {
        let r = match Renderer::new(Policy::intel_igpu()) {
            Ok(r) => r,
            Err(e) => {
                assert!(std::env::var("P3R_REQUIRE_GPU").as_deref() != Ok("1"), "no gpu: {e}");
                return;
            }
        };
        let white = Arc::new(Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] });
        let v = |x: f32, y: f32| UiVertex { pos: [x, y], uv: [0.0, 0.0], rgba: [255; 4] };
        let item = |blend| UiItem {
            vertices: vec![v(0.0, 0.0), v(4.0, 0.0), v(0.0, 4.0)],
            indices: vec![0, 1, 2],
            texture: Arc::clone(&white),
            texture_id: Some(1),
            blend,
            stencil: StencilMode::None,
        };
        let a = r.draw_ui(4, 4, [0.0; 4], &[item(Blend::Alpha)]).unwrap();
        assert_eq!(r.resources.borrow().ui_pipeline.as_ref().unwrap().pipelines.len(), 1);
        let b = r.draw_ui(4, 4, [0.0; 4], &[item(Blend::Alpha)]).unwrap();
        assert_eq!(a.rgba, b.rgba);
        assert_eq!(r.resources.borrow().ui_pipeline.as_ref().unwrap().pipelines.len(), 1);
        let _ = r.draw_ui(4, 4, [0.0; 4], &[item(Blend::Additive)]).unwrap();
        assert_eq!(r.resources.borrow().ui_pipeline.as_ref().unwrap().pipelines.len(), 2);
    }
}
