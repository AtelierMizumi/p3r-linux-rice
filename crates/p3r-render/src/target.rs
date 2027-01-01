//! Vulkan renderer core. One code path draws into an image; the same `Renderer` will later
//! present a swapchain image instead of reading back.
use crate::device::{describe, select_device, DeviceInfo, Policy};
use crate::RenderError;
use ash::vk;

fn vk_err(e: vk::Result) -> RenderError {
    RenderError::Vulkan(e.to_string())
}

pub struct Renderer {
    _entry: ash::Entry,
    pub(crate) instance: ash::Instance,
    pub(crate) device: ash::Device,
    pub(crate) queue: vk::Queue,
    pub(crate) pool: vk::CommandPool,
    /// Lets the driver reuse compiled shader code across draws that use the same game shaders.
    pub(crate) pipeline_cache: vk::PipelineCache,
    /// Textures and geometry kept between `draw_skinned` calls (see `SkinnedDraw::cache`).
    pub(crate) resources: std::cell::RefCell<crate::skinned::ResourceCache>,
    pub(crate) flying: crate::vk_util::Flying,
    pub(crate) mem: vk::PhysicalDeviceMemoryProperties,
    info: DeviceInfo,
    pub(crate) max_dim: u32,
    pub(crate) msaa_samples: vk::SampleCountFlags,
    pub(crate) depth_stencil_format: vk::Format,
    pub(crate) mipmap_blit_supported: bool,
    pub(crate) present: Option<PresentFns>,
    pub(crate) family: u32,
    pub(crate) phys: vk::PhysicalDevice,
    /// Makes `Renderer` !Sync: queue and command pool need external synchronisation.
    _not_sync: std::marker::PhantomData<std::cell::Cell<()>>,
}

/// RGBA8 colour image owned by a `Renderer`; cannot outlive it.
pub struct OffscreenTarget<'r> {
    r: &'r Renderer,
    pub width: u32,
    pub height: u32,
    pub(crate) image: vk::Image,
    pub(crate) view: vk::ImageView,
    memory: vk::DeviceMemory,
}

/// Extension entry points loaded only when the renderer was made for presenting.
pub(crate) struct PresentFns {
    pub surface: ash::khr::surface::Instance,
    pub wayland: ash::khr::wayland_surface::Instance,
    pub swapchain: ash::khr::swapchain::Device,
}

impl Renderer {
    pub fn new(policy: Policy) -> Result<Renderer, RenderError> {
        Self::create(policy, None)
    }

    /// Like `new`, but enables Wayland presentation and picks a queue family that can present on
    /// `wl_display`. The device is still chosen by `policy` alone.
    ///
    /// # Safety
    /// `wl_display` must be a live `wl_display*` that outlives the renderer.
    pub unsafe fn new_for_present(policy: Policy, wl_display: *mut std::ffi::c_void) -> Result<Renderer, RenderError> {
        if wl_display.is_null() {
            return Err(RenderError::Vulkan("null wl_display".into()));
        }
        Self::create(policy, Some(wl_display))
    }

    fn create(policy: Policy, wl_display: Option<*mut std::ffi::c_void>) -> Result<Renderer, RenderError> {
        crate::device::restrict_loader_to(policy)?;
        let entry = unsafe { ash::Entry::load() }.map_err(|e| RenderError::NoLoader(e.to_string()))?;
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let inst_exts = [ash::khr::surface::NAME.as_ptr(), ash::khr::wayland_surface::NAME.as_ptr()];
        let mut ici = vk::InstanceCreateInfo::default().application_info(&app);
        if wl_display.is_some() {
            ici = ici.enabled_extension_names(&inst_exts);
        }
        let instance = unsafe { entry.create_instance(&ici, None) }.map_err(|e| RenderError::NoLoader(e.to_string()))?;

        let built = (|| {
            let phys_all = unsafe { instance.enumerate_physical_devices() }.map_err(vk_err)?;
            let infos: Vec<DeviceInfo> = phys_all.iter().map(|&d| describe(&instance, d)).collect();
            let idx = select_device(&infos, policy)?;
            let phys = phys_all[idx];
            let wayland = wl_display.map(|_| ash::khr::wayland_surface::Instance::new(&entry, &instance));
            let family = unsafe { instance.get_physical_device_queue_family_properties(phys) }
                .iter()
                .enumerate()
                .position(|(i, q)| {
                    q.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                        && match (&wayland, wl_display) {
                            (Some(w), Some(d)) => unsafe {
                                w.get_physical_device_wayland_presentation_support(phys, i as u32, &mut *(d as *mut vk::wl_display))
                            },
                            _ => true,
                        }
                })
                .ok_or_else(|| RenderError::Vulkan("no graphics queue".into()))? as u32;
            let prio = [1.0f32];
            let qci = [vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(&prio)];
            let mut f13 = vk::PhysicalDeviceVulkan13Features::default().dynamic_rendering(true);
            // The game's translated shaders declare VulkanMemoryModel and ClipDistance.
            let mut f12 = vk::PhysicalDeviceVulkan12Features::default().vulkan_memory_model(true);
            let features = vk::PhysicalDeviceFeatures::default().shader_clip_distance(true);
            let dev_exts = [ash::khr::swapchain::NAME.as_ptr()];
            let mut dci = vk::DeviceCreateInfo::default().queue_create_infos(&qci).enabled_features(&features).push_next(&mut f13).push_next(&mut f12);
            if wl_display.is_some() {
                dci = dci.enabled_extension_names(&dev_exts);
            }
            let device = unsafe { instance.create_device(phys, &dci, None) }.map_err(vk_err)?;
            let queue = unsafe { device.get_device_queue(family, 0) };
            let pool = unsafe {
                device.create_command_pool(
                    &vk::CommandPoolCreateInfo::default()
                        .queue_family_index(family)
                        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                    None,
                )
            }
            .map_err(vk_err)?;
            let pipeline_cache = unsafe { device.create_pipeline_cache(&vk::PipelineCacheCreateInfo::default(), None) }.map_err(vk_err)?;
            let mem = unsafe { instance.get_physical_device_memory_properties(phys) };
            let props = unsafe { instance.get_physical_device_properties(phys) };
            let max_dim = props.limits.max_image_dimension2_d;
            let counts = props.limits.framebuffer_color_sample_counts
                & props.limits.framebuffer_depth_sample_counts
                & props.limits.framebuffer_stencil_sample_counts;
            let msaa_samples = if counts.contains(vk::SampleCountFlags::TYPE_4) {
                vk::SampleCountFlags::TYPE_4
            } else if counts.contains(vk::SampleCountFlags::TYPE_2) {
                vk::SampleCountFlags::TYPE_2
            } else {
                vk::SampleCountFlags::TYPE_1
            };
            let depth_stencil_format = [vk::Format::D24_UNORM_S8_UINT, vk::Format::D32_SFLOAT_S8_UINT]
                .into_iter()
                .find(|&fmt| {
                    let fp = unsafe { instance.get_physical_device_format_properties(phys, fmt) };
                    fp.optimal_tiling_features
                        .contains(vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT)
                })
                .ok_or_else(|| RenderError::Vulkan("no supported depth-stencil attachment format".into()))?;
            let rgba_fp = unsafe { instance.get_physical_device_format_properties(phys, vk::Format::R8G8B8A8_UNORM) };
            let mipmap_blit_supported = rgba_fp.optimal_tiling_features.contains(
                vk::FormatFeatureFlags::BLIT_SRC
                    | vk::FormatFeatureFlags::BLIT_DST
                    | vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR,
            );
            Ok((
                device,
                queue,
                pool,
                pipeline_cache,
                mem,
                infos[idx].clone(),
                max_dim,
                msaa_samples,
                depth_stencil_format,
                mipmap_blit_supported,
                family,
                phys,
            ))
        })();
        match built {
            Ok((
                device,
                queue,
                pool,
                pipeline_cache,
                mem,
                info,
                max_dim,
                msaa_samples,
                depth_stencil_format,
                mipmap_blit_supported,
                family,
                phys,
            )) => Ok(Renderer {
                phys,
                present: wl_display.map(|_| PresentFns {
                    surface: ash::khr::surface::Instance::new(&entry, &instance),
                    wayland: ash::khr::wayland_surface::Instance::new(&entry, &instance),
                    swapchain: ash::khr::swapchain::Device::new(&instance, &device),
                }),
                family,
                _entry: entry,
                instance,
                device,
                queue,
                pool,
                pipeline_cache,
                resources: Default::default(),
                flying: Default::default(),
                mem,
                info,
                max_dim,
                msaa_samples,
                depth_stencil_format,
                mipmap_blit_supported,
                _not_sync: std::marker::PhantomData,
            }),
            Err(e) => {
                unsafe { instance.destroy_instance(None) };
                Err(e)
            }
        }
    }

    pub fn device_info(&self) -> &DeviceInfo {
        &self.info
    }

    pub fn msaa_samples(&self) -> u32 {
        match self.msaa_samples {
            vk::SampleCountFlags::TYPE_4 => 4,
            vk::SampleCountFlags::TYPE_2 => 2,
            _ => 1,
        }
    }

    pub(crate) fn memory_type(&self, bits: u32, flags: vk::MemoryPropertyFlags) -> Result<u32, RenderError> {
        (0..self.mem.memory_type_count)
            .find(|&i| bits & (1 << i) != 0 && self.mem.memory_types[i as usize].property_flags.contains(flags))
            .ok_or_else(|| RenderError::Vulkan("no suitable memory type".into()))
    }

    pub fn offscreen(&self, width: u32, height: u32) -> Result<OffscreenTarget<'_>, RenderError> {
        if width == 0 || height == 0 || width > self.max_dim || height > self.max_dim {
            return Err(RenderError::Vulkan(format!(
                "target size {width}x{height} is outside 1..={}",
                self.max_dim
            )));
        }
        let d = &self.device;
        let ici = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(vk::Format::R8G8B8A8_UNORM)
            .extent(vk::Extent3D { width, height, depth: 1 })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let image = unsafe { d.create_image(&ici, None) }.map_err(vk_err)?;
        let req = unsafe { d.get_image_memory_requirements(image) };
        let mt = self.memory_type(req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
        let memory = unsafe {
            d.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(mt), None)
        }
        .map_err(vk_err)?;
        unsafe { d.bind_image_memory(image, memory, 0) }.map_err(vk_err)?;
        let vci = vk::ImageViewCreateInfo::default()
            .image(image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(vk::Format::R8G8B8A8_UNORM)
            .subresource_range(color_range());
        let view = unsafe { d.create_image_view(&vci, None) }.map_err(vk_err)?;
        Ok(OffscreenTarget { r: self, width, height, image, view, memory })
    }

    /// Clears the target to `rgba` and returns tightly packed RGBA8 pixels (`width * height * 4` bytes).
    pub fn clear_and_read(&self, t: &OffscreenTarget, rgba: [f32; 4]) -> Result<Vec<u8>, RenderError> {
        self.render_and_read(t, rgba, |_| {})
    }

    /// Records a render pass that clears to `clear`, lets `draw` add commands inside it, then reads the image back.
    pub(crate) fn render_and_read(
        &self,
        t: &OffscreenTarget,
        clear: [f32; 4],
        draw: impl FnOnce(vk::CommandBuffer),
    ) -> Result<Vec<u8>, RenderError> {
        if !std::ptr::eq(t.r, self) {
            return Err(RenderError::Vulkan("target belongs to another renderer".into()));
        }
        let d = &self.device;
        let size = (t.width as u64) * (t.height as u64) * 4;
        let buf = unsafe {
            d.create_buffer(
                &vk::BufferCreateInfo::default().size(size).usage(vk::BufferUsageFlags::TRANSFER_DST),
                None,
            )
        }
        .map_err(vk_err)?;
        let req = unsafe { d.get_buffer_memory_requirements(buf) };
        let mt = self.memory_type(
            req.memory_type_bits,
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        )?;
        let bmem = unsafe {
            d.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(mt), None)
        }
        .map_err(vk_err)?;
        let result = (|| {
            unsafe { d.bind_buffer_memory(buf, bmem, 0) }.map_err(vk_err)?;
            let cb = unsafe {
                d.allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(self.pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(1),
                )
            }
            .map_err(vk_err)?[0];
            let fence = unsafe { d.create_fence(&vk::FenceCreateInfo::default(), None) }.map_err(vk_err)?;
            let r = (|| {
                unsafe {
                    d.begin_command_buffer(
                        cb,
                        &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                    )
                }
                .map_err(vk_err)?;
                barrier(
                    d,
                    cb,
                    t.image,
                    (vk::ImageLayout::UNDEFINED, vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL),
                    (vk::AccessFlags::empty(), vk::AccessFlags::COLOR_ATTACHMENT_WRITE),
                    (vk::PipelineStageFlags::TOP_OF_PIPE, vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT),
                );
                let att = [vk::RenderingAttachmentInfo::default()
                    .image_view(t.view)
                    .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .store_op(vk::AttachmentStoreOp::STORE)
                    .clear_value(vk::ClearValue { color: vk::ClearColorValue { float32: clear } })];
                let ri = vk::RenderingInfo::default()
                    .render_area(vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width: t.width, height: t.height } })
                    .layer_count(1)
                    .color_attachments(&att);
                unsafe { d.cmd_begin_rendering(cb, &ri) };
                draw(cb);
                unsafe { d.cmd_end_rendering(cb) };
                barrier(
                    d,
                    cb,
                    t.image,
                    (vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL, vk::ImageLayout::TRANSFER_SRC_OPTIMAL),
                    (vk::AccessFlags::COLOR_ATTACHMENT_WRITE, vk::AccessFlags::TRANSFER_READ),
                    (vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT, vk::PipelineStageFlags::TRANSFER),
                );
                // buffer_row_length 0 means tightly packed rows, so odd widths read back without shear.
                let region = vk::BufferImageCopy::default()
                    .image_subresource(vk::ImageSubresourceLayers {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        mip_level: 0,
                        base_array_layer: 0,
                        layer_count: 1,
                    })
                    .image_extent(vk::Extent3D { width: t.width, height: t.height, depth: 1 });
                unsafe {
                    d.cmd_copy_image_to_buffer(cb, t.image, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, buf, &[region]);
                    // Make the copy's writes visible to the host: a fence wait alone does not guarantee that.
                    let host = vk::BufferMemoryBarrier::default()
                        .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                        .dst_access_mask(vk::AccessFlags::HOST_READ)
                        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .buffer(buf)
                        .offset(0)
                        .size(vk::WHOLE_SIZE);
                    d.cmd_pipeline_barrier(
                        cb,
                        vk::PipelineStageFlags::TRANSFER,
                        vk::PipelineStageFlags::HOST,
                        vk::DependencyFlags::empty(),
                        &[],
                        &[host],
                        &[],
                    );
                    d.end_command_buffer(cb).map_err(vk_err)?;
                    let cbs = [cb];
                    d.queue_submit(self.queue, &[vk::SubmitInfo::default().command_buffers(&cbs)], fence).map_err(vk_err)?;
                    d.wait_for_fences(&[fence], true, u64::MAX).map_err(vk_err)?;
                    let p = d.map_memory(bmem, 0, size, vk::MemoryMapFlags::empty()).map_err(vk_err)?;
                    let out = std::slice::from_raw_parts(p as *const u8, size as usize).to_vec();
                    d.unmap_memory(bmem);
                    Ok(out)
                }
            })();
            unsafe {
                d.destroy_fence(fence, None);
                d.free_command_buffers(self.pool, &[cb]);
            }
            r
        })();
        unsafe {
            d.destroy_buffer(buf, None);
            d.free_memory(bmem, None);
        }
        result
    }
}

fn color_range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        base_mip_level: 0,
        level_count: 1,
        base_array_layer: 0,
        layer_count: 1,
    }
}

fn barrier(
    d: &ash::Device,
    cb: vk::CommandBuffer,
    image: vk::Image,
    layouts: (vk::ImageLayout, vk::ImageLayout),
    access: (vk::AccessFlags, vk::AccessFlags),
    stages: (vk::PipelineStageFlags, vk::PipelineStageFlags),
) {
    let b = vk::ImageMemoryBarrier::default()
        .old_layout(layouts.0)
        .new_layout(layouts.1)
        .src_access_mask(access.0)
        .dst_access_mask(access.1)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(image)
        .subresource_range(color_range());
    unsafe { d.cmd_pipeline_barrier(cb, stages.0, stages.1, vk::DependencyFlags::empty(), &[], &[], &[b]) };
}

impl Drop for OffscreenTarget<'_> {
    fn drop(&mut self) {
        unsafe {
            self.r.device.destroy_image_view(self.view, None);
            self.r.device.destroy_image(self.image, None);
            self.r.device.free_memory(self.memory, None);
        }
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
            let _ = self.settle();
            self.resources.get_mut().destroy(&self.device);
            self.device.destroy_pipeline_cache(self.pipeline_cache, None);
            self.device.destroy_command_pool(self.pool, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}
