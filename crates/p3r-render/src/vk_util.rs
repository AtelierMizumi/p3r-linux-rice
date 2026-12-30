//! Small internal Vulkan resource helpers shared between persistent render passes (`BackdropPass`, `HeroPass`).
use crate::{RenderError, Renderer};
use ash::vk;
use p3r_data::Texture;

pub(crate) fn vk_err(e: vk::Result) -> RenderError {
    RenderError::Vulkan(e.to_string())
}

pub(crate) fn shader_module(d: &ash::Device, spv: &[u8]) -> Result<vk::ShaderModule, RenderError> {
    let words: Vec<u32> = spv
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    unsafe { d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&words), None) }
        .map_err(vk_err)
}

pub(crate) struct OwnedImage {
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub memory: vk::DeviceMemory,
    pub extent: (u32, u32),
}

impl OwnedImage {
    pub fn create(
        r: &Renderer,
        format: vk::Format,
        extent: (u32, u32),
        samples: vk::SampleCountFlags,
        usage: vk::ImageUsageFlags,
        aspect: vk::ImageAspectFlags,
    ) -> Result<Self, RenderError> {
        let d = &r.device;
        let ci = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(vk::Extent3D {
                width: extent.0.max(1),
                height: extent.1.max(1),
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(samples)
            .usage(usage);
        let image = unsafe { d.create_image(&ci, None) }.map_err(vk_err)?;
        let req = unsafe { d.get_image_memory_requirements(image) };
        let mt = r.memory_type(req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
        let memory = match unsafe {
            d.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(mt),
                None,
            )
        } {
            Ok(m) => m,
            Err(e) => {
                unsafe { d.destroy_image(image, None) };
                return Err(vk_err(e));
            }
        };
        if let Err(e) = unsafe { d.bind_image_memory(image, memory, 0) } {
            unsafe {
                d.destroy_image(image, None);
                d.free_memory(memory, None);
            }
            return Err(vk_err(e));
        }
        let view = match unsafe {
            d.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(vk::ImageSubresourceRange {
                        aspect_mask: aspect,
                        base_mip_level: 0,
                        level_count: 1,
                        base_array_layer: 0,
                        layer_count: 1,
                    }),
                None,
            )
        } {
            Ok(v) => v,
            Err(e) => {
                unsafe {
                    d.destroy_image(image, None);
                    d.free_memory(memory, None);
                }
                return Err(vk_err(e));
            }
        };
        Ok(Self {
            image,
            view,
            memory,
            extent,
        })
    }

    pub fn destroy(&mut self, d: &ash::Device) {
        unsafe {
            d.destroy_image_view(self.view, None);
            d.destroy_image(self.image, None);
            d.free_memory(self.memory, None);
        }
    }
}

pub(crate) struct OwnedBuffer {
    pub buffer: vk::Buffer,
    pub memory: vk::DeviceMemory,
    #[allow(dead_code)]
    pub size: usize,
}

impl OwnedBuffer {
    pub fn create_host_visible(
        r: &Renderer,
        usage: vk::BufferUsageFlags,
        size: usize,
    ) -> Result<Self, RenderError> {
        let d = &r.device;
        let alloc_sz = size.max(16) as u64;
        let buffer = unsafe {
            d.create_buffer(&vk::BufferCreateInfo::default().size(alloc_sz).usage(usage), None)
        }
        .map_err(vk_err)?;
        let req = unsafe { d.get_buffer_memory_requirements(buffer) };
        let mt = r.memory_type(
            req.memory_type_bits,
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        )?;
        let memory = match unsafe {
            d.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(mt),
                None,
            )
        } {
            Ok(m) => m,
            Err(e) => {
                unsafe { d.destroy_buffer(buffer, None) };
                return Err(vk_err(e));
            }
        };
        if let Err(e) = unsafe { d.bind_buffer_memory(buffer, memory, 0) } {
            unsafe {
                d.destroy_buffer(buffer, None);
                d.free_memory(memory, None);
            }
            return Err(vk_err(e));
        }
        Ok(Self {
            buffer,
            memory,
            size: alloc_sz as usize,
        })
    }

    pub fn write_bytes(&self, d: &ash::Device, data: &[u8]) -> Result<(), RenderError> {
        unsafe {
            let p = d
                .map_memory(self.memory, 0, data.len().max(1) as u64, vk::MemoryMapFlags::empty())
                .map_err(vk_err)?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), p as *mut u8, data.len());
            d.unmap_memory(self.memory);
        }
        Ok(())
    }

    pub fn destroy(&mut self, d: &ash::Device) {
        unsafe {
            d.destroy_buffer(self.buffer, None);
            d.free_memory(self.memory, None);
        }
    }
}

pub(crate) fn upload_texture_2d(
    r: &Renderer,
    tex: &Texture,
    srgb: bool,
) -> Result<OwnedImage, RenderError> {
    let format = if srgb && tex.srgb {
        vk::Format::R8G8B8A8_SRGB
    } else {
        vk::Format::R8G8B8A8_UNORM
    };
    let mut img = OwnedImage::create(
        r,
        format,
        (tex.width, tex.height),
        vk::SampleCountFlags::TYPE_1,
        vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
        vk::ImageAspectFlags::COLOR,
    )?;
    let mut staging = match OwnedBuffer::create_host_visible(
        r,
        vk::BufferUsageFlags::TRANSFER_SRC,
        tex.rgba8.len(),
    ) {
        Ok(s) => s,
        Err(e) => {
            img.destroy(&r.device);
            return Err(e);
        }
    };
    if let Err(e) = staging.write_bytes(&r.device, &tex.rgba8) {
        staging.destroy(&r.device);
        img.destroy(&r.device);
        return Err(e);
    }
    let res = submit_one_shot(r, |cb| {
        image_barrier(
            &r.device,
            cb,
            img.image,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::UNDEFINED,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            vk::AccessFlags::empty(),
            vk::AccessFlags::TRANSFER_WRITE,
            vk::PipelineStageFlags::TOP_OF_PIPE,
            vk::PipelineStageFlags::TRANSFER,
        );
        let region = vk::BufferImageCopy::default()
            .image_subresource(vk::ImageSubresourceLayers {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                mip_level: 0,
                base_array_layer: 0,
                layer_count: 1,
            })
            .image_extent(vk::Extent3D {
                width: tex.width,
                height: tex.height,
                depth: 1,
            });
        unsafe {
            r.device.cmd_copy_buffer_to_image(
                cb,
                staging.buffer,
                img.image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[region],
            );
        }
        image_barrier(
            &r.device,
            cb,
            img.image,
            vk::ImageAspectFlags::COLOR,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
            vk::AccessFlags::TRANSFER_WRITE,
            vk::AccessFlags::SHADER_READ,
            vk::PipelineStageFlags::TRANSFER,
            vk::PipelineStageFlags::FRAGMENT_SHADER,
        );
        Ok(())
    });
    staging.destroy(&r.device);
    if let Err(e) = res {
        img.destroy(&r.device);
        return Err(e);
    }
    Ok(img)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn image_barrier(
    d: &ash::Device,
    cb: vk::CommandBuffer,
    image: vk::Image,
    aspect: vk::ImageAspectFlags,
    old_layout: vk::ImageLayout,
    new_layout: vk::ImageLayout,
    src_access: vk::AccessFlags,
    dst_access: vk::AccessFlags,
    src_stage: vk::PipelineStageFlags,
    dst_stage: vk::PipelineStageFlags,
) {
    let b = vk::ImageMemoryBarrier::default()
        .old_layout(old_layout)
        .new_layout(new_layout)
        .src_access_mask(src_access)
        .dst_access_mask(dst_access)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(image)
        .subresource_range(vk::ImageSubresourceRange {
            aspect_mask: aspect,
            base_mip_level: 0,
            level_count: 1,
            base_array_layer: 0,
            layer_count: 1,
        });
    unsafe {
        d.cmd_pipeline_barrier(cb, src_stage, dst_stage, vk::DependencyFlags::empty(), &[], &[], &[b]);
    }
}

/// Work handed to the GPU that nobody has waited for yet. The passes of a frame follow each other on one queue, each
/// ending in a barrier for the next, so only the last has to be waited for.
#[derive(Default)]
pub(crate) struct Flying {
    work: std::cell::RefCell<Vec<(vk::Fence, vk::CommandBuffer)>>,
    /// Counts the times everything was waited for.
    round: std::cell::Cell<u64>,
}

/// In which round a pass was last handed over. Its buffers may only be written again in a later one.
#[derive(Default)]
pub(crate) struct Flew(std::cell::Cell<Option<u64>>);

impl Renderer {
    /// Waits for everything handed over and frees what recorded it.
    pub(crate) fn settle(&self) -> Result<(), RenderError> {
        let work = self.flying.work.take();
        self.flying.round.set(self.flying.round.get() + 1);
        if work.is_empty() {
            return Ok(());
        }
        let fences: Vec<_> = work.iter().map(|w| w.0).collect();
        let done = unsafe { self.device.wait_for_fences(&fences, true, u64::MAX) }.map_err(vk_err);
        for (fence, cb) in work {
            unsafe {
                self.device.destroy_fence(fence, None);
                self.device.free_command_buffers(self.pool, &[cb]);
            }
        }
        done
    }

    /// Call before a pass writes anything the GPU may still read from its last turn.
    pub(crate) fn settle_for(&self, pass: &Flew) -> Result<(), RenderError> {
        if pass.0.get() == Some(self.flying.round.get()) { self.settle() } else { Ok(()) }
    }
}

/// Hands the work over and goes on without waiting. What it uses has to live until `settle`.
pub(crate) fn submit_flying(r: &Renderer, pass: &Flew, record: impl FnOnce(vk::CommandBuffer) -> Result<(), RenderError>) -> Result<(), RenderError> {
    let work = submit(r, record)?;
    r.flying.work.borrow_mut().push(work);
    pass.0.set(Some(r.flying.round.get()));
    Ok(())
}

pub(crate) fn submit_one_shot(r: &Renderer, record: impl FnOnce(vk::CommandBuffer) -> Result<(), RenderError>) -> Result<(), RenderError> {
    let (fence, cb) = submit(r, record)?;
    let d = &r.device;
    unsafe {
        let done = d.wait_for_fences(&[fence], true, u64::MAX).map_err(vk_err);
        d.destroy_fence(fence, None);
        d.free_command_buffers(r.pool, &[cb]);
        done
    }
}

fn submit(r: &Renderer, record: impl FnOnce(vk::CommandBuffer) -> Result<(), RenderError>) -> Result<(vk::Fence, vk::CommandBuffer), RenderError> {
    let d = &r.device;
    let cb = unsafe {
        d.allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default()
                .command_pool(r.pool)
                .level(vk::CommandBufferLevel::PRIMARY)
                .command_buffer_count(1),
        )
    }
    .map_err(vk_err)?[0];
    let fence = unsafe { d.create_fence(&vk::FenceCreateInfo::default(), None) }.map_err(vk_err)?;
    let res = (|| {
        unsafe {
            d.begin_command_buffer(
                cb,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )
        }
        .map_err(vk_err)?;
        record(cb)?;
        unsafe {
            d.end_command_buffer(cb).map_err(vk_err)?;
            let cbs = [cb];
            d.queue_submit(r.queue, &[vk::SubmitInfo::default().command_buffers(&cbs)], fence)
                .map_err(vk_err)?;
        }
        Ok(())
    })();
    if res.is_err() {
        unsafe {
            d.destroy_fence(fence, None);
            d.free_command_buffers(r.pool, &[cb]);
        }
    }
    res.map(|()| (fence, cb))
}
