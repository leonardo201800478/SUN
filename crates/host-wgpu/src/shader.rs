//! 2-pass GPU WGSL post-processing shaders: authentic NTSC Composite (YIQ) +
//! CRT Consumer, CRT Lottes, CRT Guest (Sonkun-inspired), and LCD Grid v2,
//! with optional CRT barrel curvature and HDR luminance compensation.
//!
//! Runs 100% on the GPU with zero CPU pixel work and zero per-frame allocations.
//! Never modifies emulated time, VDP state, or CHRONOS.

/// Built-in GPU shader presets modeled after Gearsystem / RetroArch CRT + NTSC shaders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShaderPreset {
    #[default]
    None,
    NtscComposite,
    CrtConsumer,
    CrtLottes,
    CrtGuest,
    LcdGrid,
}

impl ShaderPreset {
    pub const fn as_id(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::NtscComposite => "ntsc_composite",
            Self::CrtConsumer => "crt_consumer",
            Self::CrtLottes => "crt_lottes",
            Self::CrtGuest => "crt_guest",
            Self::LcdGrid => "lcd_grid",
        }
    }

    pub fn from_id(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "ntsc_composite" | "ntsc" => Self::NtscComposite,
            "crt_consumer" | "crt_scanlines" | "consumer" | "scanlines" => Self::CrtConsumer,
            "crt_lottes" | "crt_shadow_mask" | "lottes" | "shadow_mask" => Self::CrtLottes,
            "crt_guest" | "crt_aperture" | "guest" | "trinitron" => Self::CrtGuest,
            "lcd_grid" | "lcd" => Self::LcdGrid,
            _ => Self::None,
        }
    }

    pub const fn mode_index(self) -> u32 {
        match self {
            Self::None => 0,
            Self::CrtConsumer => 1,
            Self::CrtLottes => 2,
            Self::CrtGuest => 3,
            Self::LcdGrid => 4,
            Self::NtscComposite => 5,
        }
    }
}

/// Live GPU shader presentation configuration (purely host-side presentation).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShaderConfig {
    pub preset: ShaderPreset,
    /// Enables Pass 1 YIQ NTSC Composite modulation/demodulation (dithering blend, chroma bleed, warmth).
    pub ntsc_filter: bool,
    /// Enables subtle CRT tube barrel curvature + rounded bezel vignette on CRT presets.
    pub curvature: bool,
    /// Compensates scanline/mask luminance loss on HDR / QLED / Mini-LED displays.
    pub hdr_boost: bool,
    /// Brightness gain percentage (`100..=160`) applied when `hdr_boost` is enabled.
    pub hdr_gain_percent: u8,
    /// Scanline / phosphor mask strength percentage (`10..=100`).
    pub intensity_percent: u8,
}

impl Default for ShaderConfig {
    fn default() -> Self {
        Self {
            preset: ShaderPreset::None,
            ntsc_filter: true,
            curvature: true,
            hdr_boost: false,
            hdr_gain_percent: 130,
            intensity_percent: 65,
        }
    }
}

impl ShaderConfig {
    pub fn normalized(self) -> Self {
        Self {
            preset: self.preset,
            ntsc_filter: self.ntsc_filter,
            curvature: self.curvature,
            hdr_boost: self.hdr_boost,
            hdr_gain_percent: self.hdr_gain_percent.clamp(100, 160),
            intensity_percent: self.intensity_percent.clamp(10, 100),
        }
    }

    pub const fn is_active(self) -> bool {
        !matches!(self.preset, ShaderPreset::None)
    }

    const fn uses_ntsc_pass(self) -> bool {
        matches!(self.preset, ShaderPreset::NtscComposite)
            || (self.ntsc_filter
                && matches!(
                    self.preset,
                    ShaderPreset::CrtConsumer | ShaderPreset::CrtLottes | ShaderPreset::CrtGuest
                ))
    }

    fn to_uniform_bytes(
        self,
        src_w: u32,
        src_h: u32,
        dst_w: u32,
        dst_h: u32,
        frame_counter: u32,
    ) -> [u8; 48] {
        let cfg = self.normalized();
        let gain: f32 = if cfg.hdr_boost {
            f32::from(cfg.hdr_gain_percent) / 100.0
        } else {
            1.0
        };
        let intensity: f32 = f32::from(cfg.intensity_percent) / 100.0;
        let mode: f32 = cfg.preset.mode_index() as f32;
        let vals: [f32; 12] = [
            src_w as f32,
            src_h as f32,
            dst_w as f32,
            dst_h as f32,
            mode,
            intensity,
            gain,
            if cfg.hdr_boost { 1.0 } else { 0.0 },
            if cfg.curvature { 1.0 } else { 0.0 },
            if cfg.uses_ntsc_pass() { 1.0 } else { 0.0 },
            (frame_counter & 1) as f32,
            0.0,
        ];
        let mut out = [0u8; 48];
        for (idx, v) in vals.into_iter().enumerate() {
            out[idx * 4..(idx + 1) * 4].copy_from_slice(&v.to_le_bytes());
        }
        out
    }
}

const POST_SCALE_FACTOR: u32 = 4;

// Pass 1: Authentic YIQ NTSC Composite encoder/decoder (2x horizontal resolution).
// Blends 8-bit vertical-stripe / checkerboard dithering smoothly, adds authentic
// chroma bandwidth softening and subtle NTSC color fringe/warmth.
const WGSL_NTSC_PASS: &str = r#"
struct Params {
    src_size: vec2<f32>,
    dst_size: vec2<f32>,
    mode: f32,
    intensity: f32,
    hdr_gain: f32,
    hdr_enabled: f32,
    curvature: f32,
    ntsc_enabled: f32,
    frame_phase: f32,
    _pad: f32,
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

fn rgb_to_yiq(c: vec3<f32>) -> vec3<f32> {
    let y = dot(c, vec3<f32>(0.299, 0.587, 0.114));
    let i = dot(c, vec3<f32>(0.595716, -0.274453, -0.321263));
    let q = dot(c, vec3<f32>(0.211456, -0.522591, 0.311135));
    return vec3<f32>(y, i, q);
}

fn yiq_to_rgb(yiq: vec3<f32>) -> vec3<f32> {
    let r = yiq.x + 0.9563 * yiq.y + 0.6210 * yiq.z;
    let g = yiq.x - 0.2721 * yiq.y - 0.6474 * yiq.z;
    let b = yiq.x - 1.1070 * yiq.y + 1.7046 * yiq.z;
    return clamp(vec3<f32>(r, g, b), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn fetch_src(px: vec2<f32>) -> vec3<f32> {
    let uv = (clamp(px, vec2<f32>(0.0), params.src_size - vec2<f32>(1.0)) + 0.5) / params.src_size;
    return textureSample(src_tex, src_sampler, uv).rgb;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let src_x = in.uv.x * params.src_size.x;
    let src_y = floor(in.uv.y * params.src_size.y);
    let base_x = floor(src_x);

    // 7-tap NTSC composite Y/I/Q separation:
    // - Luma (Y) has crisp bandwidth with slight horizontal blending to dissolve 1px dithering
    // - Chroma (I/Q) has wider low-pass bandwidth (authentic composite color bleed)
    let w_y = array<f32, 7>(0.03, 0.08, 0.21, 0.36, 0.21, 0.08, 0.03);
    let w_c = array<f32, 7>(0.08, 0.13, 0.18, 0.22, 0.18, 0.13, 0.08);

    var y_acc: f32 = 0.0;
    var i_acc: f32 = 0.0;
    var q_acc: f32 = 0.0;

    // Subcarrier phase (SMS 3-phase NTSC colorburst: 120 deg per pixel + scanline alternation)
    let phase_base = (base_x * 2.0943951) + (src_y * 2.0943951);

    for (var k: i32 = -3; k <= 3; k = k + 1) {
        let idx = k + 3;
        let sample_rgb = fetch_src(vec2<f32>(base_x + f32(k), src_y));
        let yiq = rgb_to_yiq(sample_rgb);

        // Encode composite signal for subtle luma/chroma crosstalk (fringing on sharp high-contrast edges)
        let ph = phase_base + f32(k) * 2.0943951;
        let carrier_i = cos(ph);
        let carrier_q = sin(ph);
        let composite = yiq.x + (yiq.y * carrier_i + yiq.z * carrier_q) * 0.85;

        // Blend clean Y with tiny composite crosstalk for authentic NTSC rainbow/artifact texture
        let y_tap = mix(yiq.x, composite, 0.14);
        y_acc += y_tap * w_y[idx];
        i_acc += yiq.y * w_c[idx];
        q_acc += yiq.z * w_c[idx];
    }

    // Subtle horizontal sharpness restoration on luma so text remains readable
    let center_y = rgb_to_yiq(fetch_src(vec2<f32>(base_x, src_y))).x;
    let y_final = mix(y_acc, center_y, 0.22);

    // Slight NTSC consumer saturation boost (1.08x)
    let rgb = yiq_to_rgb(vec3<f32>(y_final, i_acc * 1.08, q_acc * 1.08));
    return vec4<f32>(rgb, 1.0);
}
"#;

// Pass 2: CRT Consumer, CRT Lottes (Gaussian beam), CRT Guest (PVM/Sonkun), LCD Grid v2, and NTSC Composite.
const WGSL_CRT_PASS: &str = r#"
struct Params {
    src_size: vec2<f32>,
    dst_size: vec2<f32>,
    mode: f32,
    intensity: f32,
    hdr_gain: f32,
    hdr_enabled: f32,
    curvature: f32,
    ntsc_enabled: f32,
    frame_phase: f32,
    _pad: f32,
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

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.4));
}

fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
}

fn warp_crt(uv: vec2<f32>, amount: vec2<f32>) -> vec2<f32> {
    let p = uv * 2.0 - 1.0;
    let offset = p.yx * amount;
    let warped = p + p * offset * offset;
    return warped * 0.5 + 0.5;
}

fn corner_mask(uv: vec2<f32>) -> f32 {
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        return 0.0;
    }
    let d = min(uv, 1.0 - uv);
    let edge = smoothstep(0.0, 0.012, d.x) * smoothstep(0.0, 0.012, d.y);
    return edge;
}

fn sample_tex_linear(uv: vec2<f32>) -> vec3<f32> {
    return to_linear(textureSample(src_tex, src_sampler, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0))).rgb);
}

// Gaussian weight
fn gaus(pos: f32, scale: f32) -> f32 {
    return exp2(scale * pos * pos);
}

// 3-tap horizontal Gaussian sample on a specific scanline offset (used by CRT Lottes & Guest)
fn horz3(uv: vec2<f32>, off_y: f32, hard_pix: f32) -> vec3<f32> {
    let inv = 1.0 / params.src_size;
    let dst_x = fract(uv.x * params.src_size.x) - 0.5;
    let y = (floor(uv.y * params.src_size.y) + off_y + 0.5) * inv.y;
    let x0 = (floor(uv.x * params.src_size.x) + 0.5) * inv.x;

    let b = sample_tex_linear(vec2<f32>(x0 - inv.x, y));
    let c = sample_tex_linear(vec2<f32>(x0, y));
    let d = sample_tex_linear(vec2<f32>(x0 + inv.x, y));

    let wb = gaus(-dst_x - 1.0, hard_pix);
    let wc = gaus(-dst_x, hard_pix);
    let wd = gaus(-dst_x + 1.0, hard_pix);
    return (b * wb + c * wc + d * wd) / (wb + wc + wd);
}

// 5-tap horizontal Gaussian sample for smoother Consumer/Lottes center scanline
fn horz5(uv: vec2<f32>, off_y: f32, hard_pix: f32) -> vec3<f32> {
    let inv = 1.0 / params.src_size;
    let dst_x = fract(uv.x * params.src_size.x) - 0.5;
    let y = (floor(uv.y * params.src_size.y) + off_y + 0.5) * inv.y;
    let x0 = (floor(uv.x * params.src_size.x) + 0.5) * inv.x;

    let a = sample_tex_linear(vec2<f32>(x0 - 2.0 * inv.x, y));
    let b = sample_tex_linear(vec2<f32>(x0 - inv.x, y));
    let c = sample_tex_linear(vec2<f32>(x0, y));
    let d = sample_tex_linear(vec2<f32>(x0 + inv.x, y));
    let e = sample_tex_linear(vec2<f32>(x0 + 2.0 * inv.x, y));

    let wa = gaus(-dst_x - 2.0, hard_pix);
    let wb = gaus(-dst_x - 1.0, hard_pix);
    let wc = gaus(-dst_x, hard_pix);
    let wd = gaus(-dst_x + 1.0, hard_pix);
    let we = gaus(-dst_x + 2.0, hard_pix);
    return (a * wa + b * wb + c * wc + d * wd + e * we) / (wa + wb + wc + wd + we);
}

// Soft highlight shoulder so HDR brightness compensation preserves rich CRT colors without clipping
fn finalize_hdr(linear_rgb: vec3<f32>, gain: f32, hdr_enabled: f32) -> vec3<f32> {
    var col = max(linear_rgb, vec3<f32>(0.0));
    if (hdr_enabled > 0.5) {
        col = col * gain;
        col = col / (1.0 + max(col - 0.85, vec3<f32>(0.0)) * 0.42);
    }
    return clamp(to_srgb(col), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let mode = i32(params.mode + 0.5);
    let intensity = params.intensity;
    let dst_px = in.uv * params.dst_size;

    // Mode 5: Pure NTSC Composite (no CRT curvature/scanlines)
    if (mode == 5) {
        let col = textureSample(src_tex, src_sampler, in.uv).rgb;
        let out_col = finalize_hdr(to_linear(col), params.hdr_gain, params.hdr_enabled);
        return vec4<f32>(out_col, 1.0);
    }

    // Mode 4: LCD Grid v2 (crisp RGB subpixel grid)
    if (mode == 4) {
        let texel = (floor(in.uv * params.src_size) + 0.5) / params.src_size;
        let col = to_linear(textureSample(src_tex, src_sampler, clamp(texel, vec2<f32>(0.0), vec2<f32>(1.0))).rgb);
        let sub = fract(in.uv * params.src_size);
        let gx = smoothstep(0.0, 0.14, sub.x) * smoothstep(0.0, 0.14, 1.0 - sub.x);
        let gy = smoothstep(0.0, 0.14, sub.y) * smoothstep(0.0, 0.14, 1.0 - sub.y);
        let grid = mix(1.0 - intensity * 0.65, 1.08, gx * gy);
        let triad = u32(floor(dst_px.x)) % 3u;
        var subpx = vec3<f32>(1.0 - intensity * 0.15);
        if (triad == 0u) { subpx.r = 1.0 + intensity * 0.15; }
        else if (triad == 1u) { subpx.g = 1.0 + intensity * 0.15; }
        else { subpx.b = 1.0 + intensity * 0.15; }
        let out_col = finalize_hdr(col * grid * subpx, params.hdr_gain, params.hdr_enabled);
        return vec4<f32>(out_col, 1.0);
    }

    // Apply optional CRT tube curvature for Modes 1, 2, 3
    var uv = in.uv;
    var bezel: f32 = 1.0;
    if (params.curvature > 0.5) {
        let warp_amt = select(vec2<f32>(0.16, 0.20), vec2<f32>(0.22, 0.26), mode == 1);
        uv = warp_crt(in.uv, warp_amt);
        bezel = corner_mask(uv);
        if (bezel <= 0.001) {
            return vec4<f32>(0.0, 0.0, 0.0, 1.0);
        }
    }

    let scan_frac = fract(uv.y * params.src_size.y) - 0.5;

    if (mode == 1) {
        // Mode 1: CRT Consumer (warm consumer TV, slight RGB convergence, dynamic beam scanlines, slot mask, halation)
        let conv = vec2<f32>(0.32 / params.src_size.x, 0.0);
        let r_ch = horz5(uv + conv, 0.0, -2.4).r;
        let g_ch = horz5(uv, 0.0, -2.4).g;
        let b_ch = horz5(uv - conv, 0.0, -2.4).b;
        let center = vec3<f32>(r_ch, g_ch, b_ch);

        // Neighbor scanlines for real vertical beam bleed & halation
        let above = horz3(uv, -1.0, -2.0);
        let below = horz3(uv, 1.0, -2.0);

        // Brightness-dependent scanline beam width (bright pixels swell, dark lines stay crisp)
        let luma = dot(center, vec3<f32>(0.299, 0.587, 0.114));
        let hard_scan = mix(-6.5, -13.5, intensity) * (1.0 - 0.35 * luma);
        let w0 = gaus(scan_frac, hard_scan);
        let w_up = gaus(scan_frac + 1.0, hard_scan * 0.85);
        let w_dn = gaus(scan_frac - 1.0, hard_scan * 0.85);
        let beam = center * w0 + (above * w_up + below * w_dn) * 0.85;

        // Subtle phosphor halation glow
        let bloom = (center + above * 0.5 + below * 0.5) * (0.14 * intensity);

        // Consumer TV slot mask (staggered RGB triads)
        let row_slot = (u32(floor(dst_px.y / 2.0)) & 1u) * 2u;
        let slot_x = (u32(floor(dst_px.x)) + row_slot) % 3u;
        let mask_amt = intensity * 0.42;
        var mask = vec3<f32>(1.0 - mask_amt);
        if (slot_x == 0u) { mask.r = 1.0 + mask_amt * 0.55; }
        else if (slot_x == 1u) { mask.g = 1.0 + mask_amt * 0.55; }
        else { mask.b = 1.0 + mask_amt * 0.55; }

        // Warm TV vignette
        let centered = uv * 2.0 - 1.0;
        let vig = clamp(1.0 - dot(centered, centered) * (0.18 * intensity), 0.65, 1.0);
        // Compensate scanline energy loss slightly so image stays punchy even before HDR boost
        let energy_comp = 1.0 + intensity * 0.38;
        let out_col = finalize_hdr((beam + bloom) * mask * vig * bezel * energy_comp, params.hdr_gain, params.hdr_enabled);
        return vec4<f32>(out_col, 1.0);
    }

    if (mode == 2) {
        // Mode 2: CRT Lottes (Timothy Lottes Gaussian beam + crisp shadow mask)
        let hard_pix = -3.0;
        let hard_scan = mix(-6.0, -12.0, intensity);
        let a = horz3(uv, -1.0, hard_pix);
        let b = horz5(uv, 0.0, hard_pix);
        let c = horz3(uv, 1.0, hard_pix);

        let wa = gaus(scan_frac + 1.0, hard_scan);
        let wb = gaus(scan_frac, hard_scan);
        let wc = gaus(scan_frac - 1.0, hard_scan);
        let beam = a * wa + b * wb + c * wc;

        // Lottes shadow mask
        let pos_x = floor(dst_px.x) + floor(dst_px.y * 0.5) * 3.0;
        let m_phase = fract(pos_x / 6.0);
        let mask_dark = 1.0 - intensity * 0.45;
        let mask_light = 1.0 + intensity * 0.35;
        var mask = vec3<f32>(mask_dark);
        if (m_phase < 0.333) { mask.r = mask_light; }
        else if (m_phase < 0.666) { mask.g = mask_light; }
        else { mask.b = mask_light; }

        let bloom = (a + b + c) * (0.06 * intensity);
        let energy_comp = 1.0 + intensity * 0.42;
        let out_col = finalize_hdr((beam + bloom) * mask * bezel * energy_comp, params.hdr_gain, params.hdr_enabled);
        return vec4<f32>(out_col, 1.0);
    }

    // Mode 3: CRT Guest (PVM / Sony Trinitron Aperture Grille — crisp high-TVL beam + deep scanlines)
    let hard_pix = -4.2;
    let center = horz5(uv, 0.0, hard_pix);
    let above = horz3(uv, -1.0, hard_pix);
    let below = horz3(uv, 1.0, hard_pix);

    let luma = dot(center, vec3<f32>(0.299, 0.587, 0.114));
    let hard_scan = mix(-7.5, -16.0, intensity) * (1.0 - 0.28 * luma);
    let beam = center * gaus(scan_frac, hard_scan)
        + above * gaus(scan_frac + 1.0, hard_scan) * 0.75
        + below * gaus(scan_frac - 1.0, hard_scan) * 0.75;

    // Aperture Grille (vertical RGB phosphor stripes)
    let triad = u32(floor(dst_px.x)) % 3u;
    let grille_amt = intensity * 0.48;
    var grille = vec3<f32>(1.0 - grille_amt);
    if (triad == 0u) { grille.r = 1.0 + grille_amt * 0.6; }
    else if (triad == 1u) { grille.g = 1.0 + grille_amt * 0.6; }
    else { grille.b = 1.0 + grille_amt * 0.6; }

    let bloom = center * (0.10 * intensity);
    let energy_comp = 1.0 + intensity * 0.45;
    let out_col = finalize_hdr((beam + bloom) * grille * bezel * energy_comp, params.hdr_gain, params.hdr_enabled);
    return vec4<f32>(out_col, 1.0);
}
"#;

pub(crate) struct PostShaderPipeline {
    ntsc_pipeline: wgpu::RenderPipeline,
    crt_pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform_buffer: wgpu::Buffer,
    ntsc_bind_group: Option<wgpu::BindGroup>,
    crt_from_src_bind_group: Option<wgpu::BindGroup>,
    crt_from_ntsc_bind_group: Option<wgpu::BindGroup>,
    ntsc_texture: Option<wgpu::Texture>,
    ntsc_view: Option<wgpu::TextureView>,
    output_texture: Option<wgpu::Texture>,
    output_view: Option<wgpu::TextureView>,
    src_extent: (u32, u32),
    dst_extent: (u32, u32),
    frame_counter: u32,
}

impl PostShaderPipeline {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let ntsc_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("SUN NTSC Composite YIQ WGSL shader"),
            source: wgpu::ShaderSource::Wgsl(WGSL_NTSC_PASS.into()),
        });
        let crt_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("SUN CRT Consumer/Lottes/Guest/LCD WGSL shader"),
            source: wgpu::ShaderSource::Wgsl(WGSL_CRT_PASS.into()),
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
        let make_pipeline = |label: &str, module: &wgpu::ShaderModule| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module,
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
            })
        };
        let ntsc_pipeline = make_pipeline("SUN NTSC YIQ pass pipeline", &ntsc_shader);
        let crt_pipeline = make_pipeline("SUN CRT/LCD pass pipeline", &crt_shader);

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
            size: 48,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            ntsc_pipeline,
            crt_pipeline,
            bind_group_layout,
            sampler,
            uniform_buffer,
            ntsc_bind_group: None,
            crt_from_src_bind_group: None,
            crt_from_ntsc_bind_group: None,
            ntsc_texture: None,
            ntsc_view: None,
            output_texture: None,
            output_view: None,
            src_extent: (0, 0),
            dst_extent: (0, 0),
            frame_counter: 0,
        }
    }

    pub(crate) fn output_texture(&self) -> Option<&wgpu::Texture> {
        self.output_texture.as_ref()
    }

    pub(crate) fn output_extent(&self) -> (u32, u32) {
        self.dst_extent
    }

    pub(crate) fn invalidate_bind_group(&mut self) {
        self.ntsc_bind_group = None;
        self.crt_from_src_bind_group = None;
        self.crt_from_ntsc_bind_group = None;
    }

    pub(crate) fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        src_texture: &wgpu::Texture,
        src_extent: (u32, u32),
        config: ShaderConfig,
    ) {
        let ntsc_w = src_extent.0.saturating_mul(2);
        let ntsc_h = src_extent.1;
        let dst_w = src_extent.0.saturating_mul(POST_SCALE_FACTOR);
        let dst_h = src_extent.1.saturating_mul(POST_SCALE_FACTOR);

        if self.src_extent != src_extent
            || self.output_texture.is_none()
            || self.ntsc_texture.is_none()
        {
            let ntsc_tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("SUN NTSC intermediate RGBA8 texture"),
                size: wgpu::Extent3d {
                    width: ntsc_w,
                    height: ntsc_h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let ntsc_view = ntsc_tex.create_view(&wgpu::TextureViewDescriptor::default());

            let out_tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("SUN CRT/LCD output RGBA8 texture"),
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
            let out_view = out_tex.create_view(&wgpu::TextureViewDescriptor::default());

            self.ntsc_texture = Some(ntsc_tex);
            self.ntsc_view = Some(ntsc_view);
            self.output_texture = Some(out_tex);
            self.output_view = Some(out_view);
            self.src_extent = src_extent;
            self.dst_extent = (dst_w, dst_h);
            self.invalidate_bind_group();
        }

        if self.ntsc_bind_group.is_none() || self.crt_from_src_bind_group.is_none() {
            let src_view = src_texture.create_view(&wgpu::TextureViewDescriptor::default());
            let make_bg = |label: &str, view: &wgpu::TextureView| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(label),
                    layout: &self.bind_group_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(view),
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
                })
            };
            self.ntsc_bind_group = Some(make_bg("SUN NTSC pass bind group", &src_view));
            self.crt_from_src_bind_group = Some(make_bg("SUN CRT-from-src bind group", &src_view));
            if let Some(ntsc_view) = self.ntsc_view.as_ref() {
                self.crt_from_ntsc_bind_group =
                    Some(make_bg("SUN CRT-from-NTSC bind group", ntsc_view));
            }
        }

        self.frame_counter = self.frame_counter.wrapping_add(1);
        let uniform_bytes =
            config.to_uniform_bytes(src_extent.0, src_extent.1, dst_w, dst_h, self.frame_counter);
        queue.write_buffer(&self.uniform_buffer, 0, &uniform_bytes);

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("SUN NTSC+CRT shader encoder"),
        });

        let uses_ntsc = config.uses_ntsc_pass();
        if uses_ntsc {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("SUN Pass 1: NTSC Composite YIQ"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: self.ntsc_view.as_ref().expect("ntsc view allocated above"),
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
            pass.set_pipeline(&self.ntsc_pipeline);
            pass.set_bind_group(
                0,
                self.ntsc_bind_group
                    .as_ref()
                    .expect("ntsc bind group created above"),
                &[],
            );
            pass.draw(0..3, 0..1);
        }

        {
            let crt_bg = if uses_ntsc {
                self.crt_from_ntsc_bind_group
                    .as_ref()
                    .expect("crt-from-ntsc bind group created above")
            } else {
                self.crt_from_src_bind_group
                    .as_ref()
                    .expect("crt-from-src bind group created above")
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("SUN Pass 2: CRT/LCD Reconstruction"),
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
            pass.set_pipeline(&self.crt_pipeline);
            pass.set_bind_group(0, crt_bg, &[]);
            pass.draw(0..3, 0..1);
        }

        queue.submit(Some(encoder.finish()));
    }
}
