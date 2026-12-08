//! Persistent Vulkan render pass converting a desktop snapshot into the P3R cobalt water-caustic
//! backdrop (`RT_BackdropFinal`), kept strictly on the GPU and registered for `UiPass` / `HeroPass`.
use crate::vk_util::{image_barrier, shader_module, submit_one_shot, upload_texture_2d, vk_err, OwnedImage};
use crate::{RenderError, Renderer};
use ash::vk;
use p3r_data::Texture;

pub const BACKDROP_FINAL_UI_ID: u64 = 1 << 61;

const FULLSCREEN_VERT: &[u8] = include_bytes!("../shaders/fullscreen.vert.spv");
const MONO_FRAG: &[u8] = include_bytes!("../shaders/backdrop_mono.frag.spv");
const WATER_FRAG: &[u8] = include_bytes!("../shaders/backdrop_water.frag.spv");

pub struct BackdropTextures<'a> {
    pub color_curve: &'a Texture,
    pub wave_warp_0: &'a Texture,
    pub wave_warp_1: &'a Texture,
    pub caustics: &'a Texture,
    pub hologram_mask: &'a Texture,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BackdropParams {
    pub input_scale: f32,
    pub contrast: f32,
    pub line_width: f32,
    pub alpha: f32,
    pub a_thresh: f32,
    pub b_thresh: f32,
    pub c_thresh: f32,
    pub d_thresh: f32,
    pub e_thresh: f32,
    pub param: f32,
    pub wave_opacity: f32,
    pub caustics_intensity: f32,
    pub hologram_alpha: f32,
}

impl Default for BackdropParams {
    fn default() -> Self {
        Self {
            // Extracted MI_UI_P_Monochrome + footage-measured Camp backdrop constants.
            input_scale: 0.42,
            contrast: 0.0,
            line_width: 0.5,
            alpha: 1.0,
            a_thresh: 0.4,
            b_thresh: 0.14,
            c_thresh: 0.176,
            d_thresh: 0.026,
            e_thresh: 0.36,
            param: 0.0,
            wave_opacity: 0.12,
            caustics_intensity: 0.36,
            hologram_alpha: 0.35,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MonoPush {
    resolution: [f32; 2],
    input_scale: f32,
    contrast: f32,
    line_width: f32,
    alpha: f32,
    a_thresh: f32,
    b_thresh: f32,
    c_thresh: f32,
    d_thresh: f32,
    e_thresh: f32,
    param: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct WaterPush {
    resolution: [f32; 2],
    time: f32,
    wave_opacity: f32,
    caustics_intensity: f32,
    hologram_alpha: f32,
}

fn bytes_of<T: Copy>(v: &T) -> &[u8] {
    unsafe { std::slice::from_raw_parts((v as *const T) as *const u8, std::mem::size_of::<T>()) }
}

pub struct BackdropPass<'r> {
    r: &'r Renderer,
    clamp_sampler: vk::Sampler,
    repeat_sampler: vk::Sampler,
    pool: vk::DescriptorPool,
    mono_set_layout: vk::DescriptorSetLayout,
    mono_layout: vk::PipelineLayout,
    mono_pipe: vk::Pipeline,
    mono_set: vk::DescriptorSet,
    water_set_layout: vk::DescriptorSetLayout,
    water_layout: vk::PipelineLayout,
    water_pipe: vk::Pipeline,
    water_set: vk::DescriptorSet,
    color_curve: OwnedImage,
    wave_warp_0: OwnedImage,
    wave_warp_1: OwnedImage,
    caustics: OwnedImage,
    hologram_mask: OwnedImage,
    snapshot_gpu: Option<(Option<u64>, OwnedImage)>,
    rt_mono: Option<OwnedImage>,
    rt_final: Option<OwnedImage>,
}

impl<'r> BackdropPass<'r> {
    pub fn new(r: &'r Renderer, texs: BackdropTextures<'_>) -> Result<Self, RenderError> {
        let d = &r.device;
        let color_curve = upload_texture_2d(r, texs.color_curve, false)?;
        let wave_warp_0 = upload_texture_2d(r, texs.wave_warp_0, false)?;
        let wave_warp_1 = upload_texture_2d(r, texs.wave_warp_1, false)?;
        let caustics = upload_texture_2d(r, texs.caustics, false)?;
        let hologram_mask = upload_texture_2d(r, texs.hologram_mask, false)?;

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

        let mono_binds = [0u32, 1]
            .map(|b| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(b)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::FRAGMENT)
            });
        let mono_set_layout = unsafe {
            d.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&mono_binds),
                None,
            )
        }
        .map_err(vk_err)?;

        let water_binds = [0u32, 1, 2, 3, 4].map(|b| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(b)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::FRAGMENT)
        });
        let water_set_layout = unsafe {
            d.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&water_binds),
                None,
            )
        }
        .map_err(vk_err)?;

        let mono_push = [vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::FRAGMENT)
            .offset(0)
            .size(std::mem::size_of::<MonoPush>() as u32)];
        let mono_layouts = [mono_set_layout];
        let mono_layout = unsafe {
            d.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&mono_layouts)
                    .push_constant_ranges(&mono_push),
                None,
            )
        }
        .map_err(vk_err)?;

        let water_push = [vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::FRAGMENT)
            .offset(0)
            .size(std::mem::size_of::<WaterPush>() as u32)];
        let water_layouts = [water_set_layout];
        let water_layout = unsafe {
            d.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&water_layouts)
                    .push_constant_ranges(&water_push),
                None,
            )
        }
        .map_err(vk_err)?;

        let vsm = shader_module(d, FULLSCREEN_VERT)?;
        let fsm_mono = shader_module(d, MONO_FRAG)?;
        let fsm_water = shader_module(d, WATER_FRAG)?;

        let mk_pipe = |fsm, layout| -> Result<vk::Pipeline, RenderError> {
            let stages = [
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::VERTEX)
                    .module(vsm)
                    .name(c"main"),
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(fsm)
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
            let fmts = [vk::Format::R8G8B8A8_UNORM];
            let mut rendering = vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&fmts);
            let pci = vk::GraphicsPipelineCreateInfo::default()
                .stages(&stages)
                .vertex_input_state(&vin)
                .input_assembly_state(&ia)
                .viewport_state(&vp)
                .rasterization_state(&rs)
                .multisample_state(&ms)
                .color_blend_state(&cb)
                .dynamic_state(&dynamic)
                .layout(layout)
                .push_next(&mut rendering);
            let p = unsafe { d.create_graphics_pipelines(r.pipeline_cache, &[pci], None) }
                .map_err(|(_, er)| vk_err(er))?[0];
            Ok(p)
        };

        let mono_pipe = mk_pipe(fsm_mono, mono_layout)?;
        let water_pipe = mk_pipe(fsm_water, water_layout)?;
        unsafe {
            d.destroy_shader_module(fsm_water, None);
            d.destroy_shader_module(fsm_mono, None);
            d.destroy_shader_module(vsm, None);
        }

        let pool_sizes = [vk::DescriptorPoolSize::default()
            .ty(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .descriptor_count(8)];
        let pool = unsafe {
            d.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(2)
                    .pool_sizes(&pool_sizes),
                None,
            )
        }
        .map_err(vk_err)?;
        let set_layouts = [mono_set_layout, water_set_layout];
        let sets = unsafe {
            d.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(pool)
                    .set_layouts(&set_layouts),
            )
        }
        .map_err(vk_err)?;

        Ok(Self {
            r,
            clamp_sampler,
            repeat_sampler,
            pool,
            mono_set_layout,
            mono_layout,
            mono_pipe,
            mono_set: sets[0],
            water_set_layout,
            water_layout,
            water_pipe,
            water_set: sets[1],
            color_curve,
            wave_warp_0,
            wave_warp_1,
            caustics,
            hologram_mask,
            snapshot_gpu: None,
            rt_mono: None,
            rt_final: None,
        })
    }

    pub fn final_view(&self) -> Option<(vk::ImageView, (u32, u32))> {
        self.rt_final.as_ref().map(|rt| (rt.view, rt.extent))
    }

    pub fn render(
        &mut self,
        snapshot_id: Option<u64>,
        snapshot: &Texture,
        extent: (u32, u32),
        time_sec: f32,
        params: &BackdropParams,
    ) -> Result<u64, RenderError> {
        let extent = (extent.0.max(1), extent.1.max(1));
        let d = &self.r.device;
        let need_upload = match &self.snapshot_gpu {
            Some((Some(id), img)) => snapshot_id != Some(*id) || img.extent != (snapshot.width, snapshot.height),
            _ => true,
        };
        if need_upload {
            if let Some((_, mut old)) = self.snapshot_gpu.take() {
                old.destroy(d);
            }
            let uploaded = upload_texture_2d(self.r, snapshot, false)?;
            self.snapshot_gpu = Some((snapshot_id, uploaded));
        }

        let need_rts = self.rt_mono.as_ref().is_none_or(|rt| rt.extent != extent)
            || self.rt_final.as_ref().is_none_or(|rt| rt.extent != extent);
        if need_rts {
            self.r.unregister_external_ui_view(BACKDROP_FINAL_UI_ID);
            if let Some(mut old) = self.rt_mono.take() {
                old.destroy(d);
            }
            if let Some(mut old) = self.rt_final.take() {
                old.destroy(d);
            }
            let usage = vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::TRANSFER_SRC;
            self.rt_mono = Some(OwnedImage::create(
                self.r,
                vk::Format::R8G8B8A8_UNORM,
                extent,
                vk::SampleCountFlags::TYPE_1,
                usage,
                vk::ImageAspectFlags::COLOR,
            )?);
            let final_rt = OwnedImage::create(
                self.r,
                vk::Format::R8G8B8A8_UNORM,
                extent,
                vk::SampleCountFlags::TYPE_1,
                usage,
                vk::ImageAspectFlags::COLOR,
            )?;
            self.rt_final = Some(final_rt);
        }

        let snap_view = self.snapshot_gpu.as_ref().expect("uploaded").1.view;
        let mono_rt = self.rt_mono.as_ref().expect("rt_mono");
        let final_rt = self.rt_final.as_ref().expect("rt_final");

        let img_info = |view, sampler| {
            [vk::DescriptorImageInfo::default()
                .image_view(view)
                .sampler(sampler)
                .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)]
        };
        let m0 = img_info(snap_view, self.clamp_sampler);
        let m1 = img_info(self.color_curve.view, self.clamp_sampler);
        let w0 = img_info(mono_rt.view, self.clamp_sampler);
        let w1 = img_info(self.wave_warp_0.view, self.repeat_sampler);
        let w2 = img_info(self.wave_warp_1.view, self.repeat_sampler);
        let w3 = img_info(self.caustics.view, self.repeat_sampler);
        let w4 = img_info(self.hologram_mask.view, self.repeat_sampler);
        let writes = [
            vk::WriteDescriptorSet::default()
                .dst_set(self.mono_set)
                .dst_binding(0)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .image_info(&m0),
            vk::WriteDescriptorSet::default()
                .dst_set(self.mono_set)
                .dst_binding(1)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .image_info(&m1),
            vk::WriteDescriptorSet::default()
                .dst_set(self.water_set)
                .dst_binding(0)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .image_info(&w0),
            vk::WriteDescriptorSet::default()
                .dst_set(self.water_set)
                .dst_binding(1)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .image_info(&w1),
            vk::WriteDescriptorSet::default()
                .dst_set(self.water_set)
                .dst_binding(2)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .image_info(&w2),
            vk::WriteDescriptorSet::default()
                .dst_set(self.water_set)
                .dst_binding(3)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .image_info(&w3),
            vk::WriteDescriptorSet::default()
                .dst_set(self.water_set)
                .dst_binding(4)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .image_info(&w4),
        ];
        unsafe { d.update_descriptor_sets(&writes, &[]) };

        let mono_pc = MonoPush {
            resolution: [extent.0 as f32, extent.1 as f32],
            input_scale: params.input_scale,
            contrast: params.contrast,
            line_width: params.line_width,
            alpha: params.alpha,
            a_thresh: params.a_thresh,
            b_thresh: params.b_thresh,
            c_thresh: params.c_thresh,
            d_thresh: params.d_thresh,
            e_thresh: params.e_thresh,
            param: params.param,
        };
        let water_pc = WaterPush {
            resolution: [extent.0 as f32, extent.1 as f32],
            time: time_sec,
            wave_opacity: params.wave_opacity,
            caustics_intensity: params.caustics_intensity,
            hologram_alpha: params.hologram_alpha,
        };

        submit_one_shot(self.r, |cb| {
            use vk::ImageLayout as L;
            let vp = [vk::Viewport {
                x: 0.0,
                y: 0.0,
                width: extent.0 as f32,
                height: extent.1 as f32,
                min_depth: 0.0,
                max_depth: 1.0,
            }];
            let sc = [vk::Rect2D {
                offset: vk::Offset2D::default(),
                extent: vk::Extent2D {
                    width: extent.0,
                    height: extent.1,
                },
            }];

            // Pass 1A: monochrome + curve LUT -> rt_mono
            image_barrier(
                d,
                cb,
                mono_rt.image,
                vk::ImageAspectFlags::COLOR,
                L::UNDEFINED,
                L::COLOR_ATTACHMENT_OPTIMAL,
                vk::AccessFlags::empty(),
                vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
            );
            let catt_mono = [vk::RenderingAttachmentInfo::default()
                .image_view(mono_rt.view)
                .image_layout(L::COLOR_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::DONT_CARE)
                .store_op(vk::AttachmentStoreOp::STORE)];
            let ri_mono = vk::RenderingInfo::default()
                .render_area(sc[0])
                .layer_count(1)
                .color_attachments(&catt_mono);
            unsafe {
                d.cmd_begin_rendering(cb, &ri_mono);
                d.cmd_set_viewport(cb, 0, &vp);
                d.cmd_set_scissor(cb, 0, &sc);
                d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, self.mono_pipe);
                d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, self.mono_layout, 0, &[self.mono_set], &[]);
                d.cmd_push_constants(cb, self.mono_layout, vk::ShaderStageFlags::FRAGMENT, 0, bytes_of(&mono_pc));
                d.cmd_draw(cb, 3, 1, 0, 0);
                d.cmd_end_rendering(cb);
            }
            image_barrier(
                d,
                cb,
                mono_rt.image,
                vk::ImageAspectFlags::COLOR,
                L::COLOR_ATTACHMENT_OPTIMAL,
                L::SHADER_READ_ONLY_OPTIMAL,
                vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
                vk::AccessFlags::SHADER_READ,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::PipelineStageFlags::FRAGMENT_SHADER,
            );

            // Pass 1B: water wave + caustics + hologram -> rt_final
            image_barrier(
                d,
                cb,
                final_rt.image,
                vk::ImageAspectFlags::COLOR,
                L::UNDEFINED,
                L::COLOR_ATTACHMENT_OPTIMAL,
                vk::AccessFlags::empty(),
                vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
            );
            let catt_final = [vk::RenderingAttachmentInfo::default()
                .image_view(final_rt.view)
                .image_layout(L::COLOR_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::DONT_CARE)
                .store_op(vk::AttachmentStoreOp::STORE)];
            let ri_final = vk::RenderingInfo::default()
                .render_area(sc[0])
                .layer_count(1)
                .color_attachments(&catt_final);
            unsafe {
                d.cmd_begin_rendering(cb, &ri_final);
                d.cmd_set_viewport(cb, 0, &vp);
                d.cmd_set_scissor(cb, 0, &sc);
                d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, self.water_pipe);
                d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, self.water_layout, 0, &[self.water_set], &[]);
                d.cmd_push_constants(cb, self.water_layout, vk::ShaderStageFlags::FRAGMENT, 0, bytes_of(&water_pc));
                d.cmd_draw(cb, 3, 1, 0, 0);
                d.cmd_end_rendering(cb);
            }
            image_barrier(
                d,
                cb,
                final_rt.image,
                vk::ImageAspectFlags::COLOR,
                L::COLOR_ATTACHMENT_OPTIMAL,
                L::SHADER_READ_ONLY_OPTIMAL,
                vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
                vk::AccessFlags::SHADER_READ,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::PipelineStageFlags::FRAGMENT_SHADER,
            );
            Ok(())
        })?;

        self.r
            .register_external_ui_view(BACKDROP_FINAL_UI_ID, final_rt.view, extent);
        Ok(BACKDROP_FINAL_UI_ID)
    }
}

impl Drop for BackdropPass<'_> {
    fn drop(&mut self) {
        self.r.unregister_external_ui_view(BACKDROP_FINAL_UI_ID);
        let d = &self.r.device;
        unsafe {
            let _ = d.device_wait_idle();
            if let Some((_, mut s)) = self.snapshot_gpu.take() {
                s.destroy(d);
            }
            if let Some(mut rt) = self.rt_mono.take() {
                rt.destroy(d);
            }
            if let Some(mut rt) = self.rt_final.take() {
                rt.destroy(d);
            }
            self.color_curve.destroy(d);
            self.wave_warp_0.destroy(d);
            self.wave_warp_1.destroy(d);
            self.caustics.destroy(d);
            self.hologram_mask.destroy(d);
            d.destroy_descriptor_pool(self.pool, None);
            d.destroy_pipeline(self.water_pipe, None);
            d.destroy_pipeline(self.mono_pipe, None);
            d.destroy_pipeline_layout(self.water_layout, None);
            d.destroy_pipeline_layout(self.mono_layout, None);
            d.destroy_descriptor_set_layout(self.water_set_layout, None);
            d.destroy_descriptor_set_layout(self.mono_set_layout, None);
            d.destroy_sampler(self.repeat_sampler, None);
            d.destroy_sampler(self.clamp_sampler, None);
        }
    }
}
