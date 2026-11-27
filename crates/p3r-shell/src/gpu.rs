use crate::anim::SkeletonAnimator;
use crate::loader::{AssetLoadError, BakedAssets, DecodedKtx2, ShellThemeColors};
use crate::power::{
    read_system_ram_mb, resolve_quality_tier, GpuPolicy, HardwareConfig, QualityTier,
};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use p3r_baker::p3rbin::{MaterialKind, SkinnedVertex};
use raw_window_handle::{
    RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle,
};
use std::collections::HashMap;
use std::ffi::c_void;
use std::fs;
use std::mem::size_of;
use std::path::Path;
use std::ptr::NonNull;
use std::thread::JoinHandle;
use std::time::Instant;
use wgpu::util::DeviceExt;

pub struct StartupTimings {
    pub vulkan_init_ms: f64,
    pub assets_join_ms: f64,
    pub pipelines_ms: f64,
    pub surface_attach_ms: f64,
}

const INTEL_VENDOR_ID: u32 = 0x8086;
const AMD_VENDOR_ID: u32 = 0x1002;
const MAX_BONES: usize = 512;
const CAMP_COLOR_CURVE_ROW0_V: f32 = 0.5 / 64.0;
const DEFAULT_SWAPCHAIN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8UnormSrgb;
const INITIAL_WIDTH: u32 = 1280;
const INITIAL_HEIGHT: u32 = 720;

pub const WGSL_CAMP_MONOCHROME: &str = include_str!("../shaders/camp_monochrome.wgsl");
pub const WGSL_CAMP_WAVE: &str = include_str!("../shaders/camp_wave.wgsl");
pub const WGSL_BLIT_BACKDROP: &str = include_str!("../shaders/blit_backdrop.wgsl");
pub const WGSL_CHARA_CAMP: &str = include_str!("../shaders/chara_camp.wgsl");
pub const WGSL_CHARA_OLOP: &str = include_str!("../shaders/chara_olop.wgsl");
pub const WGSL_WATER_LIGHT: &str = include_str!("../shaders/water_light.wgsl");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct WaterLightUniforms {
    deep_bg: [f32; 3],
    time: f32,
    grad_a: [f32; 3],
    _pad0: f32,
    grad_b: [f32; 3],
    _pad1: f32,
    water_light_a: [f32; 3],
    aspect: f32,
    water_light_b: [f32; 3],
    _pad2: f32,
}

struct WaterLightResources {
    pipeline: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    bg: wgpu::BindGroup,
}

pub struct BackgroundGpuSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MonoUniforms {
    resolution: [f32; 2],
    a_threshold: f32,
    b_threshold: f32,
    c_threshold: f32,
    d_threshold: f32,
    e_threshold: f32,
    contrast: f32,
    line_width: f32,
    alpha: f32,
    param: f32,
    input_scale: f32,
    tex_size: [f32; 2],
    _pad: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct WaveUniforms {
    color: [f32; 4],
    tint_color: [f32; 4],
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    scale_width: f32,
    scale_height: f32,
    wave_speed: f32,
    reflected_light_speed: f32,
    time: f32,
    _pad: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameUniforms {
    view_proj: [[f32; 4]; 4],
    view: [[f32; 4]; 4],
    viewport_size: [f32; 2],
    grad_off: f32,
    cel_step_edge: f32,
    light_dir: [f32; 3],
    paint_blend: f32,
    grad_color_a: [f32; 3],
    _pad0: f32,
    grad_color_b: [f32; 3],
    _pad1: f32,
    env_fill_color: [f32; 3],
    _pad2: f32,
    sphere_color: [f32; 4],
    sphere_pos: [f32; 2],
    sphere_radius: f32,
    sphere_hardness: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MaterialUniforms {
    light_color: [f32; 3],
    mat_kind: u32,
    shadow_color: [f32; 3],
    has_color_tex: u32,
    fill_color: [f32; 3],
    toon_threshold: f32,
    shadow_desaturation: f32,
    paint_intensity: f32,
    _pad: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct OutlineUniforms {
    line_color: [f32; 3],
    line_width_near: f32,
    line_width_far: f32,
    outline_sign: f32,
    _pad: [f32; 2],
}

enum SubmeshBindGroup {
    Camp(wgpu::BindGroup),
    Outline(wgpu::BindGroup),
}

struct DrawSubmesh {
    material_kind: MaterialKind,
    first_index: u32,
    index_count: u32,
    bind_group: SubmeshBindGroup,
}

struct RenderTargets {
    width: u32,
    height: u32,
    rt_mono_view: wgpu::TextureView,
    rt_backdrop_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    blit_mono_bg: wgpu::BindGroup,
    blit_backdrop_bg: wgpu::BindGroup,
    rt_vram_bytes: u64,
}

pub struct GpuRenderer {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    has_passthrough: bool,
    pipeline_cache: Option<wgpu::PipelineCache>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    surface_config: wgpu::SurfaceConfiguration,
    surface_configured: bool,
    pub gpu_vendor_hex: String,
    #[allow(dead_code)]
    pub adapter_name: String,
    pub resolved_quality_tier: QualityTier,
    sampler: wgpu::Sampler,
    clamp_sampler: wgpu::Sampler,

    mono_pipeline: wgpu::RenderPipeline,
    mono_bgl: wgpu::BindGroupLayout,
    mono_uniform_buf: wgpu::Buffer,
    mono_bg: wgpu::BindGroup,
    color_curve_view: wgpu::TextureView,

    wave_pipeline: wgpu::RenderPipeline,
    wave_uniform_buf: wgpu::Buffer,
    wave_bg: wgpu::BindGroup,
    warp0_view: wgpu::TextureView,
    warp1_view: wgpu::TextureView,
    caustics_view: wgpu::TextureView,
    water_light: Option<WaterLightResources>,

    blit_mono_pipeline: wgpu::RenderPipeline,
    blit_pipeline: wgpu::RenderPipeline,
    ui_overlay_pipeline: wgpu::RenderPipeline,
    blit_bgl: wgpu::BindGroupLayout,
    ui_overlay_tex: Option<(u32, u32, wgpu::Texture)>,
    ui_overlay_bg: Option<wgpu::BindGroup>,
    ui_vram_bytes: u64,

    chara_camp_pipeline: wgpu::RenderPipeline,
    chara_olop_pipeline: wgpu::RenderPipeline,
    frame_uniform_buf: wgpu::Buffer,
    bone_buffer: wgpu::Buffer,
    frame_bgl: wgpu::BindGroupLayout,
    frame_bg: wgpu::BindGroup,

    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    draw_submeshes: Vec<DrawSubmesh>,

    capture_vram_bytes: u64,
    static_vram_bytes: u64,
    targets: RenderTargets,
    theme: ShellThemeColors,
}

pub struct PrebuiltGpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    has_passthrough: bool,
    device: wgpu::Device,
    queue: wgpu::Queue,
    gpu_vendor_hex: String,
    adapter_name: String,
    resolved_quality_tier: QualityTier,
    sampler: wgpu::Sampler,
    clamp_sampler: wgpu::Sampler,
    pipeline_cache: Option<wgpu::PipelineCache>,

    mono_pipeline: wgpu::RenderPipeline,
    mono_bgl: wgpu::BindGroupLayout,
    mono_uniform_buf: wgpu::Buffer,
    mono_bg: wgpu::BindGroup,
    color_curve_view: wgpu::TextureView,

    wave_pipeline: wgpu::RenderPipeline,
    wave_uniform_buf: wgpu::Buffer,
    wave_bg: wgpu::BindGroup,
    warp0_view: wgpu::TextureView,
    warp1_view: wgpu::TextureView,
    caustics_view: wgpu::TextureView,

    blit_mono_pipeline: wgpu::RenderPipeline,
    blit_pipeline: wgpu::RenderPipeline,
    ui_overlay_pipeline: wgpu::RenderPipeline,
    blit_shader: wgpu::ShaderModule,
    blit_pl: wgpu::PipelineLayout,
    blit_bgl: wgpu::BindGroupLayout,

    chara_camp_pipeline: wgpu::RenderPipeline,
    chara_olop_pipeline: wgpu::RenderPipeline,
    chara_shader: wgpu::ShaderModule,
    chara_pl: wgpu::PipelineLayout,
    olop_shader: wgpu::ShaderModule,
    olop_pl: wgpu::PipelineLayout,
    vertex_layout: wgpu::VertexBufferLayout<'static>,
    frame_uniform_buf: wgpu::Buffer,
    bone_buffer: wgpu::Buffer,
    frame_bgl: wgpu::BindGroupLayout,
    frame_bg: wgpu::BindGroup,

    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    draw_submeshes: Vec<DrawSubmesh>,

    capture_vram_bytes: u64,
    static_vram_bytes: u64,
    targets: RenderTargets,
    swapchain_format: wgpu::TextureFormat,
    theme: ShellThemeColors,
    assets: BakedAssets,
    timings: StartupTimings,
}

pub fn select_adapter_index(
    adapters: &[(wgpu::DeviceType, u32)],
    policy: GpuPolicy,
) -> Option<usize> {
    let preferred_igpu = || {
        adapters
            .iter()
            .position(|&(ty, v)| {
                ty == wgpu::DeviceType::IntegratedGpu
                    && (v == INTEL_VENDOR_ID || v == AMD_VENDOR_ID)
            })
            .or_else(|| {
                adapters
                    .iter()
                    .position(|&(ty, _)| ty == wgpu::DeviceType::IntegratedGpu)
            })
    };
    let first_dgpu = || {
        adapters
            .iter()
            .position(|&(ty, _)| ty == wgpu::DeviceType::DiscreteGpu)
    };

    match policy {
        GpuPolicy::StrictIgpu => preferred_igpu(),
        GpuPolicy::Auto => preferred_igpu()
            .or_else(first_dgpu)
            .or_else(|| {
                adapters
                    .iter()
                    .position(|&(ty, _)| ty != wgpu::DeviceType::Other)
            })
            .or_else(|| (!adapters.is_empty()).then_some(0)),
        GpuPolicy::PreferDiscrete => first_dgpu()
            .or_else(preferred_igpu)
            .or_else(|| (!adapters.is_empty()).then_some(0)),
    }
}

pub fn prebuild_gpu(
    assets_thread: JoinHandle<Result<BakedAssets, AssetLoadError>>,
    baked_dir: &Path,
    theme: ShellThemeColors,
    hardware: HardwareConfig,
) -> Result<PrebuiltGpu, String> {
    let t_vk = Instant::now();
    let mut inst_desc = wgpu::InstanceDescriptor::new_without_display_handle();
    inst_desc.backends = wgpu::Backends::VULKAN;
    inst_desc.flags = wgpu::InstanceFlags::empty();
    let instance = wgpu::Instance::new(inst_desc);

    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN));
    let adapter_meta: Vec<(wgpu::DeviceType, u32)> = adapters
        .iter()
        .map(|a| {
            let i = a.get_info();
            (i.device_type, i.vendor)
        })
        .collect();
    let selected_idx = select_adapter_index(&adapter_meta, hardware.gpu_policy);
    let adapter = if let Some(idx) = selected_idx {
        adapters.into_iter().nth(idx).ok_or_else(|| {
            "Selected Vulkan adapter vanished during enumeration".to_string()
        })?
    } else if hardware.gpu_policy == GpuPolicy::StrictIgpu {
        return Err(
            "Strict iGPU policy blocked startup: no IntegratedGpu Vulkan adapter found".to_string(),
        );
    } else {
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: false,
            ..Default::default()
        }))
        .map_err(|e| format!("No Vulkan adapter available: {e}"))?
    };

    let info = adapter.get_info();
    if hardware.gpu_policy == GpuPolicy::StrictIgpu
        && info.device_type != wgpu::DeviceType::IntegratedGpu
    {
        return Err(format!(
            "Strict iGPU policy violated by {:?} (0x{:04x})",
            info.device_type, info.vendor
        ));
    }
    let gpu_vendor_hex = format!("0x{:04x}", info.vendor);
    let adapter_name = info.name.clone();
    let total_ram_mb = read_system_ram_mb(Path::new("/proc/meminfo"));
    let cpu_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let resolved_quality_tier = resolve_quality_tier(
        hardware.quality_tier,
        &adapter_name,
        info.device_type,
        total_ram_mb,
        cpu_threads,
    );

    let has_pipeline_cache = adapter.features().contains(wgpu::Features::PIPELINE_CACHE);
    let has_passthrough = adapter.features().contains(wgpu::Features::PASSTHROUGH_SHADERS);
    let mut req_features = wgpu::Features::empty();
    if adapter.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC) {
        req_features |= wgpu::Features::TEXTURE_COMPRESSION_BC;
    }
    if has_pipeline_cache {
        req_features |= wgpu::Features::PIPELINE_CACHE;
    }
    if has_passthrough {
        req_features |= wgpu::Features::PASSTHROUGH_SHADERS;
    }

    let experimental_features = if has_passthrough {
        // Safety: passthrough SPIR-V modules are precompiled and validated from our own WGSL at build time.
        unsafe { wgpu::ExperimentalFeatures::enabled() }
    } else {
        wgpu::ExperimentalFeatures::disabled()
    };

    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("p3r-shell-intel-igpu"),
        required_features: req_features,
        required_limits: wgpu::Limits::default(),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        trace: wgpu::Trace::Off,
        experimental_features,
    }))
    .map_err(|e| format!("failed to open Intel iGPU Vulkan device: {e}"))?;

    let cache_path = baked_dir.join("pipeline-cache-spv-v1.bin");
    let prev_cache_bytes = if has_pipeline_cache {
        fs::read(&cache_path).ok()
    } else {
        None
    };
    let pipeline_cache = if has_pipeline_cache {
        // Safety: data came from our own pipeline-cache.bin written by wgpu on this machine, fallback=true handles mismatch.
        Some(unsafe {
            device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
                label: Some("p3r-pipeline-cache"),
                data: prev_cache_bytes.as_deref(),
                fallback: true,
            })
        })
    } else {
        None
    };
    let vulkan_init_ms = t_vk.elapsed().as_secs_f64() * 1000.0;

    let t_join = Instant::now();
    let assets = assets_thread
        .join()
        .map_err(|_| "asset loader thread panicked".to_string())?
        .map_err(|e| format!("failed to load baked assets from {}: {e}", baked_dir.display()))?;
    let assets_join_ms = t_join.elapsed().as_secs_f64() * 1000.0;

    let t_pipe = Instant::now();

    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("p3r-linear-sampler"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let clamp_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("p3r-clamp-sampler"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });

    let mono_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("mono-bgl"),
        entries: &[
            bgl_uniform(0, wgpu::ShaderStages::FRAGMENT),
            bgl_texture(1, wgpu::ShaderStages::FRAGMENT),
            bgl_texture(2, wgpu::ShaderStages::FRAGMENT),
            bgl_sampler(3, wgpu::ShaderStages::FRAGMENT),
        ],
    });
    let mono_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("mono-pl"),
        bind_group_layouts: &[Some(&mono_bgl)],
        immediate_size: 0,
    });

    let wave_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("wave-bgl"),
        entries: &[
            bgl_uniform(0, wgpu::ShaderStages::FRAGMENT),
            bgl_texture(1, wgpu::ShaderStages::FRAGMENT),
            bgl_texture(2, wgpu::ShaderStages::FRAGMENT),
            bgl_texture(3, wgpu::ShaderStages::FRAGMENT),
            bgl_sampler(4, wgpu::ShaderStages::FRAGMENT),
        ],
    });
    let wave_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("wave-pl"),
        bind_group_layouts: &[Some(&wave_bgl)],
        immediate_size: 0,
    });

    let blit_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("blit-bgl"),
        entries: &[
            bgl_texture(0, wgpu::ShaderStages::FRAGMENT),
            bgl_sampler(1, wgpu::ShaderStages::FRAGMENT),
        ],
    });
    let blit_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("blit-pl"),
        bind_group_layouts: &[Some(&blit_bgl)],
        immediate_size: 0,
    });

    let vertex_layout = wgpu::VertexBufferLayout {
        array_stride: size_of::<SkinnedVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 12,
                shader_location: 1,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 24,
                shader_location: 2,
                format: wgpu::VertexFormat::Float32x2,
            },
            wgpu::VertexAttribute {
                offset: 32,
                shader_location: 3,
                format: wgpu::VertexFormat::Uint16x4,
            },
            wgpu::VertexAttribute {
                offset: 40,
                shader_location: 4,
                format: wgpu::VertexFormat::Float32x4,
            },
        ],
    };

    let frame_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("frame-bgl"),
        entries: &[
            bgl_uniform(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            bgl_texture(2, wgpu::ShaderStages::FRAGMENT),
            bgl_sampler(3, wgpu::ShaderStages::FRAGMENT),
        ],
    });
    let mat_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("mat-bgl"),
        entries: &[
            bgl_uniform(0, wgpu::ShaderStages::FRAGMENT),
            bgl_texture(1, wgpu::ShaderStages::FRAGMENT),
        ],
    });
    let chara_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("chara-pl"),
        bind_group_layouts: &[Some(&frame_bgl), Some(&mat_bgl)],
        immediate_size: 0,
    });

    let olop_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("olop-bgl"),
        entries: &[bgl_uniform(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
    });
    let olop_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("olop-pl"),
        bind_group_layouts: &[Some(&frame_bgl), Some(&olop_bgl)],
        immediate_size: 0,
    });

    let swapchain_format = DEFAULT_SWAPCHAIN_FORMAT;
    let cache_ref = pipeline_cache.as_ref();

    let (
        (mono_pipeline, wave_pipeline),
        (blit_shader, blit_mono_pipeline, blit_pipeline, ui_overlay_pipeline),
        (chara_shader, chara_camp_pipeline),
        (olop_shader, chara_olop_pipeline),
        (
            color_curve_view,
            warp0_view,
            warp1_view,
            caustics_view,
            mono_uniform_buf,
            mono_bg,
            wave_uniform_buf,
            wave_bg,
            frame_uniform_buf,
            bone_buffer,
            frame_bg,
            vertex_buffer,
            index_buffer,
            draw_submeshes,
            capture_vram_bytes,
            static_vram_bytes,
            targets,
        ),
    ) = std::thread::scope(|s| {
        let h_mono_wave = s.spawn(|| {
            let mono_shader = load_shader_module(
                &device,
                has_passthrough,
                "camp_monochrome",
                WGSL_CAMP_MONOCHROME,
                wgpu::include_spirv_raw!(concat!(env!("OUT_DIR"), "/camp_monochrome.spv")),
            );
            let mono_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("mono-pipeline"),
                layout: Some(&mono_pl),
                vertex: wgpu::VertexState {
                    module: &mono_shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &mono_shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8UnormSrgb,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: cache_ref,
            });

            let wave_shader = load_shader_module(
                &device,
                has_passthrough,
                "camp_wave",
                WGSL_CAMP_WAVE,
                wgpu::include_spirv_raw!(concat!(env!("OUT_DIR"), "/camp_wave.spv")),
            );
            let wave_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("wave-pipeline"),
                layout: Some(&wave_pl),
                vertex: wgpu::VertexState {
                    module: &wave_shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &wave_shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8UnormSrgb,
                        blend: Some(wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent::OVER,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: cache_ref,
            });
            (mono_pipeline, wave_pipeline)
        });

        let h_blit = s.spawn(|| {
            let blit_shader = load_shader_module(
                &device,
                has_passthrough,
                "blit_backdrop",
                WGSL_BLIT_BACKDROP,
                wgpu::include_spirv_raw!(concat!(env!("OUT_DIR"), "/blit_backdrop.spv")),
            );
            let blit_mono_pipeline =
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("blit-mono-pipeline"),
                    layout: Some(&blit_pl),
                    vertex: wgpu::VertexState {
                        module: &blit_shader,
                        entry_point: Some("vs_main"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &blit_shader,
                        entry_point: Some("fs_main"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: wgpu::TextureFormat::Rgba8UnormSrgb,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: cache_ref,
                });
            let blit_pipeline =
                build_blit_pipeline(&device, &blit_pl, &blit_shader, swapchain_format, cache_ref);
            let ui_overlay_pipeline = build_ui_overlay_pipeline(
                &device,
                &blit_pl,
                &blit_shader,
                swapchain_format,
                cache_ref,
            );
            (blit_shader, blit_mono_pipeline, blit_pipeline, ui_overlay_pipeline)
        });

        let h_chara = s.spawn(|| {
            let chara_shader = load_shader_module(
                &device,
                has_passthrough,
                "chara_camp",
                WGSL_CHARA_CAMP,
                wgpu::include_spirv_raw!(concat!(env!("OUT_DIR"), "/chara_camp.spv")),
            );
            let chara_camp_pipeline = build_chara_camp_pipeline(
                &device,
                &chara_pl,
                &chara_shader,
                &vertex_layout,
                swapchain_format,
                cache_ref,
            );
            (chara_shader, chara_camp_pipeline)
        });

        let h_olop = s.spawn(|| {
            let olop_shader = load_shader_module(
                &device,
                has_passthrough,
                "chara_olop",
                WGSL_CHARA_OLOP,
                wgpu::include_spirv_raw!(concat!(env!("OUT_DIR"), "/chara_olop.spv")),
            );
            let chara_olop_pipeline = build_chara_olop_pipeline(
                &device,
                &olop_pl,
                &olop_shader,
                &vertex_layout,
                swapchain_format,
                cache_ref,
            );
            (olop_shader, chara_olop_pipeline)
        });

        let mut static_vram_bytes: u64 = 0;

        let mut gpu_tex_views: HashMap<String, wgpu::TextureView> = HashMap::new();
        for (name, decoded) in &assets.textures {
            let (view, bytes) = upload_bc7_texture(&device, &queue, name, decoded);
            static_vram_bytes += bytes;
            gpu_tex_views.insert(name.clone(), view);
        }

        let (white_view, white_bytes) = upload_rgba_texture(
            &device,
            &queue,
            "white-1x1",
            1,
            1,
            &[255, 255, 255, 255],
            wgpu::TextureFormat::Rgba8UnormSrgb,
        );
        static_vram_bytes += white_bytes;

        let capture_rgba = [0x05, 0x16, 0x33, 0xff];
        let (capture_view, capture_vram_bytes) = upload_rgba_texture(
            &device,
            &queue,
            "freeze-capture",
            1,
            1,
            &capture_rgba,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        );

        let color_curve_view = gpu_tex_views
            .get("CA_UI_CampColorCurve.ktx2")
            .cloned()
            .unwrap_or_else(|| white_view.clone());
        let warp0_view = gpu_tex_views
            .get("T_UI_Field_Day_Wave_Warp_00.ktx2")
            .cloned()
            .unwrap_or_else(|| white_view.clone());
        let warp1_view = gpu_tex_views
            .get("T_UI_Field_Day_Wave_Warp_01.ktx2")
            .cloned()
            .unwrap_or_else(|| white_view.clone());
        let caustics_view = gpu_tex_views
            .get("T_UI_Camp_Caustics_00.ktx2")
            .cloned()
            .unwrap_or_else(|| white_view.clone());

        let mono_uniforms = default_mono_uniforms(INITIAL_WIDTH, INITIAL_HEIGHT, 512, 512);
        let mono_uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mono-uniforms"),
            contents: bytemuck::bytes_of(&mono_uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        static_vram_bytes += size_of::<MonoUniforms>() as u64;
        let mono_bg = create_mono_bg(
            &device,
            &mono_bgl,
            &mono_uniform_buf,
            &capture_view,
            &color_curve_view,
            &clamp_sampler,
        );

        let wave_uniforms = WaveUniforms {
            color: [0.0, 0.0, 0.0, 0.0],
            tint_color: [0.1, 0.1, 0.1, 0.12],
            u0: 0.05,
            v0: 0.05,
            u1: 0.0,
            v1: 0.0,
            scale_width: 1.0,
            scale_height: 1.0,
            wave_speed: 0.03,
            reflected_light_speed: 0.06,
            time: 0.0,
            _pad: [0.0; 3],
        };
        let wave_uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("wave-uniforms"),
            contents: bytemuck::bytes_of(&wave_uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        static_vram_bytes += size_of::<WaveUniforms>() as u64;
        let wave_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("wave-bg"),
            layout: &wave_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wave_uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&warp0_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&warp1_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&caustics_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("pc0051-vb"),
            contents: bytemuck::cast_slice(&assets.bundle.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("pc0051-ib"),
            contents: bytemuck::cast_slice(&assets.bundle.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        static_vram_bytes += (assets.bundle.vertices.len() * size_of::<SkinnedVertex>()) as u64;
        static_vram_bytes += (assets.bundle.indices.len() * size_of::<u32>()) as u64;

        let init_bones = vec![Mat4::IDENTITY.to_cols_array(); MAX_BONES];
        let bone_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("pc0051-bones"),
            contents: bytemuck::cast_slice(&init_bones),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        static_vram_bytes += (MAX_BONES * 64) as u64;

        let frame_uniforms = build_frame_uniforms(INITIAL_WIDTH, INITIAL_HEIGHT, &theme);
        let frame_uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("frame-uniforms"),
            contents: bytemuck::bytes_of(&frame_uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        static_vram_bytes += size_of::<FrameUniforms>() as u64;

        let mut mat_bind_groups: Vec<(MaterialKind, wgpu::BindGroup)> =
            Vec::with_capacity(assets.bundle.materials.len());
        for mat in &assets.bundle.materials {
            if mat.kind == MaterialKind::OlOpCamp {
                let u = OutlineUniforms {
                    line_color: mat.line_color,
                    line_width_near: mat.line_width_near,
                    line_width_far: mat.line_width_far,
                    outline_sign: 1.0,
                    _pad: [0.0; 2],
                };
                let buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(&mat.name),
                    contents: bytemuck::bytes_of(&u),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
                static_vram_bytes += size_of::<OutlineUniforms>() as u64;
                let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&mat.name),
                    layout: &olop_bgl,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buf.as_entire_binding(),
                    }],
                });
                mat_bind_groups.push((mat.kind, bg));
            } else {
                let tex_view = if mat.color_tex_name.is_empty() {
                    &white_view
                } else {
                    gpu_tex_views
                        .get(&mat.color_tex_name)
                        .unwrap_or(&white_view)
                };
                let u = MaterialUniforms {
                    light_color: mat.light_color,
                    mat_kind: mat.kind as u32,
                    shadow_color: mat.shadow_color,
                    has_color_tex: u32::from(!mat.color_tex_name.is_empty()),
                    fill_color: mat.fill_color,
                    toon_threshold: mat.toon_threshold,
                    shadow_desaturation: mat.shadow_desaturation,
                    paint_intensity: mat.paint_intensity,
                    _pad: [0.0; 2],
                };
                let buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(&mat.name),
                    contents: bytemuck::bytes_of(&u),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
                static_vram_bytes += size_of::<MaterialUniforms>() as u64;
                let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&mat.name),
                    layout: &mat_bgl,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: buf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(tex_view),
                        },
                    ],
                });
                mat_bind_groups.push((mat.kind, bg));
            }
        }

        let mut draw_submeshes = Vec::with_capacity(assets.bundle.submeshes.len());
        for sm in &assets.bundle.submeshes {
            let (kind, bg) = &mat_bind_groups[sm.material_index as usize];
            let submesh_bg = if *kind == MaterialKind::OlOpCamp {
                SubmeshBindGroup::Outline(bg.clone())
            } else {
                SubmeshBindGroup::Camp(bg.clone())
            };
            draw_submeshes.push(DrawSubmesh {
                material_kind: *kind,
                first_index: sm.first_index,
                index_count: sm.index_count,
                bind_group: submesh_bg,
            });
        }

        let targets = create_render_targets(&device, &blit_bgl, &sampler, INITIAL_WIDTH, INITIAL_HEIGHT);
        let frame_bg = create_frame_bg(
            &device,
            &frame_bgl,
            &frame_uniform_buf,
            &bone_buffer,
            &targets.rt_backdrop_view,
            &sampler,
        );

        let mono_wave = h_mono_wave.join().expect("mono/wave pipeline thread panicked");
        let blit = h_blit.join().expect("blit pipeline thread panicked");
        let chara = h_chara.join().expect("chara pipeline thread panicked");
        let olop = h_olop.join().expect("olop pipeline thread panicked");
        (
            mono_wave,
            blit,
            chara,
            olop,
            (
                color_curve_view,
                warp0_view,
                warp1_view,
                caustics_view,
                mono_uniform_buf,
                mono_bg,
                wave_uniform_buf,
                wave_bg,
                frame_uniform_buf,
                bone_buffer,
                frame_bg,
                vertex_buffer,
                index_buffer,
                draw_submeshes,
                capture_vram_bytes,
                static_vram_bytes,
                targets,
            ),
        )
    });

    if prev_cache_bytes.is_none() {
        if let Some(cache) = pipeline_cache.as_ref() {
            if let Some(new_data) = cache.get_data() {
                let tmp_path = cache_path.with_extension("bin.tmp");
                if fs::write(&tmp_path, &new_data).is_ok() {
                    let _ = fs::rename(&tmp_path, &cache_path);
                }
            }
        }
    }
    let pipelines_ms = t_pipe.elapsed().as_secs_f64() * 1000.0;

    Ok(PrebuiltGpu {
        instance,
        adapter,
        has_passthrough,
        device,
        queue,
        gpu_vendor_hex,
        adapter_name,
        resolved_quality_tier,
        sampler,
        clamp_sampler,
        pipeline_cache,
        mono_pipeline,
        mono_bgl,
        mono_uniform_buf,
        mono_bg,
        color_curve_view,
        wave_pipeline,
        wave_uniform_buf,
        wave_bg,
        warp0_view,
        warp1_view,
        caustics_view,
        blit_mono_pipeline,
        blit_pipeline,
        ui_overlay_pipeline,
        blit_shader,
        blit_pl,
        blit_bgl,
        chara_camp_pipeline,
        chara_olop_pipeline,
        chara_shader,
        chara_pl,
        olop_shader,
        olop_pl,
        vertex_layout,
        frame_uniform_buf,
        bone_buffer,
        frame_bgl,
        frame_bg,
        vertex_buffer,
        index_buffer,
        draw_submeshes,
        capture_vram_bytes,
        static_vram_bytes,
        targets,
        swapchain_format,
        theme,
        assets,
        timings: StartupTimings {
            vulkan_init_ms,
            assets_join_ms,
            pipelines_ms,
            surface_attach_ms: 0.0,
        },
    })
}

impl GpuRenderer {
    pub fn attach_surface(
        mut prebuilt: PrebuiltGpu,
        display_ptr: *mut c_void,
        surface_ptr: *mut c_void,
        width: u32,
        height: u32,
    ) -> Result<(Self, BakedAssets, StartupTimings), String> {
        let t_attach = Instant::now();
        let raw_display_handle = RawDisplayHandle::Wayland(WaylandDisplayHandle::new(
            NonNull::new(display_ptr).expect("Wayland display pointer is null"),
        ));
        let raw_window_handle = RawWindowHandle::Wayland(WaylandWindowHandle::new(
            NonNull::new(surface_ptr).expect("Wayland surface pointer is null"),
        ));

        // Safety: Wayland display and wl_surface outlive GpuRenderer (dropped before LayerSurface).
        let surface = unsafe {
            prebuilt
                .instance
                .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                    raw_display_handle: Some(raw_display_handle),
                    raw_window_handle,
                })
                .map_err(|e| format!("failed to create wgpu Wayland surface: {e}"))?
        };

        let caps = surface.get_capabilities(&prebuilt.adapter);
        if caps.formats.is_empty() {
            return Err("Selected Vulkan adapter does not support Wayland surface".to_string());
        }

        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| *f == wgpu::TextureFormat::Bgra8UnormSrgb)
            .or_else(|| caps.formats.iter().copied().find(|f| f.is_srgb()))
            .unwrap_or(caps.formats[0]);

        if format != prebuilt.swapchain_format {
            let cache = prebuilt.pipeline_cache.as_ref();
            prebuilt.blit_pipeline = build_blit_pipeline(
                &prebuilt.device,
                &prebuilt.blit_pl,
                &prebuilt.blit_shader,
                format,
                cache,
            );
            prebuilt.ui_overlay_pipeline = build_ui_overlay_pipeline(
                &prebuilt.device,
                &prebuilt.blit_pl,
                &prebuilt.blit_shader,
                format,
                cache,
            );
            prebuilt.chara_camp_pipeline = build_chara_camp_pipeline(
                &prebuilt.device,
                &prebuilt.chara_pl,
                &prebuilt.chara_shader,
                &prebuilt.vertex_layout,
                format,
                cache,
            );
            prebuilt.chara_olop_pipeline = build_chara_olop_pipeline(
                &prebuilt.device,
                &prebuilt.olop_pl,
                &prebuilt.olop_shader,
                &prebuilt.vertex_layout,
                format,
                cache,
            );
        }

        let w = width.max(1);
        let h = height.max(1);
        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: w,
            height: h,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: wgpu::SurfaceColorSpace::Srgb,
        };

        let mut targets = prebuilt.targets;
        let mut frame_bg = prebuilt.frame_bg;
        if w != INITIAL_WIDTH || h != INITIAL_HEIGHT {
            let frame_uniforms = build_frame_uniforms(w, h, &prebuilt.theme);
            prebuilt
                .queue
                .write_buffer(&prebuilt.frame_uniform_buf, 0, bytemuck::bytes_of(&frame_uniforms));
            let mono_uniforms = default_mono_uniforms(w, h, 512, 512);
            prebuilt
                .queue
                .write_buffer(&prebuilt.mono_uniform_buf, 0, bytemuck::bytes_of(&mono_uniforms));
            targets = create_render_targets(&prebuilt.device, &prebuilt.blit_bgl, &prebuilt.sampler, w, h);
            frame_bg = create_frame_bg(
                &prebuilt.device,
                &prebuilt.frame_bgl,
                &prebuilt.frame_uniform_buf,
                &prebuilt.bone_buffer,
                &targets.rt_backdrop_view,
                &prebuilt.sampler,
            );
        }

        prebuilt.timings.surface_attach_ms = t_attach.elapsed().as_secs_f64() * 1000.0;

        let renderer = Self {
            instance: prebuilt.instance,
            adapter: prebuilt.adapter,
            has_passthrough: prebuilt.has_passthrough,
            pipeline_cache: prebuilt.pipeline_cache,
            device: prebuilt.device,
            queue: prebuilt.queue,
            surface,
            surface_config,
            surface_configured: false,
            gpu_vendor_hex: prebuilt.gpu_vendor_hex,
            adapter_name: prebuilt.adapter_name,
            resolved_quality_tier: prebuilt.resolved_quality_tier,
            sampler: prebuilt.sampler,
            clamp_sampler: prebuilt.clamp_sampler,
            mono_pipeline: prebuilt.mono_pipeline,
            mono_bgl: prebuilt.mono_bgl,
            mono_uniform_buf: prebuilt.mono_uniform_buf,
            mono_bg: prebuilt.mono_bg,
            color_curve_view: prebuilt.color_curve_view,
            wave_pipeline: prebuilt.wave_pipeline,
            wave_uniform_buf: prebuilt.wave_uniform_buf,
            wave_bg: prebuilt.wave_bg,
            warp0_view: prebuilt.warp0_view,
            warp1_view: prebuilt.warp1_view,
            caustics_view: prebuilt.caustics_view,
            water_light: None,
            blit_mono_pipeline: prebuilt.blit_mono_pipeline,
            blit_pipeline: prebuilt.blit_pipeline,
            ui_overlay_pipeline: prebuilt.ui_overlay_pipeline,
            blit_bgl: prebuilt.blit_bgl,
            ui_overlay_tex: None,
            ui_overlay_bg: None,
            ui_vram_bytes: 0,
            chara_camp_pipeline: prebuilt.chara_camp_pipeline,
            chara_olop_pipeline: prebuilt.chara_olop_pipeline,
            frame_uniform_buf: prebuilt.frame_uniform_buf,
            bone_buffer: prebuilt.bone_buffer,
            frame_bgl: prebuilt.frame_bgl,
            frame_bg,
            vertex_buffer: prebuilt.vertex_buffer,
            index_buffer: prebuilt.index_buffer,
            draw_submeshes: prebuilt.draw_submeshes,
            capture_vram_bytes: prebuilt.capture_vram_bytes,
            static_vram_bytes: prebuilt.static_vram_bytes,
            targets,
            theme: prebuilt.theme,
        };
        Ok((renderer, prebuilt.assets, prebuilt.timings))
    }

    #[allow(dead_code)]
    pub fn set_quality_tier(&mut self, tier: QualityTier) {
        self.resolved_quality_tier = tier;
    }

    pub fn vram_mb(&self) -> f64 {
        let total =
            self.static_vram_bytes + self.capture_vram_bytes + self.ui_vram_bytes + self.targets.rt_vram_bytes;
        (total as f64) / (1024.0 * 1024.0)
    }

    pub fn upload_ui_overlay(&mut self, width: u32, height: u32, rgba: &[u8]) {
        let w = width.max(1);
        let h = height.max(1);
        if rgba.len() < (w as usize) * (h as usize) * 4 {
            return;
        }
        let need_alloc = match &self.ui_overlay_tex {
            Some((cur_w, cur_h, _)) => *cur_w != w || *cur_h != h,
            None => true,
        };
        if need_alloc {
            let tex = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("camp-ui-overlay"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("camp-ui-overlay-bg"),
                layout: &self.blit_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.clamp_sampler),
                    },
                ],
            });
            self.ui_vram_bytes = (w as u64) * (h as u64) * 4;
            self.ui_overlay_tex = Some((w, h, tex));
            self.ui_overlay_bg = Some(bg);
        }
        if let Some((_, _, ref tex)) = self.ui_overlay_tex {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &rgba[..(w as usize) * (h as usize) * 4],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    fn ensure_water_light_resources(&mut self, format: wgpu::TextureFormat) {
        if self.water_light.is_some() {
            return;
        }
        let shader = load_shader_module(
            &self.device,
            self.has_passthrough,
            "water_light",
            WGSL_WATER_LIGHT,
            wgpu::include_spirv_raw!(concat!(env!("OUT_DIR"), "/water_light.spv")),
        );
        let bgl = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("water-light-bgl"),
                entries: &[
                    bgl_uniform(0, wgpu::ShaderStages::FRAGMENT),
                    bgl_texture(1, wgpu::ShaderStages::FRAGMENT),
                    bgl_texture(2, wgpu::ShaderStages::FRAGMENT),
                    bgl_texture(3, wgpu::ShaderStages::FRAGMENT),
                    bgl_sampler(4, wgpu::ShaderStages::FRAGMENT),
                ],
            });
        let pl = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("water-light-pl"),
                bind_group_layouts: &[Some(&bgl)],
                immediate_size: 0,
            });
        let pipeline = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("water-light-pipeline"),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: self.pipeline_cache.as_ref(),
            });
        let init_u = WaterLightUniforms {
            deep_bg: self.theme.deep_bg,
            time: 0.0,
            grad_a: self.theme.grad_a,
            _pad0: 0.0,
            grad_b: self.theme.grad_b,
            _pad1: 0.0,
            water_light_a: [0.02, 0.45, 1.0],
            aspect: 16.0 / 9.0,
            water_light_b: [0.01, 0.11, 0.78],
            _pad2: 0.0,
        };
        let uniform_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("water-light-uniforms"),
                contents: bytemuck::bytes_of(&init_u),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let bg = self
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("water-light-bg"),
                layout: &bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform_buf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&self.warp0_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&self.warp1_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&self.caustics_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
        self.water_light = Some(WaterLightResources {
            pipeline,
            uniform_buf,
            bg,
        });
    }

    pub fn create_background_surface(
        &mut self,
        display_ptr: *mut c_void,
        surface_ptr: *mut c_void,
        width: u32,
        height: u32,
    ) -> Result<BackgroundGpuSurface, String> {
        let raw_display_handle = RawDisplayHandle::Wayland(WaylandDisplayHandle::new(
            NonNull::new(display_ptr).expect("Wayland display pointer is null"),
        ));
        let raw_window_handle = RawWindowHandle::Wayland(WaylandWindowHandle::new(
            NonNull::new(surface_ptr).expect("Wayland surface pointer is null"),
        ));
        // Safety: Wayland display and background wl_surface outlive BackgroundGpuSurface.
        let surface = unsafe {
            self.instance
                .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                    raw_display_handle: Some(raw_display_handle),
                    raw_window_handle,
                })
                .map_err(|e| format!("failed to create wgpu background surface: {e}"))?
        };
        let caps = surface.get_capabilities(&self.adapter);
        if caps.formats.is_empty() {
            return Err("background Wayland surface has no supported formats".to_string());
        }
        let format = if caps.formats.contains(&self.surface_config.format) {
            self.surface_config.format
        } else {
            caps.formats
                .iter()
                .copied()
                .find(|f| *f == wgpu::TextureFormat::Bgra8UnormSrgb)
                .or_else(|| caps.formats.iter().copied().find(|f| f.is_srgb()))
                .unwrap_or(caps.formats[0])
        };
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: wgpu::SurfaceColorSpace::Srgb,
        };
        surface.configure(&self.device, &config);
        self.ensure_water_light_resources(format);
        Ok(BackgroundGpuSurface { surface, config })
    }

    pub fn resize_background_surface(
        &self,
        bg: &mut BackgroundGpuSurface,
        width: u32,
        height: u32,
    ) {
        let w = width.max(1);
        let h = height.max(1);
        if bg.config.width == w && bg.config.height == h {
            return;
        }
        bg.config.width = w;
        bg.config.height = h;
        bg.surface.configure(&self.device, &bg.config);
    }

    pub fn render_background_frame(
        &mut self,
        bg: &mut BackgroundGpuSurface,
        time_sec: f32,
        water_a: [f32; 3],
        water_b: [f32; 3],
        present_callback: impl FnOnce(),
    ) -> Result<(), String> {
        let format = bg.config.format;
        self.ensure_water_light_resources(format);

        let aspect = (bg.config.width.max(1) as f32) / (bg.config.height.max(1) as f32);
        let wl = self
            .water_light
            .as_ref()
            .expect("water_light resources initialized");
        let u = WaterLightUniforms {
            deep_bg: self.theme.deep_bg,
            time: time_sec,
            grad_a: self.theme.grad_a,
            _pad0: 0.0,
            grad_b: self.theme.grad_b,
            _pad1: 0.0,
            water_light_a: water_a,
            aspect,
            water_light_b: water_b,
            _pad2: 0.0,
        };
        self.queue
            .write_buffer(&wl.uniform_buf, 0, bytemuck::bytes_of(&u));

        let tex = match bg.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex) => tex,
            wgpu::CurrentSurfaceTexture::Suboptimal(tex) => {
                bg.surface.configure(&self.device, &bg.config);
                tex
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                bg.surface.configure(&self.device, &bg.config);
                match bg.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(tex)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
                    other => return Err(format!("background surface recovery failed: {other:?}")),
                }
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            other => return Err(format!("unexpected background surface status: {other:?}")),
        };

        let view = tex
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("p3r-background-frame"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("water-light-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&wl.pipeline);
            pass.set_bind_group(0, &wl.bg, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit(Some(encoder.finish()));
        present_callback();
        self.queue.present(tex);
        Ok(())
    }

    pub fn upload_freeze_capture(&mut self, width: u32, height: u32, rgba: &[u8]) {
        let w = width.max(1);
        let h = height.max(1);
        let (capture_view, capture_bytes) = upload_rgba_texture(
            &self.device,
            &self.queue,
            "freeze-capture",
            w,
            h,
            rgba,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        );
        self.capture_vram_bytes = capture_bytes;

        let mono_uniforms =
            default_mono_uniforms(self.targets.width, self.targets.height, w, h);
        self.queue
            .write_buffer(&self.mono_uniform_buf, 0, bytemuck::bytes_of(&mono_uniforms));
        self.mono_bg = create_mono_bg(
            &self.device,
            &self.mono_bgl,
            &self.mono_uniform_buf,
            &capture_view,
            &self.color_curve_view,
            &self.clamp_sampler,
        );

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("bake-monochrome-once"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("camp-monochrome"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.rt_mono_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.mono_pipeline);
            pass.set_bind_group(0, &self.mono_bg, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit(Some(encoder.finish()));
    }

    fn ensure_surface_configured(&mut self) {
        if !self.surface_configured {
            self.surface.configure(&self.device, &self.surface_config);
            self.surface_configured = true;
        }
    }

    pub fn resize_and_recover(&mut self, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        self.surface_config.width = w;
        self.surface_config.height = h;
        self.surface.configure(&self.device, &self.surface_config);
        self.surface_configured = true;

        if self.targets.width != w || self.targets.height != h {
            self.targets = create_render_targets(&self.device, &self.blit_bgl, &self.sampler, w, h);
            self.frame_bg = create_frame_bg(
                &self.device,
                &self.frame_bgl,
                &self.frame_uniform_buf,
                &self.bone_buffer,
                &self.targets.rt_backdrop_view,
                &self.sampler,
            );

            // Re-run monochrome pass into resized rt_mono_view
            let mut encoder =
                self.device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("re-bake-mono"),
                    });
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("camp-monochrome-recover"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.targets.rt_mono_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&self.mono_pipeline);
                pass.set_bind_group(0, &self.mono_bg, &[]);
                pass.draw(0..3, 0..1);
            }
            self.queue.submit(Some(encoder.finish()));
        }

        let frame_uniforms = build_frame_uniforms(w, h, &self.theme);
        self.queue
            .write_buffer(&self.frame_uniform_buf, 0, bytemuck::bytes_of(&frame_uniforms));
    }

    pub fn render_frame(
        &mut self,
        animator: &SkeletonAnimator,
        time_sec: f32,
        present_callback: impl FnOnce(),
    ) -> Result<(), String> {
        let wave_uniforms = WaveUniforms {
            color: [0.0, 0.0, 0.0, 0.0],
            tint_color: [0.1, 0.1, 0.1, 0.12],
            u0: 0.05,
            v0: 0.05,
            u1: 0.0,
            v1: 0.0,
            scale_width: 1.0,
            scale_height: 1.0,
            wave_speed: 0.03,
            reflected_light_speed: 0.06,
            time: time_sec,
            _pad: [0.0; 3],
        };
        self.queue
            .write_buffer(&self.wave_uniform_buf, 0, bytemuck::bytes_of(&wave_uniforms));

        let bone_slice = &animator.skin_matrices[..animator.skin_matrices.len().min(MAX_BONES)];
        self.queue
            .write_buffer(&self.bone_buffer, 0, bytemuck::cast_slice(bone_slice));

        self.ensure_surface_configured();
        let surface_tex = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex) => tex,
            wgpu::CurrentSurfaceTexture::Suboptimal(tex) => {
                self.resize_and_recover(self.surface_config.width, self.surface_config.height);
                tex
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.resize_and_recover(self.surface_config.width, self.surface_config.height);
                match self.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(tex)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
                    other => return Err(format!("surface recovery failed: {other:?}")),
                }
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            other => return Err(format!("unexpected surface status: {other:?}")),
        };

        let swap_view = surface_tex
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("p3r-overlay-frame"),
            });

        // Pass 1: Composite rt_mono + animated camp_wave into rt_backdrop (for CaRtOp cutout sampling)
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("backdrop-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.rt_backdrop_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.blit_mono_pipeline);
            pass.set_bind_group(0, &self.targets.blit_mono_bg, &[]);
            pass.draw(0..3, 0..1);

            if self.resolved_quality_tier != QualityTier::Lite {
                pass.set_pipeline(&self.wave_pipeline);
                pass.set_bind_group(0, &self.wave_bg, &[]);
                pass.draw(0..3, 0..1);
            }
        }

        // Pass 2: Present backdrop + SK_PC0051 Camp meshes + OlOpCamp outlines to swapchain
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("overlay-main-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &swap_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.targets.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            pass.set_pipeline(&self.blit_pipeline);
            pass.set_bind_group(0, &self.targets.blit_backdrop_bg, &[]);
            pass.draw(0..3, 0..1);

            pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);

            pass.set_pipeline(&self.chara_camp_pipeline);
            pass.set_bind_group(0, &self.frame_bg, &[]);
            for sm in &self.draw_submeshes {
                if sm.material_kind != MaterialKind::OlOpCamp {
                    if let SubmeshBindGroup::Camp(bg) = &sm.bind_group {
                        pass.set_bind_group(1, bg, &[]);
                        pass.draw_indexed(sm.first_index..sm.first_index + sm.index_count, 0, 0..1);
                    }
                }
            }

            pass.set_pipeline(&self.chara_olop_pipeline);
            pass.set_bind_group(0, &self.frame_bg, &[]);
            for sm in &self.draw_submeshes {
                if sm.material_kind == MaterialKind::OlOpCamp {
                    if let SubmeshBindGroup::Outline(bg) = &sm.bind_group {
                        pass.set_bind_group(1, bg, &[]);
                        pass.draw_indexed(sm.first_index..sm.first_index + sm.index_count, 0, 0..1);
                    }
                }
            }

            if let Some(ui_bg) = &self.ui_overlay_bg {
                pass.set_pipeline(&self.ui_overlay_pipeline);
                pass.set_bind_group(0, ui_bg, &[]);
                pass.draw(0..3, 0..1);
            }
        }

        self.queue.submit(Some(encoder.finish()));
        present_callback();
        self.queue.present(surface_tex);
        Ok(())
    }

    pub fn render_to_ppm(
        &mut self,
        animator: &SkeletonAnimator,
        time_sec: f32,
        out_path: &Path,
    ) -> Result<(), String> {
        let w = self.targets.width;
        let h = self.targets.height;
        let offscreen = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ppm-dump-tex"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.surface_config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let off_view = offscreen.create_view(&wgpu::TextureViewDescriptor::default());

        let wave_uniforms = WaveUniforms {
            color: [0.0, 0.0, 0.0, 0.0],
            tint_color: [0.1, 0.1, 0.1, 0.12],
            u0: 0.05,
            v0: 0.05,
            u1: 0.0,
            v1: 0.0,
            scale_width: 1.0,
            scale_height: 1.0,
            wave_speed: 0.03,
            reflected_light_speed: 0.06,
            time: time_sec,
            _pad: [0.0; 3],
        };
        self.queue
            .write_buffer(&self.wave_uniform_buf, 0, bytemuck::bytes_of(&wave_uniforms));
        let bone_slice = &animator.skin_matrices[..animator.skin_matrices.len().min(MAX_BONES)];
        self.queue
            .write_buffer(&self.bone_buffer, 0, bytemuck::cast_slice(bone_slice));

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ppm-dump-encoder"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ppm-backdrop-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.rt_backdrop_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.blit_mono_pipeline);
            pass.set_bind_group(0, &self.targets.blit_mono_bg, &[]);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.wave_pipeline);
            pass.set_bind_group(0, &self.wave_bg, &[]);
            pass.draw(0..3, 0..1);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ppm-main-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &off_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.targets.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.blit_pipeline);
            pass.set_bind_group(0, &self.targets.blit_backdrop_bg, &[]);
            pass.draw(0..3, 0..1);
            pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
            pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            pass.set_pipeline(&self.chara_camp_pipeline);
            pass.set_bind_group(0, &self.frame_bg, &[]);
            for sm in &self.draw_submeshes {
                if sm.material_kind != MaterialKind::OlOpCamp {
                    if let SubmeshBindGroup::Camp(bg) = &sm.bind_group {
                        pass.set_bind_group(1, bg, &[]);
                        pass.draw_indexed(sm.first_index..sm.first_index + sm.index_count, 0, 0..1);
                    }
                }
            }
            pass.set_pipeline(&self.chara_olop_pipeline);
            pass.set_bind_group(0, &self.frame_bg, &[]);
            for sm in &self.draw_submeshes {
                if sm.material_kind == MaterialKind::OlOpCamp {
                    if let SubmeshBindGroup::Outline(bg) = &sm.bind_group {
                        pass.set_bind_group(1, bg, &[]);
                        pass.draw_indexed(sm.first_index..sm.first_index + sm.index_count, 0, 0..1);
                    }
                }
            }
            if let Some(ui_bg) = &self.ui_overlay_bg {
                pass.set_pipeline(&self.ui_overlay_pipeline);
                pass.set_bind_group(0, ui_bg, &[]);
                pass.draw(0..3, 0..1);
            }
        }

        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let unpadded_bpr = w * 4;
        let padded_bpr = unpadded_bpr.div_ceil(align) * align;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ppm-readback"),
            size: (padded_bpr as u64) * (h as u64),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &offscreen,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bpr),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));

        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());

        let mapped = slice
            .get_mapped_range()
            .map_err(|e| format!("failed to map readback buffer: {e}"))?;
        let is_bgra = matches!(
            self.surface_config.format,
            wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Bgra8Unorm
        );
        let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
        ppm.reserve((w as usize) * (h as usize) * 3);
        for y in 0..h as usize {
            let row = &mapped[y * (padded_bpr as usize)..y * (padded_bpr as usize) + (w as usize) * 4];
            for px in row.chunks_exact(4) {
                if is_bgra {
                    ppm.push(px[2]);
                    ppm.push(px[1]);
                    ppm.push(px[0]);
                } else {
                    ppm.push(px[0]);
                    ppm.push(px[1]);
                    ppm.push(px[2]);
                }
            }
        }
        drop(mapped);
        readback.unmap();
        if let Some(parent) = out_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(out_path, ppm).map_err(|e| format!("failed to write PPM: {e}"))?;
        Ok(())
    }
}

fn perspective_rh_zo(fov_y_rad: f32, aspect: f32, z_near: f32, z_far: f32) -> Mat4 {
    let f = 1.0 / (0.5 * fov_y_rad).tan();
    let a = z_far / (z_near - z_far);
    let b = (z_far * z_near) / (z_near - z_far);
    Mat4::from_cols(
        Vec4::new(f / aspect, 0.0, 0.0, 0.0),
        Vec4::new(0.0, f, 0.0, 0.0),
        Vec4::new(0.0, 0.0, a, -1.0),
        Vec4::new(0.0, 0.0, b, 0.0),
    )
}

const LOCKED_CAMP_VFOV_DEG: f32 = 21.52;

fn build_frame_uniforms(width: u32, height: u32, theme: &ShellThemeColors) -> FrameUniforms {
    let aspect = (width.max(1) as f32) / (height.max(1) as f32);
    let vfov = LOCKED_CAMP_VFOV_DEG.to_radians();
    let proj = perspective_rh_zo(vfov, aspect, 0.05, 50.0);
    let view = Mat4::IDENTITY;
    let light_dir = Vec3::new(0.019, 0.8, 1.2).normalize();

    FrameUniforms {
        view_proj: (proj * view).to_cols_array_2d(),
        view: view.to_cols_array_2d(),
        viewport_size: [width as f32, height as f32],
        grad_off: 0.0,
        cel_step_edge: 0.015,
        light_dir: light_dir.to_array(),
        paint_blend: 0.18,
        grad_color_a: theme.grad_a,
        _pad0: 0.0,
        grad_color_b: theme.grad_b,
        _pad1: 0.0,
        env_fill_color: theme.env_fill,
        _pad2: 0.0,
        sphere_color: [1.0, 1.0, 1.0, 0.0],
        sphere_pos: [0.304878, 0.265854],
        sphere_radius: 628.7254,
        sphere_hardness: 0.157822,
    }
}

fn create_render_targets(
    device: &wgpu::Device,
    blit_bgl: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    width: u32,
    height: u32,
) -> RenderTargets {
    let mono_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rt-mono"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let rt_mono_view = mono_tex.create_view(&wgpu::TextureViewDescriptor::default());

    let backdrop_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rt-backdrop"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let rt_backdrop_view = backdrop_tex.create_view(&wgpu::TextureViewDescriptor::default());

    let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("depth-32f"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let depth_view = depth_tex.create_view(&wgpu::TextureViewDescriptor::default());

    let blit_mono_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("blit-mono-bg"),
        layout: blit_bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&rt_mono_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
    let blit_backdrop_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("blit-backdrop-bg"),
        layout: blit_bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&rt_backdrop_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });

    // rt_mono (4B) + rt_backdrop (4B) + depth32f (4B) + ~2 swapchain images (8B) = 20 bytes/px
    let rt_vram_bytes = (width as u64) * (height as u64) * 20;

    RenderTargets {
        width,
        height,
        rt_mono_view,
        rt_backdrop_view,
        depth_view,
        blit_mono_bg,
        blit_backdrop_bg,
        rt_vram_bytes,
    }
}

fn create_mono_bg(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform_buf: &wgpu::Buffer,
    capture_view: &wgpu::TextureView,
    curve_view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("mono-bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(capture_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(curve_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn create_frame_bg(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    frame_buf: &wgpu::Buffer,
    bone_buf: &wgpu::Buffer,
    backdrop_view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("frame-bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: frame_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: bone_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(backdrop_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn upload_bc7_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    decoded: &DecodedKtx2,
) -> (wgpu::TextureView, u64) {
    let blocks_w = decoded.width.div_ceil(4);
    let blocks_h = decoded.height.div_ceil(4);
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: blocks_w * 4,
            height: blocks_h * 4,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: decoded.format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &decoded.level0,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(blocks_w * 16),
            rows_per_image: Some(blocks_h),
        },
        wgpu::Extent3d {
            width: blocks_w * 4,
            height: blocks_h * 4,
            depth_or_array_layers: 1,
        },
    );
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    (view, decoded.level0.len() as u64)
}

fn upload_rgba_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    width: u32,
    height: u32,
    rgba: &[u8],
    format: wgpu::TextureFormat,
) -> (wgpu::TextureView, u64) {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    (view, (width as u64) * (height as u64) * 4)
}

fn load_shader_module(
    device: &wgpu::Device,
    has_passthrough: bool,
    name: &str,
    wgsl_src: &str,
    mut spv_desc: wgpu::ShaderModuleDescriptorPassthrough<'static>,
) -> wgpu::ShaderModule {
    if has_passthrough {
        spv_desc.entry_points = std::borrow::Cow::Borrowed(&[
            wgpu::PassthroughShaderEntryPoint {
                name: std::borrow::Cow::Borrowed("vs_main"),
                workgroup_size: (0, 0, 0),
            },
            wgpu::PassthroughShaderEntryPoint {
                name: std::borrow::Cow::Borrowed("fs_main"),
                workgroup_size: (0, 0, 0),
            },
        ]);
        // Safety: precompiled from validated WGSL by build.rs with matching Vulkan layout/semantics.
        unsafe { device.create_shader_module_passthrough(spv_desc) }
    } else {
        create_trusted_shader(device, name, wgsl_src)
    }
}

fn create_trusted_shader(device: &wgpu::Device, label: &str, source: &str) -> wgpu::ShaderModule {
    // Safety: all WGSL shader sources are verified strictly in gpu::tests::all_wgsl_shaders_parse_and_validate.
    unsafe {
        device.create_shader_module_trusted(
            wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            },
            wgpu::ShaderRuntimeChecks::unchecked(),
        )
    }
}

fn default_mono_uniforms(width: u32, height: u32, tex_w: u32, tex_h: u32) -> MonoUniforms {
    MonoUniforms {
        resolution: [width as f32, height as f32],
        a_threshold: 0.4,
        b_threshold: 0.14,
        c_threshold: 0.176,
        d_threshold: 0.026,
        e_threshold: 0.36,
        contrast: 0.0,
        line_width: 0.5,
        alpha: 1.0,
        param: CAMP_COLOR_CURVE_ROW0_V,
        input_scale: 0.36,
        tex_size: [tex_w as f32, tex_h as f32],
        _pad: [0.0; 2],
    }
}

fn build_blit_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    cache: Option<&wgpu::PipelineCache>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("blit-pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache,
    })
}

fn build_ui_overlay_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    cache: Option<&wgpu::PipelineCache>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ui-overlay-pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache,
    })
}

fn build_chara_camp_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    vertex_layout: &wgpu::VertexBufferLayout<'static>,
    format: wgpu::TextureFormat,
    cache: Option<&wgpu::PipelineCache>,
) -> wgpu::RenderPipeline {
    let vertex_buffers = [Some(vertex_layout.clone())];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("chara-camp-pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &vertex_buffers,
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache,
    })
}

fn build_chara_olop_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    vertex_layout: &wgpu::VertexBufferLayout<'static>,
    format: wgpu::TextureFormat,
    cache: Option<&wgpu::PipelineCache>,
) -> wgpu::RenderPipeline {
    let vertex_buffers = [Some(vertex_layout.clone())];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("chara-olop-pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &vertex_buffers,
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: Some(wgpu::Face::Front), // BackSide extrusion per ADR-0008
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache,
    })
}

fn bgl_uniform(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn bgl_texture(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn bgl_sampler(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::naga;

    #[test]
    fn all_wgsl_shaders_parse_and_validate() {
        let shaders = [
            ("camp_monochrome.wgsl", WGSL_CAMP_MONOCHROME),
            ("camp_wave.wgsl", WGSL_CAMP_WAVE),
            ("blit_backdrop.wgsl", WGSL_BLIT_BACKDROP),
            ("chara_camp.wgsl", WGSL_CHARA_CAMP),
            ("chara_olop.wgsl", WGSL_CHARA_OLOP),
            ("water_light.wgsl", WGSL_WATER_LIGHT),
        ];
        let mut validator = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        );
        for (name, src) in shaders {
            let module = naga::front::wgsl::parse_str(src)
                .unwrap_or_else(|e| panic!("WGSL parse failed in {name}: {e:?}"));
            validator
                .validate(&module)
                .unwrap_or_else(|e| panic!("WGSL validation failed in {name}: {e:?}"));
        }
    }

    #[test]
    fn selects_adapter_across_all_gpu_topologies() {
        let hybrid_intel_nv = vec![
            (wgpu::DeviceType::DiscreteGpu, 0x10de),
            (wgpu::DeviceType::IntegratedGpu, 0x8086),
        ];
        assert_eq!(select_adapter_index(&hybrid_intel_nv, GpuPolicy::Auto), Some(1));
        assert_eq!(select_adapter_index(&hybrid_intel_nv, GpuPolicy::StrictIgpu), Some(1));
        assert_eq!(select_adapter_index(&hybrid_intel_nv, GpuPolicy::PreferDiscrete), Some(0));

        let hybrid_amd_nv = vec![
            (wgpu::DeviceType::DiscreteGpu, 0x10de),
            (wgpu::DeviceType::IntegratedGpu, 0x1002),
        ];
        assert_eq!(select_adapter_index(&hybrid_amd_nv, GpuPolicy::Auto), Some(1));

        let nvidia_only = vec![(wgpu::DeviceType::DiscreteGpu, 0x10de)];
        assert_eq!(select_adapter_index(&nvidia_only, GpuPolicy::Auto), Some(0));
        assert_eq!(select_adapter_index(&nvidia_only, GpuPolicy::StrictIgpu), None);

        let amd_dgpu_only = vec![(wgpu::DeviceType::DiscreteGpu, 0x1002)];
        assert_eq!(select_adapter_index(&amd_dgpu_only, GpuPolicy::Auto), Some(0));
    }

    #[test]
    fn locks_camp_vfov_across_square_and_ultrawide_viewports() {
        let theme = ShellThemeColors::default();
        let wide = build_frame_uniforms(1920, 1080, &theme);
        let portrait = build_frame_uniforms(1280, 1376, &theme);
        // Column 1 row 1 of projection matrix is f = 1 / tan(vfov / 2), independent of viewport aspect.
        assert!((wide.view_proj[1][1] - portrait.view_proj[1][1]).abs() < 1e-5);
        let expected_f = 1.0 / (0.5 * LOCKED_CAMP_VFOV_DEG.to_radians()).tan();
        assert!((wide.view_proj[1][1] - expected_f).abs() < 1e-4);
    }
}
