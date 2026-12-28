//! Presenting to a Wayland surface through a swapchain. The pure choices live at the top; the Vulkan
//! objects follow below.
use crate::ui_pass::PresentSlot;
use crate::{RenderError, Renderer, UiItem};
use ash::vk;

fn vk_err(e: vk::Result) -> RenderError {
    RenderError::Vulkan(e.to_string())
}

/// Swapchain extent. `current` is the size the surface fixes (None when the compositor leaves it to us).
pub fn choose_extent(requested: (u32, u32), min: (u32, u32), max: (u32, u32), current: Option<(u32, u32)>) -> Result<(u32, u32), RenderError> {
    let ext = match current {
        Some(c) => c,
        None => (requested.0.clamp(min.0.max(1), max.0.max(1)), requested.1.clamp(min.1.max(1), max.1.max(1))),
    };
    if requested.0 == 0 || requested.1 == 0 || ext.0 == 0 || ext.1 == 0 {
        return Err(RenderError::Vulkan(format!("swapchain extent {ext:?} (requested {requested:?}) has a zero side")));
    }
    Ok(ext)
}

/// 8-bit UNORM, no sRGB conversion: the UI pass writes the numbers it computes, as it does offscreen.
pub fn choose_format(offered: &[vk::SurfaceFormatKHR]) -> Result<vk::SurfaceFormatKHR, RenderError> {
    for want in [vk::Format::B8G8R8A8_UNORM, vk::Format::R8G8B8A8_UNORM] {
        if let Some(f) = offered.iter().find(|f| f.format == want && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR) {
            return Ok(*f);
        }
    }
    Err(RenderError::Vulkan(format!(
        "no 8-bit UNORM surface format; offered {:?}",
        offered.iter().map(|f| format!("{:?}", f.format)).collect::<Vec<_>>()
    )))
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PresentError {
    /// The swapchain no longer matches the surface: call `resize` and draw again.
    #[error("swapchain out of date")]
    OutOfDate,
    #[error("surface lost")]
    Lost,
    /// No image became free within the wait (an idle or hidden output): try again later, nothing is wrong.
    #[error("no swapchain image free yet")]
    NotReady,
    #[error("{0}")]
    Other(String),
}

impl From<RenderError> for PresentError {
    fn from(e: RenderError) -> Self {
        PresentError::Other(e.to_string())
    }
}

/// Longest a frame waits for a free swapchain image. A compositor that stops delivering frames (output off, window
/// hidden) must not freeze the daemon's event loop: keys and commands are served between attempts.
const ACQUIRE_WAIT_NS: u64 = 100_000_000;

fn present_err(r: vk::Result) -> PresentError {
    match r {
        vk::Result::ERROR_OUT_OF_DATE_KHR => PresentError::OutOfDate,
        vk::Result::ERROR_SURFACE_LOST_KHR => PresentError::Lost,
        vk::Result::TIMEOUT | vk::Result::NOT_READY => PresentError::NotReady,
        other => PresentError::Other(other.to_string()),
    }
}

/// Swapchain on a Wayland surface. Borrows the renderer, so it is dropped first.
pub struct PresentTarget<'r> {
    r: &'r Renderer,
    surface: vk::SurfaceKHR,
    swapchain: vk::SwapchainKHR,
    images: Vec<vk::Image>,
    views: Vec<vk::ImageView>,
    msaa_color: Option<(vk::Image, vk::ImageView, vk::DeviceMemory)>,
    depth_stencil: Option<(vk::Image, vk::ImageView, vk::DeviceMemory)>,
    render_done: Vec<vk::Semaphore>,
    acquire: vk::Semaphore,
    format: vk::SurfaceFormatKHR,
    extent: (u32, u32),
    /// Frames presented since creation (used by the idle measurement).
    pub frames_presented: u64,
    /// How long the last frame waited for the screen (a free image, the turn to present) rather than worked.
    pub waited: std::time::Duration,
}

impl Renderer {
    /// # Safety
    /// `wl_display` and `wl_surface` must be live and outlive the target.
    pub unsafe fn present_target(
        &self,
        wl_display: *mut std::ffi::c_void,
        wl_surface: *mut std::ffi::c_void,
        width: u32,
        height: u32,
    ) -> Result<PresentTarget<'_>, RenderError> {
        let f = self.present.as_ref().ok_or_else(|| RenderError::Vulkan("renderer was not made for presenting".into()))?;
        let ci = vk::WaylandSurfaceCreateInfoKHR::default().display(wl_display).surface(wl_surface);
        let surface = f.wayland.create_wayland_surface(&ci, None).map_err(vk_err)?;
        let mut t = PresentTarget {
            r: self,
            surface,
            swapchain: vk::SwapchainKHR::null(),
            images: vec![],
            views: vec![],
            msaa_color: None,
            depth_stencil: None,
            render_done: vec![],
            acquire: vk::Semaphore::null(),
            format: vk::SurfaceFormatKHR::default(),
            extent: (0, 0),
            frames_presented: 0,
            waited: std::time::Duration::ZERO,
        };
        // On error `t` drops and releases what exists so far.
        let ok = f.surface.get_physical_device_surface_support(self.phys, self.family, surface).map_err(vk_err)?;
        if !ok {
            return Err(RenderError::Vulkan("the chosen queue family cannot present to this surface".into()));
        }
        t.acquire = self.device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None).map_err(vk_err)?;
        t.build(width, height)?;
        Ok(t)
    }
}

impl PresentTarget<'_> {
    pub fn extent(&self) -> (u32, u32) {
        self.extent
    }

    fn destroy_chain(&mut self) {
        let d = &self.r.device;
        unsafe {
            let _ = d.device_wait_idle();
            if let Some((img, view, mem)) = self.msaa_color.take() {
                d.destroy_image_view(view, None);
                d.destroy_image(img, None);
                d.free_memory(mem, None);
            }
            if let Some((img, view, mem)) = self.depth_stencil.take() {
                d.destroy_image_view(view, None);
                d.destroy_image(img, None);
                d.free_memory(mem, None);
            }
            for v in self.views.drain(..) {
                d.destroy_image_view(v, None);
            }
            for s in self.render_done.drain(..) {
                d.destroy_semaphore(s, None);
            }
            if self.swapchain != vk::SwapchainKHR::null() {
                if let Some(f) = &self.r.present {
                    f.swapchain.destroy_swapchain(self.swapchain, None);
                }
                self.swapchain = vk::SwapchainKHR::null();
            }
        }
        self.images.clear();
    }

    fn build(&mut self, width: u32, height: u32) -> Result<(), RenderError> {
        let f = self.r.present.as_ref().expect("checked at creation");
        let caps = unsafe { f.surface.get_physical_device_surface_capabilities(self.r.phys, self.surface) }.map_err(vk_err)?;
        let formats = unsafe { f.surface.get_physical_device_surface_formats(self.r.phys, self.surface) }.map_err(vk_err)?;
        let format = choose_format(&formats)?;
        let current = (caps.current_extent.width != u32::MAX).then_some((caps.current_extent.width, caps.current_extent.height));
        let extent = choose_extent((width, height), (caps.min_image_extent.width, caps.min_image_extent.height), (caps.max_image_extent.width, caps.max_image_extent.height), current)?;
        if !caps.supported_usage_flags.contains(vk::ImageUsageFlags::COLOR_ATTACHMENT) {
            return Err(RenderError::Vulkan("surface does not allow colour attachment use".into()));
        }
        let count = (caps.min_image_count + 1).min(if caps.max_image_count == 0 { u32::MAX } else { caps.max_image_count });
        let old = self.swapchain;
        let ci = vk::SwapchainCreateInfoKHR::default()
            .surface(self.surface)
            .min_image_count(count)
            .image_format(format.format)
            .image_color_space(format.color_space)
            .image_extent(vk::Extent2D { width: extent.0, height: extent.1 })
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(caps.current_transform)
            // The wipes of opening and closing cut through to the desktop; every other frame is opaque.
            .composite_alpha(if caps.supported_composite_alpha.contains(vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED) {
                vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED
            } else if caps.supported_composite_alpha.contains(vk::CompositeAlphaFlagsKHR::OPAQUE) {
                vk::CompositeAlphaFlagsKHR::OPAQUE
            } else {
                vk::CompositeAlphaFlagsKHR::INHERIT
            })
            .present_mode(vk::PresentModeKHR::FIFO)
            .clipped(true)
            .old_swapchain(old);
        let d = &self.r.device;
        unsafe {
            let _ = d.device_wait_idle();
            let new = f.swapchain.create_swapchain(&ci, None).map_err(vk_err)?;
            // Views and semaphores of the old chain go; the retired chain itself is destroyed now that it is idle.
            self.swapchain = old;
            self.destroy_chain();
            self.swapchain = new;
            self.images = f.swapchain.get_swapchain_images(new).map_err(vk_err)?;
            for &img in &self.images {
                let v = d
                    .create_image_view(
                        &vk::ImageViewCreateInfo::default().image(img).view_type(vk::ImageViewType::TYPE_2D).format(format.format).subresource_range(vk::ImageSubresourceRange {
                            aspect_mask: vk::ImageAspectFlags::COLOR,
                            base_mip_level: 0,
                            level_count: 1,
                            base_array_layer: 0,
                            layer_count: 1,
                        }),
                        None,
                    )
                    .map_err(vk_err)?;
                self.views.push(v);
                self.render_done.push(d.create_semaphore(&vk::SemaphoreCreateInfo::default(), None).map_err(vk_err)?);
            }
            if self.r.msaa_samples != vk::SampleCountFlags::TYPE_1 {
                self.msaa_color = Some(self.alloc_attachment(
                    format.format,
                    extent,
                    self.r.msaa_samples,
                    vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSIENT_ATTACHMENT,
                    vk::ImageAspectFlags::COLOR,
                )?);
            }
            self.depth_stencil = Some(self.alloc_attachment(
                self.r.depth_stencil_format,
                extent,
                self.r.msaa_samples,
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::TRANSIENT_ATTACHMENT,
                vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL,
            )?);
        }
        self.format = format;
        self.extent = extent;
        Ok(())
    }

    fn alloc_attachment(
        &self,
        format: vk::Format,
        extent: (u32, u32),
        samples: vk::SampleCountFlags,
        usage: vk::ImageUsageFlags,
        aspect: vk::ImageAspectFlags,
    ) -> Result<(vk::Image, vk::ImageView, vk::DeviceMemory), RenderError> {
        let d = &self.r.device;
        let ci = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(vk::Extent3D { width: extent.0, height: extent.1, depth: 1 })
            .mip_levels(1)
            .array_layers(1)
            .samples(samples)
            .usage(usage);
        let img = unsafe { d.create_image(&ci, None) }.map_err(vk_err)?;
        let req = unsafe { d.get_image_memory_requirements(img) };
        let mt = self.r.memory_type(req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
        let mem = match unsafe {
            d.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(mt), None)
        } {
            Ok(m) => m,
            Err(e) => {
                unsafe { d.destroy_image(img, None) };
                return Err(vk_err(e));
            }
        };
        if let Err(e) = unsafe { d.bind_image_memory(img, mem, 0) } {
            unsafe {
                d.destroy_image(img, None);
                d.free_memory(mem, None);
            }
            return Err(vk_err(e));
        }
        let view = match unsafe {
            d.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(img)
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
                    d.destroy_image(img, None);
                    d.free_memory(mem, None);
                }
                return Err(vk_err(e));
            }
        };
        Ok((img, view, mem))
    }

    /// Rebuilds the swapchain for a new surface size. A zero side is an error, never a zero-extent chain.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), RenderError> {
        self.build(width, height)
    }

    /// Draws `items` (canvas of `canvas` UI pixels mapped onto `viewport` = x, y, w, h target pixels) and presents.
    pub fn draw_and_present(&mut self, canvas: [f32; 2], viewport: [f32; 4], clear: [f32; 4], items: &[UiItem]) -> Result<(), PresentError> {
        let f = self.r.present.as_ref().expect("checked at creation");
        let asked = std::time::Instant::now();
        let (index, _suboptimal) = unsafe { f.swapchain.acquire_next_image(self.swapchain, ACQUIRE_WAIT_NS, self.acquire, vk::Fence::null()) }.map_err(present_err)?;
        self.waited = asked.elapsed();
        let i = index as usize;
        let slot = PresentSlot {
            image: self.images[i],
            view: self.views[i],
            msaa_color: self.msaa_color.map(|(img, view, _)| (img, view)),
            depth_stencil: self.depth_stencil.map(|(img, view, _)| (img, view)).expect("depth_stencil initialized"),
            format: self.format.format,
            extent: self.extent,
            viewport,
            canvas,
            wait: self.acquire,
            signal: self.render_done[i],
        };
        self.r.draw_ui_present(slot, clear, items)?;
        let swapchains = [self.swapchain];
        let indices = [index];
        let waits = [self.render_done[i]];
        let pi = vk::PresentInfoKHR::default().swapchains(&swapchains).image_indices(&indices).wait_semaphores(&waits);
        let asked = std::time::Instant::now();
        unsafe { f.swapchain.queue_present(self.r.queue, &pi) }.map_err(present_err)?;
        self.waited += asked.elapsed();
        self.frames_presented += 1;
        Ok(())
    }
}

impl Drop for PresentTarget<'_> {
    fn drop(&mut self) {
        self.destroy_chain();
        unsafe {
            if self.acquire != vk::Semaphore::null() {
                self.r.device.destroy_semaphore(self.acquire, None);
            }
            if let Some(f) = &self.r.present {
                f.surface.destroy_surface(self.surface, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acquire_timeouts_are_not_errors() {
        assert_eq!(present_err(vk::Result::TIMEOUT), PresentError::NotReady);
        assert_eq!(present_err(vk::Result::NOT_READY), PresentError::NotReady);
        assert_eq!(present_err(vk::Result::ERROR_OUT_OF_DATE_KHR), PresentError::OutOfDate);
        assert_eq!(present_err(vk::Result::ERROR_SURFACE_LOST_KHR), PresentError::Lost);
        assert!(matches!(present_err(vk::Result::ERROR_DEVICE_LOST), PresentError::Other(_)));
    }

    #[test]
    fn extent_rejects_zero_in_either_axis() {
        assert!(choose_extent((0, 600), (1, 1), (4096, 4096), None).is_err());
        assert!(choose_extent((800, 0), (1, 1), (4096, 4096), None).is_err());
    }

    #[test]
    fn extent_clamps_to_the_surface_limits() {
        assert_eq!(choose_extent((5000, 10), (16, 16), (4096, 2048), None).unwrap(), (4096, 16));
    }

    #[test]
    fn extent_uses_the_size_the_compositor_fixes() {
        assert_eq!(choose_extent((800, 600), (1, 1), (4096, 4096), Some((1920, 1080))).unwrap(), (1920, 1080));
        assert!(choose_extent((800, 600), (1, 1), (4096, 4096), Some((0, 1080))).is_err());
    }

    #[test]
    fn format_prefers_unorm_and_names_what_was_offered_otherwise() {
        let f = |format| vk::SurfaceFormatKHR { format, color_space: vk::ColorSpaceKHR::SRGB_NONLINEAR };
        let got = choose_format(&[f(vk::Format::R16G16B16A16_SFLOAT), f(vk::Format::B8G8R8A8_UNORM)]).unwrap();
        assert_eq!(got.format, vk::Format::B8G8R8A8_UNORM);
        let err = choose_format(&[f(vk::Format::R16G16B16A16_SFLOAT)]).unwrap_err().to_string();
        assert!(err.contains("R16G16B16A16_SFLOAT"), "{err}");
    }
}
