use crate::target::{OffscreenTarget, Renderer};
use crate::RenderError;

/// A validated SPIR-V binary as 32-bit words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpirvModule(pub Vec<u32>);

impl SpirvModule {
    pub fn from_bytes(bytes: &[u8]) -> Result<SpirvModule, RenderError> {
        if bytes.len() < 20 || bytes.len() % 4 != 0 {
            return Err(RenderError::ShaderInvalid(format!("length {} is not a multiple of 4 holding a 5-word header", bytes.len())));
        }
        let words: Vec<u32> = bytes.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        if words[0] != 0x0723_0203 {
            return Err(RenderError::ShaderInvalid(format!("bad SPIR-V magic 0x{:08x}", words[0])));
        }
        Ok(SpirvModule(words))
    }
}

impl Renderer {
    /// Draws one triangle covering `t` (no vertex buffers, no descriptors) and returns RGBA8 pixels.
    /// The fragment stage receives the target size as an 8-byte push constant (two f32).
    pub fn draw_fullscreen(&self, t: &OffscreenTarget, vs: &SpirvModule, fs: &SpirvModule) -> Result<Vec<u8>, RenderError> {
        use ash::vk;
        let d = &self.device;
        let e = |e: vk::Result| RenderError::Vulkan(e.to_string());
        let module = |m: &SpirvModule| unsafe { d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&m.0), None) };
        let vsm = module(vs).map_err(e)?;
        let fsm = module(fs).map_err(e).inspect_err(|_| unsafe { d.destroy_shader_module(vsm, None) })?;

        let range = [vk::PushConstantRange::default().stage_flags(vk::ShaderStageFlags::FRAGMENT).offset(0).size(8)];
        let layout = unsafe { d.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().push_constant_ranges(&range), None) }
            .map_err(e)?;
        let stages = [
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(vsm).name(c"main"),
            vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(fsm).name(c"main"),
        ];
        let vertex_input = vk::PipelineVertexInputStateCreateInfo::default();
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .line_width(1.0);
        let multisample = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let blend_att = [vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::RGBA)];
        let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend_att);
        let dyn_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dyn_states);
        let formats = [vk::Format::R8G8B8A8_UNORM];
        let mut rendering = vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats);
        let pci = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&multisample)
            .color_blend_state(&blend)
            .dynamic_state(&dynamic)
            .layout(layout)
            .push_next(&mut rendering);
        let pipeline = unsafe { d.create_graphics_pipelines(vk::PipelineCache::null(), &[pci], None) }
            .map(|v| v[0])
            .map_err(|(_, r)| e(r));

        let result = pipeline.as_ref().map_err(Clone::clone).and_then(|&pipeline| {
            let (w, h) = (t.width as f32, t.height as f32);
            let mut push = [0u8; 8];
            push[..4].copy_from_slice(&w.to_le_bytes());
            push[4..].copy_from_slice(&h.to_le_bytes());
            self.render_and_read(t, [0.0, 0.0, 0.0, 1.0], |cb| unsafe {
                d.cmd_bind_pipeline(cb, vk::PipelineBindPoint::GRAPHICS, pipeline);
                d.cmd_set_viewport(cb, 0, &[vk::Viewport { x: 0.0, y: 0.0, width: w, height: h, min_depth: 0.0, max_depth: 1.0 }]);
                d.cmd_set_scissor(cb, 0, &[vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width: t.width, height: t.height } }]);
                d.cmd_push_constants(cb, layout, vk::ShaderStageFlags::FRAGMENT, 0, &push);
                d.cmd_draw(cb, 3, 1, 0, 0);
            })
        });
        unsafe {
            if let Ok(&p) = pipeline.as_ref() {
                d.destroy_pipeline(p, None);
            }
            d.destroy_pipeline_layout(layout, None);
            d.destroy_shader_module(vsm, None);
            d.destroy_shader_module(fsm, None);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_magic() {
        let b = [0u8, 1, 2, 3, 4, 5, 6, 7];
        assert!(matches!(SpirvModule::from_bytes(&b), Err(RenderError::ShaderInvalid(_))));
    }
    #[test]
    fn rejects_length_not_multiple_of_four() {
        let b = [0x03u8, 0x02, 0x23, 0x07, 0x00];
        assert!(matches!(SpirvModule::from_bytes(&b), Err(RenderError::ShaderInvalid(_))));
    }
    #[test]
    fn rejects_empty() {
        assert!(matches!(SpirvModule::from_bytes(&[]), Err(RenderError::ShaderInvalid(_))));
    }
    #[test]
    fn rejects_truncated_header() {
        // magic and version only: a SPIR-V header is five words
        let b = [0x03u8, 0x02, 0x23, 0x07, 0x00, 0x00, 0x01, 0x00];
        assert!(matches!(SpirvModule::from_bytes(&b), Err(RenderError::ShaderInvalid(_))));
    }
    #[test]
    fn accepts_five_word_header() {
        let mut b = vec![0x03u8, 0x02, 0x23, 0x07];
        b.extend_from_slice(&[0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(SpirvModule::from_bytes(&b).unwrap().0.len(), 5);
    }
}
