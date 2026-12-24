// 原生 Metal 第一人称手部与手持物品着色器：支持纹理数组采样、火苗面片与日照/方块光。
struct HandUniforms {
    proj: mat4x4<f32>,
    axis_x: vec4<f32>,
    axis_y: vec4<f32>,
    axis_z: vec4<f32>,
    light: vec4<f32>,
    sun_dir: vec4<f32>,
    sky_zenith: vec4<f32>,
    sky_horizon: vec4<f32>,
}

@group(0) @binding(0) var<uniform> u: HandUniforms;
@group(0) @binding(1) var hand_tiles: texture_2d_array<f32>;
@group(0) @binding(2) var hand_sampler: sampler;

const FLAME_IMAGE: u32 = 2147483648u;

struct HandIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) image: u32,
}

struct HandVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) image: u32,
}

@vertex
fn vs_hand(v: HandIn) -> HandVarying {
    return HandVarying(u.proj * vec4<f32>(v.pos, 1.0), v.normal, v.uv, v.image);
}

@fragment
fn fs_hand(in: HandVarying) -> @location(0) vec4<f32> {
    if (in.image & FLAME_IMAGE) != 0u {
        let p = in.uv * 2.0 - vec2<f32>(1.0, 1.0);
        let tip = smoothstep(1.0, 0.0, in.uv.y);
        let core = 1.0 - smoothstep(0.0, 0.65 * (1.0 - in.uv.y * 0.7), abs(p.x));
        let alpha = clamp(core * tip * 1.4, 0.0, 1.0);
        if alpha < 0.08 {
            discard;
        }
        let col = mix(in.normal * 1.35, vec3<f32>(1.0, 0.96, 0.78), clamp(core * (1.0 - in.uv.y * 0.6), 0.0, 1.0));
        return vec4<f32>(col, alpha);
    }

    let safe = min(in.image, max(textureNumLayers(hand_tiles), 1u) - 1u);
    let tex = textureSample(hand_tiles, hand_sampler, in.uv, i32(safe));
    if tex.a < 0.5 {
        discard;
    }

    let n_view = normalize(in.normal);
    let n_world = normalize(u.axis_x.xyz * n_view.x + u.axis_y.xyz * n_view.y + u.axis_z.xyz * n_view.z);
    let sun = normalize(u.sun_dir.xyz);
    let day = max(u.sun_dir.w, 0.14);
    let sky_level = clamp(u.light.x, 0.0, 1.0);
    let block_level = clamp(u.light.y, 0.0, 1.0);
    let sun_open = clamp(u.light.z, 0.0, 1.0);

    let level = max(sky_level * day, block_level * 0.95);
    let base = mix(0.09, 0.95, pow(level, 1.25));
    let sun_diff = max(dot(n_world, sun), 0.0) * 0.42 * day * sky_level * sun_open;
    let hemi = n_world.y * 0.5 + 0.5;
    let shade = mix(0.68, 1.0, hemi);
    let warm = mix(vec3<f32>(1.0), vec3<f32>(1.0, 0.9, 0.76), block_level * 0.55);
    let sky_tint = mix(vec3<f32>(1.0), u.sky_horizon.rgb * 0.6 + vec3<f32>(0.45), sky_level * 0.2);
    let rgb = tex.rgb * (base + sun_diff) * shade * warm * sky_tint;
    return vec4<f32>(rgb, 1.0);
}
