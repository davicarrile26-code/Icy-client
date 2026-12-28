struct Frame {
    view_proj: mat4x4<f32>,
    origin: vec4<f32>,
};

struct Fog {
    color_end: vec4<f32>,
    eye_start: vec4<f32>,
    hit: vec4<f32>,
};

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var sheet: texture_2d<f32>;
@group(0) @binding(2) var sheet_sampler: sampler;
@group(0) @binding(3) var<uniform> fog: Fog;

struct VertexIn {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) hurt: vec4<f32>,
};

struct VertexOut {
    @invariant @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) rel: vec3<f32>,
    @location(3) hurt: vec4<f32>,
};

/// Fragment inputs deliberately omit the vertex position builtin. OpenGL maps that
/// builtin to gl_FragCoord; passing it through a shared struct made older AMD GLSL
/// drivers treat it as a user varying and reject the generated shader.
struct FragmentIn {
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) rel: vec3<f32>,
    @location(3) hurt: vec4<f32>,
};

const HURT_MIX: f32 = 0.3;
// How far a flashing TNT is mixed toward white (`primed::FLASH_MIX`).
const FLASH_MIX: f32 = 0.755;

fn fog_factor(distance: f32) -> f32 {
    if fog.eye_start.w < 0.0 {
        return 1.0 - exp(-fog.color_end.w * distance);
    }
    return clamp(
        (distance - fog.eye_start.w) / (fog.color_end.w - fog.eye_start.w),
        0.0,
        1.0,
    );
}

@vertex
fn vs_main(v: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.clip = frame.view_proj * vec4<f32>(v.pos - frame.origin.xyz, 1.0);
    out.uv = v.uv;
    out.color = v.color;
    out.hurt = v.hurt;
    out.rel = v.pos - frame.origin.xyz - fog.eye_start.xyz;
    return out;
}

// The enchantment glint: v.uv holds glint tiles (turned and moved on the CPU), v.color.xy the
// sheet position of the glint texture and v.color.z the Glint Strength option. The product of the
// texel with itself is added onto what is behind it.
const GLINT_TILE: vec2<f32> = vec2<f32>(64.0 / 2048.0, 64.0 / 3072.0);

@fragment
fn fs_glint(v: FragmentIn) -> @location(0) vec4<f32> {
    let texel = textureSampleLevel(sheet, sheet_sampler, v.color.xy + fract(v.uv) * GLINT_TILE, 0.0);
    let c = texel.rgb * v.color.z;
    let f = fog_factor(length(v.rel));
    return vec4<f32>(c * c * (1.0 - f), 1.0);
}
