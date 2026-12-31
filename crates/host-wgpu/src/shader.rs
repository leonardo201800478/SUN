//! Single-pass WGSL post-processing shaders (CRT/LCD) with optional HDR brightness compensation.
//!
//! Runs 100% on the GPU in a single fullscreen-triangle render pass with zero CPU pixel work
//! and zero per-frame allocations. Never modifies emulated time, VDP state, or CHRONOS.

/// Built-in single-pass GPU shader presets inspired by Gearsystem CRT/LCD presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShaderPreset {
    #[default]
    None,
    CrtScanlines,
    CrtAperture,
    CrtShadowMask,
    LcdGrid,
}

impl ShaderPreset {
    pub const fn as_id(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::CrtScanlines => "crt_scanlines",
            Self::CrtAperture => "crt_aperture",
            Self::CrtShadowMask => "crt_shadow_mask",
            Self::LcdGrid => "lcd_grid",
        }
    }

    pub fn from_id(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "crt_scanlines" | "scanlines" => Self::CrtScanlines,
            "crt_aperture" | "aperture" | "trinitron" => Self::CrtAperture,
            "crt_shadow_mask" | "shadow_mask" | "crt" => Self::CrtShadowMask,
            "lcd_grid" | "lcd" => Self::LcdGrid,
            _ => Self::None,
        }
    }

    pub const fn mode_index(self) -> u32 {
        match self {
            Self::None => 0,
            Self::CrtScanlines => 1,
            Self::CrtAperture => 2,
            Self::CrtShadowMask => 3,
            Self::LcdGrid => 4,
        }
    }
}

/// Live shader presentation configuration (purely host-side GPU presentation).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShaderConfig {
    pub preset: ShaderPreset,
    /// Compensates scanline/mask luminance loss on HDR / QLED / Mini-LED displays.
    pub hdr_boost: bool,
    /// Brightness gain percentage (`100..=160`) applied when `hdr_boost` is enabled.
    pub hdr_gain_percent: u8,
    /// Scanline / mask strength percentage (`10..=100`).
    pub intensity_percent: u8,
}

impl Default for ShaderConfig {
    fn default() -> Self {
        Self {
            preset: ShaderPreset::None,
            hdr_boost: false,
            hdr_gain_percent: 125,
            intensity_percent: 45,
        }
    }
}

impl ShaderConfig {
    pub fn normalized(self) -> Self {
        Self {
            preset: self.preset,
            hdr_boost: self.hdr_boost,
            hdr_gain_percent: self.hdr_gain_percent.clamp(100, 160),
            intensity_percent: self.intensity_percent.clamp(10, 100),
        }
    }

    pub const fn is_active(self) -> bool {
        !matches!(self.preset, ShaderPreset::None)
    }

    fn to_uniform_bytes(self, src_w: u32, src_h: u32, dst_w: u32, dst_h: u32) -> [u8; 32] {
        let cfg = self.normalized();
        let gain: f32 = if cfg.hdr_boost {
            f32::from(cfg.hdr_gain_percent) / 100.0
        } else {
            1.0
        };
        let intensity: f32 = f32::from(cfg.intensity_percent) / 100.0;
        let mode: f32 = cfg.preset.mode_index() as f32;
        let vals: [f32; 8] = [
            src_w as f32,
            src_h as f32,
            dst_w as f32,
            dst_h as f32,
            mode,
            intensity,
            gain,
            if cfg.hdr_boost { 1.0 } else { 0.0 },
        ];
        let mut out = [0u8; 32];
        for (idx, v) in vals.into_iter().enumerate() {
            out[idx * 4..(idx + 1) * 4].copy_from_slice(&v.to_le_bytes());
        }
        out
    }
}

const POST_SCALE_FACTOR: u32 = 4;

const WGSL_SHADER: &str = r#"
struct Params {
    src_size: vec2<f32>,
    dst_size: vec2<f32>,
    mode: f32,
    intensity: f32,
    hdr_gain: f32,
    hdr_enabled: f32,
};

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_sampler: sampler;
@group(0) @binding(2) var<uniform> params: Params;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var out: VsOut;
    let x = f32(i32(vid & 1u) * 4 - 1);
    let y = f32(i32(vid >> 1u) * 4 - 1);
    out.pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return out;
}

// Sharp-bilinear horizontal / vertical sampling to avoid shimmer while keeping crisp pixel edges.
fn sample_sharp_crt(uv: vec2<f32>) -> vec3<f32> {
    let texel = uv * params.src_size;
    let cell = floor(texel);
    let f = fract(texel);
    // Slight horizontal softness mimicking CRT electron beam, crisp vertical transition
    let fx = smoothstep(0.18, 0.82, f.x);
    let fy = smoothstep(0.35, 0.65, f.y);
    let sample_uv = (cell + vec2<f32>(fx, fy) + 0.5) / params.src_size;
    let center = textureSample(src_tex, src_sampler, clamp(sample_uv, vec2<f32>(0.0), vec2<f32>(1.0))).rgb;
    return center;
}

fn sample_nearest(uv: vec2<f32>) -> vec3<f32> {
    let texel = (floor(uv * params.src_size) + 0.5) / params.src_size;
    return textureSample(src_tex, src_sampler, clamp(texel, vec2<f32>(0.0), vec2<f32>(1.0))).rgb;
}

// Soft highlight shoulder so HDR brightness compensation preserves color saturation without harsh clipping.
fn apply_hdr_compensation(rgb: vec3<f32>, gain: f32, enabled: f32) -> vec3<f32> {
    if (enabled < 0.5) {
        return clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    let linear = pow(max(rgb, vec3<f32>(0.0)), vec3<f32>(2.2));
    let boosted = linear * gain;
    // Gentle shoulder above 0.85 to preserve bright detail
    let shoulder = boosted / (1.0 + max(boosted - 0.85, vec3<f32>(0.0)) * 0.45);
    return clamp(pow(max(shoulder, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let mode = i32(params.mode + 0.5);
    let intensity = params.intensity;
    let uv = in.uv;
    let dst_px = uv * params.dst_size;

    if (mode == 1) {
        // Mode 1: CRT Scanlines (clean Gearsystem-inspired horizontal scanlines + subtle bloom)
        let col = sample_sharp_crt(uv);
        let scan_pos = fract(uv.y * params.src_size.y);
        let scan_wave = sin(scan_pos * 3.14159265);
        // Brighter pixels bleed slightly into scanline gaps (beam bloom)
        let luma = dot(col, vec3<f32>(0.299, 0.587, 0.114));
        let effective_dark = intensity * (0.85 - 0.30 * luma);
        let scan_mask = mix(1.0 - effective_dark, 1.0 + 0.08 * intensity, pow(scan_wave, 0.65));
        let out_col = apply_hdr_compensation(col * scan_mask, params.hdr_gain, params.hdr_enabled);
        return vec4<f32>(out_col, 1.0);
    }

    if (mode == 2) {
        // Mode 2: CRT Aperture Grille (Trinitron vertical RGB phosphor stripes + scanlines)
        let col = sample_sharp_crt(uv);
        let scan_pos = fract(uv.y * params.src_size.y);
        let scan_wave = sin(scan_pos * 3.14159265);
        let luma = dot(col, vec3<f32>(0.299, 0.587, 0.114));
        let scan_mask = mix(1.0 - intensity * (0.78 - 0.25 * luma), 1.06, pow(scan_wave, 0.7));

        let triad = u32(floor(dst_px.x)) % 3u;
        let grille_strength = intensity * 0.42;
        var grille = vec3<f32>(1.0 - grille_strength);
        if (triad == 0u) {
            grille.r = 1.0 + grille_strength * 0.45;
        } else if (triad == 1u) {
            grille.g = 1.0 + grille_strength * 0.45;
        } else {
            grille.b = 1.0 + grille_strength * 0.45;
        }
        let out_col = apply_hdr_compensation(col * scan_mask * grille, params.hdr_gain, params.hdr_enabled);
        return vec4<f32>(out_col, 1.0);
    }

    if (mode == 3) {
        // Mode 3: CRT Shadow Mask (staggered phosphor dots + scanlines + subtle vignette)
        let col = sample_sharp_crt(uv);
        let scan_pos = fract(uv.y * params.src_size.y);
        let scan_wave = sin(scan_pos * 3.14159265);
        let luma = dot(col, vec3<f32>(0.299, 0.587, 0.114));
        let scan_mask = mix(1.0 - intensity * (0.72 - 0.22 * luma), 1.05, pow(scan_wave, 0.75));

        let row_stagger = (u32(floor(dst_px.y / 2.0)) & 1u) * 2u;
        let dot_phase = (u32(floor(dst_px.x)) + row_stagger) % 4u;
        let mask_strength = intensity * 0.35;
        var mask = vec3<f32>(1.0 - mask_strength);
        if (dot_phase == 0u) {
            mask.r = 1.0 + mask_strength * 0.4;
        } else if (dot_phase == 1u) {
            mask.g = 1.0 + mask_strength * 0.4;
        } else if (dot_phase == 2u) {
            mask.b = 1.0 + mask_strength * 0.4;
        } else {
            mask = vec3<f32>(1.0 - mask_strength * 0.65);
        }

        // Subtle CRT corner vignette
        let centered = uv * 2.0 - 1.0;
        let vig = clamp(1.0 - dot(centered, centered) * 0.08 * intensity, 0.75, 1.0);
        let out_col = apply_hdr_compensation(col * scan_mask * mask * vig, params.hdr_gain, params.hdr_enabled);
        return vec4<f32>(out_col, 1.0);
    }

    if (mode == 4) {
        // Mode 4: LCD Grid (crisp pixel boundaries)
        let col = sample_nearest(uv);
        let sub = fract(uv * params.src_size);
        let edge_x = smoothstep(0.0, 0.12, sub.x) * smoothstep(0.0, 0.12, 1.0 - sub.x);
        let edge_y = smoothstep(0.0, 0.12, sub.y) * smoothstep(0.0, 0.12, 1.0 - sub.y);
        let grid = mix(1.0 - intensity * 0.48, 1.0, edge_x * edge_y);
        let out_col = apply_hdr_compensation(col * grid, params.hdr_gain, params.hdr_enabled);
        return vec4<f32>(out_col, 1.0);
    }

    let col = sample_nearest(uv);
    return vec4<f32>(col, 1.0);
}
"#;

pub(crate) struct PostShaderPipeline {
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform_buffer: wgpu::Buffer,
    bind_group: Option<wgpu::BindGroup>,
    output_texture: Option<wgpu::Texture>,
    output_view: Option<wgpu::TextureView>,
    src_extent: (u32, u32),
    dst_extent: (u32, u32),
}

impl PostShaderPipeline {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("SUN single-pass CRT/LCD WGSL shader"),
            source: wgpu::ShaderSource::Wgsl(WGSL_SHADER.into()),
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("SUN shader bind group layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("SUN shader pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("SUN single-pass CRT/LCD pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("SUN shader linear sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("SUN shader uniform buffer"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            bind_group_layout,
            sampler,
            uniform_buffer,
            bind_group: None,
            output_texture: None,
            output_view: None,
            src_extent: (0, 0),
            dst_extent: (0, 0),
        }
    }

    pub(crate) fn output_texture(&self) -> Option<&wgpu::Texture> {
        self.output_texture.as_ref()
    }

    pub(crate) fn output_extent(&self) -> (u32, u32) {
        self.dst_extent
    }

    pub(crate) fn invalidate_bind_group(&mut self) {
        self.bind_group = None;
    }

    pub(crate) fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        src_texture: &wgpu::Texture,
        src_extent: (u32, u32),
        config: ShaderConfig,
    ) {
        let dst_w = src_extent.0.saturating_mul(POST_SCALE_FACTOR);
        let dst_h = src_extent.1.saturating_mul(POST_SCALE_FACTOR);
        if self.src_extent != src_extent || self.output_texture.is_none() {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("SUN shader output RGBA8 texture"),
                size: wgpu::Extent3d {
                    width: dst_w,
                    height: dst_h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            self.output_texture = Some(tex);
            self.output_view = Some(view);
            self.src_extent = src_extent;
            self.dst_extent = (dst_w, dst_h);
            self.bind_group = None;
        }
        if self.bind_group.is_none() {
            let src_view = src_texture.create_view(&wgpu::TextureViewDescriptor::default());
            self.bind_group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("SUN shader bind group"),
                layout: &self.bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&src_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: self.uniform_buffer.as_entire_binding(),
                    },
                ],
            }));
        }

        let uniform_bytes = config.to_uniform_bytes(src_extent.0, src_extent.1, dst_w, dst_h);
        queue.write_buffer(&self.uniform_buffer, 0, &uniform_bytes);

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("SUN single-pass shader encoder"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("SUN single-pass CRT/LCD pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: self
                        .output_view
                        .as_ref()
                        .expect("shader output view allocated above"),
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
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(
                0,
                self.bind_group
                    .as_ref()
                    .expect("shader bind group created above"),
                &[],
            );
            pass.draw(0..3, 0..1);
        }
        queue.submit(Some(encoder.finish()));
    }
}
