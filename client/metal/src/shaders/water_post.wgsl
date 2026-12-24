// 原生 Metal 水下 / 熔岩浸没屏幕后处理着色器（折射扰动、比尔吸收雾、焦散光纹与晕影）。
struct WaterPostUniforms {
    params: vec4<f32>,      // x: surface_y, y: submerged(0/1), z: in_lava(0/1), w: sky_light
    camera: vec4<f32>,      // x: time, y: eye_y, z: near, w: far
    extra: vec4<f32>,       // x: lamp_light, y: aspect, z: daylight, w: 0
}

@group(0) @binding(0) var<uniform> wp: WaterPostUniforms;
@group(0) @binding(1) var scene_tex: texture_2d<f32>;
@group(0) @binding(2) var depth_tex: texture_depth_2d;
@group(0) @binding(3) var scene_samp: sampler;

struct PostVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

fn linear_depth(d: f32, near: f32, far: f32) -> f32 {
    return (near * far) / max(far - d * (far - near), 1e-4);
}

@vertex
fn vs_water_post(@builtin(vertex_index) idx: u32) -> PostVarying {
    let px = f32((idx << 1u) & 2u);
    let py = f32(idx & 2u);
    let ndc = vec2<f32>(px * 2.0 - 1.0, 1.0 - py * 2.0);
    return PostVarying(vec4<f32>(ndc, 0.0, 1.0), vec2<f32>(px, py));
}

@fragment
fn fs_water_post(in: PostVarying) -> @location(0) vec4<f32> {
    let t = wp.camera.x;
    let submerged = wp.params.y > 0.5;
    let in_lava = wp.params.z > 0.5;

    let centered = in.uv * 2.0 - 1.0;
    let vig_r = length(centered * vec2<f32>(0.85, 1.0));

    if in_lava {
        let wave = vec2<f32>(
            sin(in.uv.y * 18.0 + t * 2.6) * 0.008,
            cos(in.uv.x * 14.0 + t * 2.1) * 0.006,
        );
        let suv = clamp(in.uv + wave, vec2<f32>(0.001), vec2<f32>(0.999));
        let base = textureSampleLevel(scene_tex, scene_samp, suv, 0.0).rgb;
        let dim = vec2<i32>(textureDimensions(depth_tex));
        let px = clamp(vec2<i32>(suv * vec2<f32>(dim)), vec2<i32>(0), dim - vec2<i32>(1));
        let dist = linear_depth(textureLoad(depth_tex, px, 0), wp.camera.z, wp.camera.w);
        let lava_fog = smoothstep(0.25, 2.5, dist);
        let pulse = 0.92 + 0.08 * sin(t * 3.1 + in.uv.y * 6.0);
        let lava_col = vec3<f32>(0.72, 0.16, 0.02) * pulse;
        var col = mix(base * vec3<f32>(1.05, 0.48, 0.18), lava_col, clamp(max(lava_fog, 0.35), 0.0, 1.0));
        let vig = smoothstep(0.45, 1.4, vig_r) * 0.48;
        col = mix(col, vec3<f32>(0.32, 0.04, 0.005), vig);
        return vec4<f32>(col, 1.0);
    }

    if submerged {
        let ripple = vec2<f32>(
            sin(in.uv.y * 28.0 + t * 2.3) + sin(in.uv.y * 13.0 - t * 1.4) * 0.5,
            cos(in.uv.x * 24.0 + t * 1.9) + cos(in.uv.x * 11.0 - t * 1.2) * 0.5,
        ) * 0.0038;
        let suv = clamp(in.uv + ripple, vec2<f32>(0.001), vec2<f32>(0.999));
        let base = textureSampleLevel(scene_tex, scene_samp, suv, 0.0).rgb;
        let dim = vec2<i32>(textureDimensions(depth_tex));
        let px = clamp(vec2<i32>(suv * vec2<f32>(dim)), vec2<i32>(0), dim - vec2<i32>(1));
        let dist = linear_depth(textureLoad(depth_tex, px, 0), wp.camera.z, wp.camera.w);

        let light = clamp(max(wp.params.w * wp.extra.z, wp.extra.x * 0.85), 0.12, 1.0);
        let depth_below = max(wp.params.x - wp.camera.y, 0.0);
        let absorb = vec3<f32>(
            exp(-dist * 0.16),
            exp(-dist * 0.065),
            exp(-dist * 0.032),
        );
        let fog_amt = 1.0 - exp(-dist * 0.075);
        let water_col = vec3<f32>(0.04, 0.24, 0.42) * light * (1.0 / (1.0 + depth_below * 0.03));

        // 浅水处动态焦散闪烁光纹。
        let caustic_fade = exp(-depth_below * 0.08) * (1.0 - smoothstep(10.0, 32.0, dist));
        let ca = sin(in.uv.x * 36.0 + t * 1.7 + sin(in.uv.y * 19.0 - t * 1.1));
        let cb = cos(in.uv.y * 32.0 - t * 1.5 + sin(in.uv.x * 23.0 + t * 1.3));
        let caustic = max(ca * cb, 0.0) * caustic_fade * 0.14 * light;

        var col = base * absorb * vec3<f32>(0.76, 0.94, 1.05);
        col = mix(col, water_col, clamp(fog_amt, 0.0, 0.92));
        col += vec3<f32>(0.24, 0.56, 0.68) * caustic;

        let vig = smoothstep(0.55, 1.45, vig_r) * 0.32;
        col = mix(col, vec3<f32>(0.015, 0.08, 0.16) * light, vig);
        return vec4<f32>(col, 1.0);
    }

    return textureSampleLevel(scene_tex, scene_samp, in.uv, 0.0);
}
