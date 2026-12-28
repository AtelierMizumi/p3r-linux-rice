//! Draws skinned geometry with the game's own translated SPIR-V (vertex + pixel) into an
//! RGBA16F image and reads it back as linear floats. Pipeline layout, vertex inputs and
//! descriptor kinds come from reflecting the shaders; the only choices made here are the
//! per-stage descriptor-set numbers (the translated modules put every class in set 0 with
//! colliding binding numbers) and which of our buffers feeds a block, decided by block size.
use crate::cbuffers::CBuffer;
use crate::mesh_gpu::{AttrFormat, VertexStream};
use crate::target::Renderer;
use crate::RenderError;
use ash::vk;
use p3r_data::{reflect, remap_sets, DescKind, Stage, Texture};

fn e(r: vk::Result) -> RenderError {
    RenderError::Vulkan(r.to_string())
}

/// Descriptor set numbers after remapping: vertex UBOs 0, vertex texel buffers 1, pixel UBOs 2,
/// pixel sampled images 3, pixel samplers 4.
pub fn set_for(stage: Stage, kind: DescKind) -> u32 {
    match (stage, kind) {
        (Stage::Vertex, DescKind::UniformBuffer { .. }) => 0,
        (Stage::Vertex, _) => 1,
        (Stage::Fragment, DescKind::UniformBuffer { .. }) => 2,
        (Stage::Fragment, DescKind::SampledImage2D) => 3,
        (Stage::Fragment, _) => 4,
    }
}
const SET_COUNT: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cull {
    None,
    Back,
    Front,
}

pub struct SkinnedDraw<'a> {
    pub vertex_spv: &'a [u8],
    pub pixel_spv: &'a [u8],
    pub stream: &'a VertexStream,
    pub indices: &'a [u32],
    pub vertex_factory: &'a CBuffer,
    pub view: &'a CBuffer,
    pub primitive: &'a CBuffer,
    pub material: &'a CBuffer,
    pub bones: &'a [[f32; 4]],
    pub texture: &'a Texture,
    /// Sample the texture through an sRGB view (hardware decode to linear) instead of raw UNORM.
    pub srgb_view: bool,
    pub cull: Cull,
    /// Caller-chosen ids that let the renderer keep this draw's GPU texture and vertex/index buffers between
    /// calls. The contract: the same id always means the same bytes. `None` uploads afresh every call.
    pub cache: Option<DrawIds>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawIds {
    pub texture: u64,
    pub geometry: u64,
}

pub(crate) struct CachedTexture {
    pub(crate) image: vk::Image,
    pub(crate) view: vk::ImageView,
    pub(crate) memory: vk::DeviceMemory,
    pub(crate) extent: (u32, u32),
}
struct CachedGeometry {
    vbuf: vk::Buffer,
    vmem: vk::DeviceMemory,
    ibuf: vk::Buffer,
    imem: vk::DeviceMemory,
    vbytes: usize,
    indices: usize,
}
/// GPU resources kept between `draw_skinned` and `draw_ui` calls, owned by the `Renderer`.
#[derive(Default)]
pub(crate) struct ResourceCache {
    pub(crate) textures: std::collections::HashMap<(u64, bool), CachedTexture>,
    pub(crate) external_views: std::collections::HashMap<u64, (vk::ImageView, (u32, u32))>,
    geometry: std::collections::HashMap<u64, CachedGeometry>,
    pub(crate) ui_pipeline: Option<crate::ui_pass::UiPipelineCache>,
    pub(crate) ui_stream: Option<crate::ui_pass::UiStream>,
}
impl ResourceCache {
    pub(crate) fn destroy(&mut self, d: &ash::Device) {
        if let Some(mut ui) = self.ui_pipeline.take() {
            ui.destroy(d);
        }
        if let Some(stream) = self.ui_stream.take() {
            stream.destroy(d);
        }
        unsafe {
            for (_, t) in self.textures.drain() {
                d.destroy_image_view(t.view, None);
                d.destroy_image(t.image, None);
                d.free_memory(t.memory, None);
            }
            for (_, g) in self.geometry.drain() {
                d.destroy_buffer(g.vbuf, None);
                d.free_memory(g.vmem, None);
                d.destroy_buffer(g.ibuf, None);
                d.free_memory(g.imem, None);
            }
        }
    }
}

/// Resources created this call that become cache entries once the submission succeeded.
struct PendingTexture {
    key: (u64, bool),
    entry: CachedTexture,
}
struct PendingGeometry {
    key: u64,
    entry: CachedGeometry,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderedImage {
    pub width: u32,
    pub height: u32,
    /// Linear RGBA, row-major, top row first.
    pub rgba: Vec<f32>,
}

/// Frees Vulkan objects in reverse creation order, also on early return.
#[derive(Default)]
pub(crate) struct Scope {
    pub(crate) buffers: Vec<vk::Buffer>,
    pub(crate) memories: Vec<vk::DeviceMemory>,
    pub(crate) images: Vec<vk::Image>,
    pub(crate) views: Vec<vk::ImageView>,
    pub(crate) buffer_views: Vec<vk::BufferView>,
    pub(crate) samplers: Vec<vk::Sampler>,
    pub(crate) modules: Vec<vk::ShaderModule>,
    pub(crate) set_layouts: Vec<vk::DescriptorSetLayout>,
    pub(crate) pipeline_layouts: Vec<vk::PipelineLayout>,
    pub(crate) pipelines: Vec<vk::Pipeline>,
    pub(crate) pools: Vec<vk::DescriptorPool>,
}
impl Scope {
    pub(crate) fn destroy(&mut self, d: &ash::Device) {
        unsafe {
            for x in self.pipelines.drain(..) { d.destroy_pipeline(x, None) }
            for x in self.pipeline_layouts.drain(..) { d.destroy_pipeline_layout(x, None) }
            for x in self.pools.drain(..) { d.destroy_descriptor_pool(x, None) }
            for x in self.set_layouts.drain(..) { d.destroy_descriptor_set_layout(x, None) }
            for x in self.modules.drain(..) { d.destroy_shader_module(x, None) }
            for x in self.samplers.drain(..) { d.destroy_sampler(x, None) }
            for x in self.buffer_views.drain(..) { d.destroy_buffer_view(x, None) }
            for x in self.views.drain(..) { d.destroy_image_view(x, None) }
            for x in self.images.drain(..) { d.destroy_image(x, None) }
            for x in self.buffers.drain(..) { d.destroy_buffer(x, None) }
            for x in self.memories.drain(..) { d.free_memory(x, None) }
        }
    }
}

fn vk_format(f: AttrFormat) -> vk::Format {
    match f {
        AttrFormat::F32x2 => vk::Format::R32G32_SFLOAT,
        AttrFormat::F32x3 => vk::Format::R32G32B32_SFLOAT,
        AttrFormat::F32x4 => vk::Format::R32G32B32A32_SFLOAT,
        AttrFormat::U32x4 => vk::Format::R32G32B32A32_UINT,
    }
}

/// IEEE half to f32.
pub fn f16_to_f32(h: u16) -> f32 {
    let (s, e, m) = ((h >> 15) & 1, (h >> 10) & 0x1f, (h & 0x3ff) as u32);
    let sign = if s == 1 { -1.0f32 } else { 1.0 };
    match e {
        0 => sign * (m as f32) * 2f32.powi(-24),
        31 => if m == 0 { sign * f32::INFINITY } else { f32::NAN },
        _ => sign * (1.0 + m as f32 / 1024.0) * 2f32.powi(e as i32 - 15),
    }
}

impl Renderer {
    pub(crate) fn host_buffer(&self, sc: &mut Scope, usage: vk::BufferUsageFlags, data: &[u8]) -> Result<vk::Buffer, RenderError> {
        let d = &self.device;
        let size = data.len().max(16) as u64;
        let buf = unsafe { d.create_buffer(&vk::BufferCreateInfo::default().size(size).usage(usage), None) }.map_err(e)?;
        sc.buffers.push(buf);
        let req = unsafe { d.get_buffer_memory_requirements(buf) };
        let mt = self.memory_type(req.memory_type_bits, vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT)?;
        let mem = unsafe { d.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(mt), None) }.map_err(e)?;
        sc.memories.push(mem);
        unsafe {
            d.bind_buffer_memory(buf, mem, 0).map_err(e)?;
            let p = d.map_memory(mem, 0, size, vk::MemoryMapFlags::empty()).map_err(e)?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), p as *mut u8, data.len());
            d.unmap_memory(mem);
        }
        Ok(buf)
    }

    pub(crate) fn device_image(&self, sc: &mut Scope, ci: vk::ImageCreateInfo) -> Result<vk::Image, RenderError> {
        let d = &self.device;
        let img = unsafe { d.create_image(&ci, None) }.map_err(e)?;
        sc.images.push(img);
        let req = unsafe { d.get_image_memory_requirements(img) };
        let mt = self.memory_type(req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
        let mem = unsafe { d.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(mt), None) }.map_err(e)?;
        sc.memories.push(mem);
        unsafe { d.bind_image_memory(img, mem, 0) }.map_err(e)?;
        Ok(img)
    }

    /// Renders `draws` (in order, sharing one depth buffer) into a `width` x `height` RGBA16F
    /// image cleared to `clear`, using a flipped viewport so clip-space +Y is the top of the
    /// image, as in D3D.
    pub fn draw_skinned(&self, width: u32, height: u32, clear: [f32; 4], draws: &[SkinnedDraw]) -> Result<RenderedImage, RenderError> {
        let mut sc = Scope::default();
        let r = self.draw_skinned_inner(&mut sc, width, height, clear, draws);
        sc.destroy(&self.device);
        r
    }

    fn draw_skinned_inner(&self, sc: &mut Scope, width: u32, height: u32, clear: [f32; 4], draws: &[SkinnedDraw]) -> Result<RenderedImage, RenderError> {
        use vk::ImageLayout as L;
        let d = &self.device;
        if width == 0 || height == 0 {
            return Err(RenderError::Vulkan("zero-sized target".into()));
        }
        let color_img = self.device_image(
            sc,
            vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(vk::Format::R16G16B16A16_SFLOAT)
                .extent(vk::Extent3D { width, height, depth: 1 })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .usage(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC),
        )?;
        let depth_img = self.device_image(
            sc,
            vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(vk::Format::D32_SFLOAT)
                .extent(vk::Extent3D { width, height, depth: 1 })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .usage(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT),
        )?;
        let range = |aspect| vk::ImageSubresourceRange { aspect_mask: aspect, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: 1 };
        let mk_view = |sc: &mut Scope, img, fmt, aspect| -> Result<vk::ImageView, RenderError> {
            let v = unsafe { d.create_image_view(&vk::ImageViewCreateInfo::default().image(img).view_type(vk::ImageViewType::TYPE_2D).format(fmt).subresource_range(range(aspect)), None) }.map_err(e)?;
            sc.views.push(v);
            Ok(v)
        };
        let color_view = mk_view(sc, color_img, vk::Format::R16G16B16A16_SFLOAT, vk::ImageAspectFlags::COLOR)?;
        let depth_view = mk_view(sc, depth_img, vk::Format::D32_SFLOAT, vk::ImageAspectFlags::DEPTH)?;

        // Per-draw GPU resources, prepared before recording.
        struct Prepared {
            pipeline: vk::Pipeline,
            layout: vk::PipelineLayout,
            sets: Vec<vk::DescriptorSet>,
            vbuf: vk::Buffer,
            ibuf: vk::Buffer,
            index_count: u32,
            texture_image: vk::Image,
            /// `None` when the texture is already on the GPU in `SHADER_READ_ONLY_OPTIMAL` layout.
            staging: Option<vk::Buffer>,
            tex_extent: (u32, u32),
        }
        let mut prepared = Vec::new();
        let mut pending_tex: Vec<PendingTexture> = Vec::new();
        let mut pending_geo: Vec<PendingGeometry> = Vec::new();
        for dr in draws {
            let vs_info = reflect(dr.vertex_spv).map_err(|x| RenderError::ShaderInvalid(x.to_string()))?;
            let ps_info = reflect(dr.pixel_spv).map_err(|x| RenderError::ShaderInvalid(x.to_string()))?;
            if vs_info.stage != Stage::Vertex || ps_info.stage != Stage::Fragment {
                return Err(RenderError::ShaderInvalid("vertex/pixel modules have the wrong stages".into()));
            }
            let vs_bytes = remap_sets(dr.vertex_spv, set_for).map_err(|x| RenderError::ShaderInvalid(x.to_string()))?;
            let ps_bytes = remap_sets(dr.pixel_spv, set_for).map_err(|x| RenderError::ShaderInvalid(x.to_string()))?;
            let (vs_info, ps_info) = (reflect(&vs_bytes).unwrap(), reflect(&ps_bytes).unwrap());
            // One texture and one sampler are supported; a module that declares more would otherwise get the
            // same texture bound to every slot.
            let count = |k: DescKind| ps_info.descriptors.iter().filter(|x| x.kind == k).count();
            let (images, samplers) = (count(DescKind::SampledImage2D), count(DescKind::Sampler));
            if images > 1 || samplers > 1 {
                return Err(RenderError::ShaderInvalid(format!("pixel module declares {images} images and {samplers} samplers; only one of each is supported")));
            }
            for i in &vs_info.inputs {
                if !dr.stream.attrs.iter().any(|a| a.0 == i.location) {
                    return Err(RenderError::ShaderInvalid(format!("vertex stream has no attribute for shader location {}", i.location)));
                }
            }
            let module = |sc: &mut Scope, bytes: &[u8]| -> Result<vk::ShaderModule, RenderError> {
                let w = crate::shader::SpirvModule::from_bytes(bytes)?;
                let m = unsafe { d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&w.0), None) }.map_err(e)?;
                sc.modules.push(m);
                Ok(m)
            };
            let (vsm, psm) = (module(sc, &vs_bytes)?, module(sc, &ps_bytes)?);

            // Descriptor set layouts, one per set number, from both stages' reflection.
            let mut layouts = Vec::new();
            for set in 0..SET_COUNT {
                let mut binds = Vec::new();
                for (info, flags) in [(&vs_info, vk::ShaderStageFlags::VERTEX), (&ps_info, vk::ShaderStageFlags::FRAGMENT)] {
                    for ds in info.descriptors.iter().filter(|x| x.set == set) {
                        let ty = match ds.kind {
                            DescKind::UniformBuffer { .. } => vk::DescriptorType::UNIFORM_BUFFER,
                            DescKind::UniformTexelBuffer => vk::DescriptorType::UNIFORM_TEXEL_BUFFER,
                            DescKind::SampledImage2D => vk::DescriptorType::SAMPLED_IMAGE,
                            DescKind::Sampler => vk::DescriptorType::SAMPLER,
                        };
                        binds.push(vk::DescriptorSetLayoutBinding::default().binding(ds.binding).descriptor_type(ty).descriptor_count(1).stage_flags(flags));
                    }
                }
                let l = unsafe { d.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&binds), None) }.map_err(e)?;
                sc.set_layouts.push(l);
                layouts.push(l);
            }
            let layout = unsafe { d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts), None) }.map_err(e)?;
            sc.pipeline_layouts.push(layout);

            // Pipeline.
            let binding_desc = [vk::VertexInputBindingDescription::default().binding(0).stride(dr.stream.stride).input_rate(vk::VertexInputRate::VERTEX)];
            let attr_desc: Vec<_> = vs_info
                .inputs
                .iter()
                .map(|i| {
                    let a = dr.stream.attrs.iter().find(|a| a.0 == i.location).unwrap();
                    vk::VertexInputAttributeDescription::default().location(i.location).binding(0).format(vk_format(a.1)).offset(a.2)
                })
                .collect();
            let vi = vk::PipelineVertexInputStateCreateInfo::default().vertex_binding_descriptions(&binding_desc).vertex_attribute_descriptions(&attr_desc);
            let ia = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
            let vp = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
            let cull = match dr.cull {
                Cull::None => vk::CullModeFlags::NONE,
                Cull::Back => vk::CullModeFlags::BACK,
                Cull::Front => vk::CullModeFlags::FRONT,
            };
            let rs = vk::PipelineRasterizationStateCreateInfo::default().polygon_mode(vk::PolygonMode::FILL).cull_mode(cull).front_face(vk::FrontFace::CLOCKWISE).line_width(1.0);
            let ms = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);
            let ds = vk::PipelineDepthStencilStateCreateInfo::default().depth_test_enable(true).depth_write_enable(true).depth_compare_op(vk::CompareOp::LESS);
            // The pixel shader writes 6 targets; only target 0 carries colour (targets 1..5 are written 0 by this permutation).
            let att = [vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::RGBA)];
            let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&att);
            let dyns = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
            let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dyns);
            let stages = [
                vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(vsm).name(c"main"),
                vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(psm).name(c"main"),
            ];
            let fmts = [vk::Format::R16G16B16A16_SFLOAT];
            let mut rendering = vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&fmts).depth_attachment_format(vk::Format::D32_SFLOAT);
            let pci = vk::GraphicsPipelineCreateInfo::default()
                .stages(&stages)
                .vertex_input_state(&vi)
                .input_assembly_state(&ia)
                .viewport_state(&vp)
                .rasterization_state(&rs)
                .multisample_state(&ms)
                .depth_stencil_state(&ds)
                .color_blend_state(&blend)
                .dynamic_state(&dynamic)
                .layout(layout)
                .push_next(&mut rendering);
            let pipeline = unsafe { d.create_graphics_pipelines(self.pipeline_cache, &[pci], None) }.map_err(|(_, r)| e(r))?[0];
            sc.pipelines.push(pipeline);

            // Buffers: vertex and index data come from the cache when the caller gave an id and the sizes agree.
            let cached_geo = dr.cache.and_then(|c| {
                let cache = self.resources.borrow();
                cache.geometry.get(&c.geometry).filter(|g| g.vbytes == dr.stream.bytes.len() && g.indices == dr.indices.len()).map(|g| (g.vbuf, g.ibuf))
            });
            let (vbuf, ibuf) = match cached_geo {
                Some(b) => b,
                None => {
                    let vbuf = self.host_buffer(sc, vk::BufferUsageFlags::VERTEX_BUFFER, &dr.stream.bytes)?;
                    let vmem = *sc.memories.last().expect("host_buffer registered its memory");
                    let idx_bytes: Vec<u8> = dr.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
                    let ibuf = self.host_buffer(sc, vk::BufferUsageFlags::INDEX_BUFFER, &idx_bytes)?;
                    let imem = *sc.memories.last().expect("host_buffer registered its memory");
                    if let Some(c) = dr.cache {
                        pending_geo.push(PendingGeometry { key: c.geometry, entry: CachedGeometry { vbuf, vmem, ibuf, imem, vbytes: dr.stream.bytes.len(), indices: dr.indices.len() } });
                    }
                    (vbuf, ibuf)
                }
            };
            let ubo = |sc: &mut Scope, c: &CBuffer| self.host_buffer(sc, vk::BufferUsageFlags::UNIFORM_BUFFER, &c.bytes());
            let (vf_b, view_b, prim_b, mat_b) = (ubo(sc, dr.vertex_factory)?, ubo(sc, dr.view)?, ubo(sc, dr.primitive)?, ubo(sc, dr.material)?);
            let bone_bytes: Vec<u8> = dr.bones.iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
            let bone_b = self.host_buffer(sc, vk::BufferUsageFlags::UNIFORM_TEXEL_BUFFER, &bone_bytes)?;
            let bone_view = unsafe { d.create_buffer_view(&vk::BufferViewCreateInfo::default().buffer(bone_b).format(vk::Format::R32G32B32A32_SFLOAT).range(vk::WHOLE_SIZE), None) }.map_err(e)?;
            sc.buffer_views.push(bone_view);

            // Texture (staged), view format decided by the caller.
            let t = dr.texture;
            let tex_fmt = if dr.srgb_view { vk::Format::R8G8B8A8_SRGB } else { vk::Format::R8G8B8A8_UNORM };
            let cached_tex = dr.cache.and_then(|c| {
                let cache = self.resources.borrow();
                cache.textures.get(&(c.texture, dr.srgb_view)).filter(|x| x.extent == (t.width, t.height)).map(|x| (x.image, x.view))
            });
            let (timg, tview, staging) = match cached_tex {
                Some((img, view)) => (img, view, None),
                None => {
                    let timg = self.device_image(
                        sc,
                        vk::ImageCreateInfo::default()
                            .image_type(vk::ImageType::TYPE_2D)
                            .format(tex_fmt)
                            .extent(vk::Extent3D { width: t.width, height: t.height, depth: 1 })
                            .mip_levels(1)
                            .array_layers(1)
                            .samples(vk::SampleCountFlags::TYPE_1)
                            .usage(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST),
                    )?;
                    let tmem = *sc.memories.last().expect("device_image registered its memory");
                    let tview = mk_view(sc, timg, tex_fmt, vk::ImageAspectFlags::COLOR)?;
                    let staging = self.host_buffer(sc, vk::BufferUsageFlags::TRANSFER_SRC, &t.rgba8)?;
                    if let Some(c) = dr.cache {
                        pending_tex.push(PendingTexture { key: (c.texture, dr.srgb_view), entry: CachedTexture { image: timg, view: tview, memory: tmem, extent: (t.width, t.height) } });
                    }
                    (timg, tview, Some(staging))
                }
            };
            let sampler = unsafe {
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
            .map_err(e)?;
            sc.samplers.push(sampler);

            // Descriptors.
            let sizes = [
                vk::DescriptorPoolSize::default().ty(vk::DescriptorType::UNIFORM_BUFFER).descriptor_count(8),
                vk::DescriptorPoolSize::default().ty(vk::DescriptorType::UNIFORM_TEXEL_BUFFER).descriptor_count(1),
                vk::DescriptorPoolSize::default().ty(vk::DescriptorType::SAMPLED_IMAGE).descriptor_count(1),
                vk::DescriptorPoolSize::default().ty(vk::DescriptorType::SAMPLER).descriptor_count(1),
            ];
            let pool = unsafe { d.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(SET_COUNT).pool_sizes(&sizes), None) }.map_err(e)?;
            sc.pools.push(pool);
            let sets = unsafe { d.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&layouts)) }.map_err(e)?;

            let block_buffer = |vec4s: u32| -> Result<(vk::Buffer, u64), RenderError> {
                Ok(match vec4s {
                    2 => (vf_b, dr.vertex_factory.words.len() as u64 * 16),
                    327 => (view_b, dr.view.words.len() as u64 * 16),
                    37 => (prim_b, dr.primitive.words.len() as u64 * 16),
                    n if (n as usize) <= dr.material.words.len() => (mat_b, dr.material.words.len() as u64 * 16),
                    n => return Err(RenderError::ShaderInvalid(format!("uniform block of {n} vec4 has no matching buffer"))),
                })
            };
            let mut buf_infos: Vec<(vk::DescriptorSet, u32, vk::DescriptorBufferInfo)> = Vec::new();
            let mut writes_other = Vec::new();
            for (info, _) in [(&vs_info, ()), (&ps_info, ())] {
                for ds in &info.descriptors {
                    match ds.kind {
                        DescKind::UniformBuffer { vec4s } => {
                            let (b, size) = block_buffer(vec4s)?;
                            buf_infos.push((sets[ds.set as usize], ds.binding, vk::DescriptorBufferInfo::default().buffer(b).offset(0).range(size)));
                        }
                        k => writes_other.push((ds.set, ds.binding, k)),
                    }
                }
            }
            let texel_views = [bone_view];
            let image_infos = [vk::DescriptorImageInfo::default().image_view(tview).image_layout(L::SHADER_READ_ONLY_OPTIMAL)];
            let sampler_infos = [vk::DescriptorImageInfo::default().sampler(sampler)];
            let mut writes = Vec::new();
            for (set, binding, info) in &buf_infos {
                writes.push(vk::WriteDescriptorSet::default().dst_set(*set).dst_binding(*binding).descriptor_type(vk::DescriptorType::UNIFORM_BUFFER).buffer_info(std::slice::from_ref(info)));
            }
            for (set, binding, kind) in &writes_other {
                let w = vk::WriteDescriptorSet::default().dst_set(sets[*set as usize]).dst_binding(*binding);
                writes.push(match kind {
                    DescKind::UniformTexelBuffer => w.descriptor_type(vk::DescriptorType::UNIFORM_TEXEL_BUFFER).texel_buffer_view(&texel_views),
                    DescKind::SampledImage2D => w.descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).image_info(&image_infos),
                    DescKind::Sampler => w.descriptor_type(vk::DescriptorType::SAMPLER).image_info(&sampler_infos),
                    DescKind::UniformBuffer { .. } => unreachable!(),
                });
            }
            unsafe { d.update_descriptor_sets(&writes, &[]) };
            prepared.push(Prepared { pipeline, layout, sets, vbuf, ibuf, index_count: dr.indices.len() as u32, texture_image: timg, staging, tex_extent: (t.width, t.height) });
        }

        // Readback buffer.
        let out_size = width as u64 * height as u64 * 8;
        let out_buf = unsafe { d.create_buffer(&vk::BufferCreateInfo::default().size(out_size).usage(vk::BufferUsageFlags::TRANSFER_DST), None) }.map_err(e)?;
        sc.buffers.push(out_buf);
        let req = unsafe { d.get_buffer_memory_requirements(out_buf) };
        let mt = self.memory_type(req.memory_type_bits, vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT)?;
        let out_mem = unsafe { d.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(mt), None) }.map_err(e)?;
        sc.memories.push(out_mem);
        unsafe { d.bind_buffer_memory(out_buf, out_mem, 0) }.map_err(e)?;

        let cb = unsafe { d.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(self.pool).level(vk::CommandBufferLevel::PRIMARY).command_buffer_count(1)) }.map_err(e)?[0];
        let fence = unsafe { d.create_fence(&vk::FenceCreateInfo::default(), None) }.map_err(e)?;
        let result = (|| -> Result<(), RenderError> {
            let barrier = |img, aspect, old, new, src_acc, dst_acc, src_stage, dst_stage| unsafe {
                let b = vk::ImageMemoryBarrier::default()
                    .old_layout(old)
                    .new_layout(new)
                    .src_access_mask(src_acc)
                    .dst_access_mask(dst_acc)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(img)
                    .subresource_range(range(aspect));
                d.cmd_pipeline_barrier(cb, src_stage, dst_stage, vk::DependencyFlags::empty(), &[], &[], &[b]);
            };
            unsafe { d.begin_command_buffer(cb, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT)) }.map_err(e)?;
            for p in prepared.iter().filter(|p| p.staging.is_some()) {
                barrier(p.texture_image, vk::ImageAspectFlags::COLOR, L::UNDEFINED, L::TRANSFER_DST_OPTIMAL, vk::AccessFlags::empty(), vk::AccessFlags::TRANSFER_WRITE, vk::PipelineStageFlags::TOP_OF_PIPE, vk::PipelineStageFlags::TRANSFER);
                let region = vk::BufferImageCopy::default()
                    .image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 })
                    .image_extent(vk::Extent3D { width: p.tex_extent.0, height: p.tex_extent.1, depth: 1 });
                unsafe { d.cmd_copy_buffer_to_image(cb, p.staging.expect("filtered to uploads"), p.texture_image, L::TRANSFER_DST_OPTIMAL, &[region]) };
                barrier(p.texture_image, vk::ImageAspectFlags::COLOR, L::TRANSFER_DST_OPTIMAL, L::SHADER_READ_ONLY_OPTIMAL, vk::AccessFlags::TRANSFER_WRITE, vk::AccessFlags::SHADER_READ, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::FRAGMENT_SHADER);
            }
            barrier(color_img, vk::ImageAspectFlags::COLOR, L::UNDEFINED, L::COLOR_ATTACHMENT_OPTIMAL, vk::AccessFlags::empty(), vk::AccessFlags::COLOR_ATTACHMENT_WRITE, vk::PipelineStageFlags::TOP_OF_PIPE, vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT);
            barrier(depth_img, vk::ImageAspectFlags::DEPTH, L::UNDEFINED, L::DEPTH_ATTACHMENT_OPTIMAL, vk::AccessFlags::empty(), vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE, vk::PipelineStageFlags::TOP_OF_PIPE, vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS);
            let catt = [vk::RenderingAttachmentInfo::default()
                .image_view(color_view)
                .image_layout(L::COLOR_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::STORE)
                .clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: clear } })];
            let datt = vk::RenderingAttachmentInfo::default()
                .image_view(depth_view)
                .image_layout(L::DEPTH_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::DONT_CARE)
                .clear_value(vk::ClearValue { depth_stencil: vk::ClearDepthStencilValue { depth: 1.0, stencil: 0 } });
            let ri = vk::RenderingInfo::default()
                .render_area(vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width, height } })
                .layer_count(1)
                .color_attachments(&catt)
                .depth_attachment(&datt);
            unsafe {
                d.cmd_begin_rendering(cb, &ri);
                d.cmd_set_viewport(cb, 0, &[vk::Viewport { x: 0.0, y: height as f32, width: width as f32, height: -(height as f32), min_depth: 0.0, max_depth: 1.0 }]);
                d.cmd_set_scissor(cb, 0, &[vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width, height } }]);
                for p in &prepared {
                    d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, p.pipeline);
                    d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, p.layout, 0, &p.sets, &[]);
                    d.cmd_bind_vertex_buffers(cb, 0, &[p.vbuf], &[0]);
                    d.cmd_bind_index_buffer(cb, p.ibuf, 0, vk::IndexType::UINT32);
                    d.cmd_draw_indexed(cb, p.index_count, 1, 0, 0, 0);
                }
                d.cmd_end_rendering(cb);
            }
            barrier(color_img, vk::ImageAspectFlags::COLOR, L::COLOR_ATTACHMENT_OPTIMAL, L::TRANSFER_SRC_OPTIMAL, vk::AccessFlags::COLOR_ATTACHMENT_WRITE, vk::AccessFlags::TRANSFER_READ, vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT, vk::PipelineStageFlags::TRANSFER);
            let region = vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 })
                .image_extent(vk::Extent3D { width, height, depth: 1 });
            unsafe {
                d.cmd_copy_image_to_buffer(cb, color_img, L::TRANSFER_SRC_OPTIMAL, out_buf, &[region]);
                let host = vk::BufferMemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::HOST_READ)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .buffer(out_buf)
                    .offset(0)
                    .size(vk::WHOLE_SIZE);
                d.cmd_pipeline_barrier(cb, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::HOST, vk::DependencyFlags::empty(), &[], &[host], &[]);
                d.end_command_buffer(cb).map_err(e)?;
                let cbs = [cb];
                d.queue_submit(self.queue, &[vk::SubmitInfo::default().command_buffers(&cbs)], fence).map_err(e)?;
                d.wait_for_fences(&[fence], true, u64::MAX).map_err(e)?;
            }
            Ok(())
        })();
        unsafe {
            d.destroy_fence(fence, None);
            d.free_command_buffers(self.pool, &[cb]);
        }
        result?;
        // The submission succeeded, so the resources created for cached ids are complete and now belong to the
        // renderer; a duplicate within this call stays in the scope and is freed with it.
        {
            let mut cache = self.resources.borrow_mut();
            for p in pending_geo {
                if !cache.geometry.contains_key(&p.key) {
                    let g = &p.entry;
                    sc.buffers.retain(|b| *b != g.vbuf && *b != g.ibuf);
                    sc.memories.retain(|m| *m != g.vmem && *m != g.imem);
                    cache.geometry.insert(p.key, p.entry);
                }
            }
            for p in pending_tex {
                if !cache.textures.contains_key(&p.key) {
                    let t = &p.entry;
                    sc.images.retain(|i| *i != t.image);
                    sc.views.retain(|v| *v != t.view);
                    sc.memories.retain(|m| *m != t.memory);
                    cache.textures.insert(p.key, p.entry);
                }
            }
        }
        let rgba = unsafe {
            let p = d.map_memory(out_mem, 0, out_size, vk::MemoryMapFlags::empty()).map_err(e)?;
            let halves = std::slice::from_raw_parts(p as *const u16, (out_size / 2) as usize);
            let v: Vec<f32> = halves.iter().map(|h| f16_to_f32(*h)).collect();
            d.unmap_memory(out_mem);
            v
        };
        Ok(RenderedImage { width, height, rgba })
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_floats_decode() {
        assert_eq!(f16_to_f32(0x3c00), 1.0);
        assert_eq!(f16_to_f32(0xc000), -2.0);
        assert_eq!(f16_to_f32(0x0000), 0.0);
        assert_eq!(f16_to_f32(0x3555), 0.333251953125);
        assert!(f16_to_f32(0x7c00).is_infinite());
        assert!(f16_to_f32(0x7e00).is_nan());
        assert_eq!(f16_to_f32(0x0001), 2f32.powi(-24));
    }

    #[test]
    fn sets_are_distinct_per_stage_and_class() {
        let all = [
            set_for(Stage::Vertex, DescKind::UniformBuffer { vec4s: 1 }),
            set_for(Stage::Vertex, DescKind::UniformTexelBuffer),
            set_for(Stage::Fragment, DescKind::UniformBuffer { vec4s: 1 }),
            set_for(Stage::Fragment, DescKind::SampledImage2D),
            set_for(Stage::Fragment, DescKind::Sampler),
        ];
        assert_eq!(all, [0, 1, 2, 3, 4]);
    }
}
