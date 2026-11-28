//! Flat 2D pass: textured, vertex-coloured triangles on a canvas measured in pixels (origin top left, y down).
//! The shaders are ours (`shaders/ui.*`, rebuilt by `scripts/build-ui-shaders.sh`); the game's native UI draw
//! state is not in the assets, so the blend mode is a parameter (`ui.sprite_draw_state` in `data/unknown.json`).
use crate::skinned::{f16_to_f32, CachedTexture, RenderedImage, Scope};
use crate::{RenderError, Renderer};
use ash::vk;
use p3r_data::Texture;

/// Cache keys of UI textures carry this bit so they never meet the skinned pass's ids (which count up from 1).
const UI_NAMESPACE: u64 = 1 << 63;
const VERT: &[u8] = include_bytes!("../shaders/ui.vert.spv");
const FRAG: &[u8] = include_bytes!("../shaders/ui.frag.spv");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub rgba: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blend {
    /// `src * a + dst * (1 - a)`
    Alpha,
    /// `src + dst * (1 - a)` (colour already multiplied by alpha)
    Premultiplied,
    /// `src * a + dst`
    Additive,
}

#[derive(Debug, Clone)]
pub struct UiItem {
    pub vertices: Vec<UiVertex>,
    /// Triangle list into `vertices`.
    pub indices: Vec<u32>,
    pub texture: Texture,
    /// Caller-chosen id that lets the renderer keep this texture on the GPU between calls (same id, same
    /// bytes). `None` uploads afresh.
    pub texture_id: Option<u64>,
    pub blend: Blend,
}

/// Where `draw_ui_inner` puts its pixels.
pub(crate) enum Sink {
    /// A private RGBA16F image read back to the CPU; the canvas is the image.
    Readback,
    /// An already-acquired swapchain image.
    Present(PresentSlot),
}

pub(crate) struct PresentSlot {
    pub image: vk::Image,
    pub view: vk::ImageView,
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

fn validate_items(items: &[UiItem]) -> Result<(), RenderError> {
    for (n, it) in items.iter().enumerate() {
            if it.indices.len() % 3 != 0 {
                return Err(RenderError::ShaderInvalid(format!("item {n}: {} indices do not make whole triangles", it.indices.len())));
            }
            if let Some(bad) = it.indices.iter().find(|i| **i as usize >= it.vertices.len()) {
                return Err(RenderError::ShaderInvalid(format!("item {n}: index {bad} past {} vertices", it.vertices.len())));
            }
            if it.vertices.iter().any(|v| !v.pos.iter().chain(v.uv.iter()).all(|c| c.is_finite())) {
                return Err(RenderError::ShaderInvalid(format!("item {n}: a vertex has a non-finite position or uv")));
            }
            let t = &it.texture;
            if t.width == 0 || t.height == 0 || t.rgba8.len() as u64 != t.width as u64 * t.height as u64 * 4 {
                return Err(RenderError::ShaderInvalid(format!("item {n}: texture {}x{} with {} bytes", t.width, t.height, t.rgba8.len())));
            }
        }
    Ok(())
}

impl Renderer {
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
        validate_items(items)?;
        let mut sc = Scope::default();
        let r = self.draw_ui_inner(&mut sc, width, height, clear, items, &Sink::Readback);
        sc.destroy(&self.device);
        r.map(|x| x.expect("readback sink returns an image"))
    }

    /// Draws `items` into an acquired swapchain image and waits until the GPU is done with it.
    pub(crate) fn draw_ui_present(&self, slot: PresentSlot, clear: [f32; 4], items: &[UiItem]) -> Result<(), RenderError> {
        validate_items(items)?;
        let (w, h) = slot.extent;
        let mut sc = Scope::default();
        let r = self.draw_ui_inner(&mut sc, w, h, clear, items, &Sink::Present(slot));
        sc.destroy(&self.device);
        r.map(|_| ())
    }

    fn draw_ui_inner(&self, sc: &mut Scope, width: u32, height: u32, clear: [f32; 4], items: &[UiItem], sink: &Sink) -> Result<Option<RenderedImage>, RenderError> {
        use vk::ImageLayout as L;
        let d = &self.device;
        let range = vk::ImageSubresourceRange { aspect_mask: vk::ImageAspectFlags::COLOR, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: 1 };
        let (color_img, color_view, color_format) = match sink {
            Sink::Readback => {
                let img = self.device_image(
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
                let v = unsafe { d.create_image_view(&vk::ImageViewCreateInfo::default().image(img).view_type(vk::ImageViewType::TYPE_2D).format(vk::Format::R16G16B16A16_SFLOAT).subresource_range(range), None) }.map_err(e)?;
                sc.views.push(v);
                (img, v, vk::Format::R16G16B16A16_SFLOAT)
            }
            Sink::Present(p) => (p.image, p.view, p.format),
        };
        let readback = matches!(sink, Sink::Readback);

        // Shared pipeline objects.
        let module = |sc: &mut Scope, bytes: &[u8]| -> Result<vk::ShaderModule, RenderError> {
            let w = words(bytes);
            let m = unsafe { d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&w), None) }.map_err(e)?;
            sc.modules.push(m);
            Ok(m)
        };
        let (vsm, fsm) = (module(sc, VERT)?, module(sc, FRAG)?);
        let bind = [vk::DescriptorSetLayoutBinding::default().binding(0).descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER).descriptor_count(1).stage_flags(vk::ShaderStageFlags::FRAGMENT)];
        let set_layout = unsafe { d.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&bind), None) }.map_err(e)?;
        sc.set_layouts.push(set_layout);
        let layouts = [set_layout];
        let push = [vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::VERTEX).offset(0).size(8)];
        let layout = unsafe { d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts).push_constant_ranges(&push), None) }.map_err(e)?;
        sc.pipeline_layouts.push(layout);
        let sampler = unsafe { d.create_sampler(&vk::SamplerCreateInfo::default().mag_filter(vk::Filter::LINEAR).min_filter(vk::Filter::LINEAR).mipmap_mode(vk::SamplerMipmapMode::NEAREST).address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE).address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE).address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE), None) }.map_err(e)?;
        sc.samplers.push(sampler);

        let mut pipelines: Vec<(Blend, vk::Pipeline)> = Vec::new();
        for blend in [Blend::Alpha, Blend::Premultiplied, Blend::Additive] {
            if !items.iter().any(|i| i.blend == blend) {
                continue;
            }
            let (src, dst) = match blend {
                Blend::Alpha => (vk::BlendFactor::SRC_ALPHA, vk::BlendFactor::ONE_MINUS_SRC_ALPHA),
                Blend::Premultiplied => (vk::BlendFactor::ONE, vk::BlendFactor::ONE_MINUS_SRC_ALPHA),
                Blend::Additive => (vk::BlendFactor::SRC_ALPHA, vk::BlendFactor::ONE),
            };
            let stages = [
                vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(vsm).name(c"main"),
                vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(fsm).name(c"main"),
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
            let ms = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);
            let att = [vk::PipelineColorBlendAttachmentState::default().blend_enable(true).src_color_blend_factor(src).dst_color_blend_factor(dst).color_blend_op(vk::BlendOp::ADD).src_alpha_blend_factor(src).dst_alpha_blend_factor(dst).alpha_blend_op(vk::BlendOp::ADD).color_write_mask(vk::ColorComponentFlags::RGBA)];
            let cb = vk::PipelineColorBlendStateCreateInfo::default().attachments(&att);
            let dyn_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
            let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dyn_states);
            let formats = [color_format];
            let mut rendering = vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats);
            let pci = vk::GraphicsPipelineCreateInfo::default().stages(&stages).vertex_input_state(&vin).input_assembly_state(&ia).viewport_state(&vp).rasterization_state(&rs).multisample_state(&ms).color_blend_state(&cb).dynamic_state(&dynamic).layout(layout).push_next(&mut rendering);
            let p = unsafe { d.create_graphics_pipelines(self.pipeline_cache, &[pci], None) }.map_err(|(_, r)| e(r))?[0];
            sc.pipelines.push(p);
            pipelines.push((blend, p));
        }

        struct Prepared {
            blend: Blend,
            vbuf: vk::Buffer,
            ibuf: vk::Buffer,
            index_count: u32,
            set: vk::DescriptorSet,
            texture_image: vk::Image,
            staging: Option<vk::Buffer>,
            extent: (u32, u32),
        }
        let pool_sizes = [vk::DescriptorPoolSize::default().ty(vk::DescriptorType::COMBINED_IMAGE_SAMPLER).descriptor_count(items.len().max(1) as u32)];
        let pool = unsafe { d.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(items.len().max(1) as u32).pool_sizes(&pool_sizes), None) }.map_err(e)?;
        sc.pools.push(pool);
        let mut prepared: Vec<Prepared> = Vec::new();
        let mut pending: Vec<((u64, bool), CachedTexture)> = Vec::new();
        for it in items.iter().filter(|i| !i.indices.is_empty()) {
            let mut vbytes = Vec::with_capacity(it.vertices.len() * 20);
            for v in &it.vertices {
                for f in v.pos.iter().chain(v.uv.iter()) {
                    vbytes.extend_from_slice(&f.to_le_bytes());
                }
                vbytes.extend_from_slice(&v.rgba);
            }
            let vbuf = self.host_buffer(sc, vk::BufferUsageFlags::VERTEX_BUFFER, &vbytes)?;
            let ibytes: Vec<u8> = it.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
            let ibuf = self.host_buffer(sc, vk::BufferUsageFlags::INDEX_BUFFER, &ibytes)?;
            let t = &it.texture;
            let key = it.texture_id.map(|id| (UI_NAMESPACE | id, false));
            let cached = key.and_then(|k| self.resources.borrow().textures.get(&k).filter(|x| x.extent == (t.width, t.height)).map(|x| (x.image, x.view)));
            let (timg, tview, staging) = match cached {
                Some((img, view)) => (img, view, None),
                None => {
                    let img = self.device_image(
                        sc,
                        vk::ImageCreateInfo::default()
                            .image_type(vk::ImageType::TYPE_2D)
                            .format(vk::Format::R8G8B8A8_UNORM)
                            .extent(vk::Extent3D { width: t.width, height: t.height, depth: 1 })
                            .mip_levels(1)
                            .array_layers(1)
                            .samples(vk::SampleCountFlags::TYPE_1)
                            .usage(vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST),
                    )?;
                    let mem = *sc.memories.last().expect("device_image registered its memory");
                    let view = unsafe { d.create_image_view(&vk::ImageViewCreateInfo::default().image(img).view_type(vk::ImageViewType::TYPE_2D).format(vk::Format::R8G8B8A8_UNORM).subresource_range(range), None) }.map_err(e)?;
                    sc.views.push(view);
                    let staging = self.host_buffer(sc, vk::BufferUsageFlags::TRANSFER_SRC, &t.rgba8)?;
                    if let Some(k) = key {
                        pending.push((k, CachedTexture { image: img, view, memory: mem, extent: (t.width, t.height) }));
                    }
                    (img, view, Some(staging))
                }
            };
            let set = unsafe { d.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(pool).set_layouts(&layouts)) }.map_err(e)?[0];
            let info = [vk::DescriptorImageInfo::default().image_view(tview).sampler(sampler).image_layout(L::SHADER_READ_ONLY_OPTIMAL)];
            let write = vk::WriteDescriptorSet::default().dst_set(set).dst_binding(0).descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER).image_info(&info);
            unsafe { d.update_descriptor_sets(&[write], &[]) };
            prepared.push(Prepared { blend: it.blend, vbuf, ibuf, index_count: it.indices.len() as u32, set, texture_image: timg, staging, extent: (t.width, t.height) });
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
            let barrier = |img, old, new, src_acc, dst_acc, src_stage, dst_stage| unsafe {
                let b = vk::ImageMemoryBarrier::default().old_layout(old).new_layout(new).src_access_mask(src_acc).dst_access_mask(dst_acc).src_queue_family_index(vk::QUEUE_FAMILY_IGNORED).dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED).image(img).subresource_range(range);
                d.cmd_pipeline_barrier(cb, src_stage, dst_stage, vk::DependencyFlags::empty(), &[], &[], &[b]);
            };
            unsafe { d.begin_command_buffer(cb, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT)) }.map_err(e)?;
            for p in prepared.iter().filter(|p| p.staging.is_some()) {
                barrier(p.texture_image, L::UNDEFINED, L::TRANSFER_DST_OPTIMAL, vk::AccessFlags::empty(), vk::AccessFlags::TRANSFER_WRITE, vk::PipelineStageFlags::TOP_OF_PIPE, vk::PipelineStageFlags::TRANSFER);
                let region = vk::BufferImageCopy::default().image_subresource(vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 }).image_extent(vk::Extent3D { width: p.extent.0, height: p.extent.1, depth: 1 });
                unsafe { d.cmd_copy_buffer_to_image(cb, p.staging.expect("filtered to uploads"), p.texture_image, L::TRANSFER_DST_OPTIMAL, &[region]) };
                barrier(p.texture_image, L::TRANSFER_DST_OPTIMAL, L::SHADER_READ_ONLY_OPTIMAL, vk::AccessFlags::TRANSFER_WRITE, vk::AccessFlags::SHADER_READ, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::FRAGMENT_SHADER);
            }
            barrier(color_img, L::UNDEFINED, L::COLOR_ATTACHMENT_OPTIMAL, vk::AccessFlags::empty(), vk::AccessFlags::COLOR_ATTACHMENT_WRITE, vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT, vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT);
            let catt = [vk::RenderingAttachmentInfo::default().image_view(color_view).image_layout(L::COLOR_ATTACHMENT_OPTIMAL).load_op(vk::AttachmentLoadOp::CLEAR).store_op(vk::AttachmentStoreOp::STORE).clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: clear } })];
            let ri = vk::RenderingInfo::default().render_area(vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width, height } }).layer_count(1).color_attachments(&catt);
            let (canvas, vp) = match sink {
                Sink::Readback => ([width as f32, height as f32], [0.0, 0.0, width as f32, height as f32]),
                Sink::Present(p) => (p.canvas, p.viewport),
            };
            let canvas_bytes: Vec<u8> = canvas.iter().flat_map(|f| f.to_le_bytes()).collect();
            unsafe {
                d.cmd_begin_rendering(cb, &ri);
                d.cmd_set_viewport(cb, 0, &[vk::Viewport { x: vp[0], y: vp[1], width: vp[2], height: vp[3], min_depth: 0.0, max_depth: 1.0 }]);
                d.cmd_set_scissor(cb, 0, &[vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width, height } }]);
                d.cmd_push_constants(cb, layout, vk::ShaderStageFlags::VERTEX, 0, &canvas_bytes);
                for p in &prepared {
                    let pipe = pipelines.iter().find(|(b, _)| *b == p.blend).expect("pipeline per used blend").1;
                    d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, pipe);
                    d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, layout, 0, &[p.set], &[]);
                    d.cmd_bind_vertex_buffers(cb, 0, &[p.vbuf], &[0]);
                    d.cmd_bind_index_buffer(cb, p.ibuf, 0, vk::IndexType::UINT32);
                    d.cmd_draw_indexed(cb, p.index_count, 1, 0, 0, 0);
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
            } else {
                barrier(color_img, L::COLOR_ATTACHMENT_OPTIMAL, L::PRESENT_SRC_KHR, vk::AccessFlags::COLOR_ATTACHMENT_WRITE, vk::AccessFlags::empty(), vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT, vk::PipelineStageFlags::BOTTOM_OF_PIPE);
            }
            unsafe {
                d.end_command_buffer(cb).map_err(e)?;
                let cbs = [cb];
                let (waits, wait_stages, signals) = match sink {
                    Sink::Present(p) => ([p.wait], [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT], [p.signal]),
                    Sink::Readback => ([vk::Semaphore::null()], [vk::PipelineStageFlags::empty()], [vk::Semaphore::null()]),
                };
                let mut si = vk::SubmitInfo::default().command_buffers(&cbs);
                if !readback {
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
        {
            let mut cache = self.resources.borrow_mut();
            for (k, t) in pending {
                if !cache.textures.contains_key(&k) {
                    sc.images.retain(|i| *i != t.image);
                    sc.views.retain(|v| *v != t.view);
                    sc.memories.retain(|m| *m != t.memory);
                    cache.textures.insert(k, t);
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
        let tex = |v| Texture { width: 1, height: 1, srgb: false, rgba8: vec![v; 4] };
        let v = |x: f32, y: f32| UiVertex { pos: [x, y], uv: [0.0, 0.0], rgba: [255; 4] };
        let item = |t| UiItem { vertices: vec![v(0.0, 0.0), v(4.0, 0.0), v(0.0, 4.0)], indices: vec![0, 1, 2], texture: t, texture_id: Some(77), blend: Blend::Alpha };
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
    fn ui_textures_live_in_their_own_cache_namespace() {
        let r = match Renderer::new(Policy::intel_igpu()) {
            Ok(r) => r,
            Err(e) => {
                assert!(std::env::var("P3R_REQUIRE_GPU").as_deref() != Ok("1"), "no gpu: {e}");
                return;
            }
        };
        let white = Texture { width: 1, height: 1, srgb: false, rgba8: vec![255; 4] };
        let v = |x: f32, y: f32| UiVertex { pos: [x, y], uv: [0.0, 0.0], rgba: [255; 4] };
        let item = UiItem { vertices: vec![v(0.0, 0.0), v(4.0, 0.0), v(0.0, 4.0)], indices: vec![0, 1, 2], texture: white, texture_id: Some(1), blend: Blend::Alpha };
        r.draw_ui(4, 4, [0.0; 4], &[item]).unwrap();
        let cache = r.resources.borrow();
        // The skinned pass numbers its textures from 1 upwards: a UI texture must never share its key.
        assert!(!cache.textures.contains_key(&(1, false)) && !cache.textures.contains_key(&(1, true)), "{:?}", cache.textures.keys().collect::<Vec<_>>());
        assert_eq!(cache.textures.len(), 1);
    }
}
