// 原生 Metal 通用粒子、能量光束/光球/池水蓝光与冷却塔白汽统一着色器。
struct SceneUniforms {
    view_proj: mat4x4<f32>,
    unjittered_vp: mat4x4<f32>,
    prev_unjittered_vp: mat4x4<f32>,
    inv_vp: mat4x4<f32>,
    prev_sky_vp: mat4x4<f32>,
    light_vp: mat4x4<f32>,
    eye_time: vec4<f32>,
    sun_dir: vec4<f32>,
    sky_zenith: vec4<f32>,
    sky_horizon: vec4<f32>,
    fog_color: vec4<f32>,
    fog_params: vec4<f32>,
    shadow_params: vec4<f32>,
    weather_params: vec4<f32>,
    water_params: vec4<f32>,
    cloud_params: vec4<f32>,
}

struct ParticleInst {
    @location(0) pos_size: vec4<f32>,
    @location(1) uv_rect: vec4<f32>,
    @location(2) color: vec4<f32>,
    @location(3) packed_info: vec4<u32>,
}

struct FxOut {
    @location(0) color: vec4<f32>,
    @location(1) motion: vec2<f32>,
}

@group(0) @binding(0) var<uniform> u: SceneUniforms;
@group(0) @binding(1) var tiles0: texture_2d_array<f32>;
@group(0) @binding(2) var fx_sampler: sampler;
@group(0) @binding(3) var tiles1: texture_2d_array<f32>;
@group(0) @binding(4) var tiles2: texture_2d_array<f32>;
@group(0) @binding(5) var tiles3: texture_2d_array<f32>;
@group(0) @binding(6) var sprites: texture_2d_array<f32>;

const TILE_PAGE: u32 = 2048u;

fn camera_right() -> vec3<f32> {
    let r = u.inv_vp * vec4<f32>(1.0, 0.0, 1.0, 1.0);
    let l = u.inv_vp * vec4<f32>(-1.0, 0.0, 1.0, 1.0);
    return normalize((r.xyz / max(abs(r.w), 1e-6)) - (l.xyz / max(abs(l.w), 1e-6)));
}

fn camera_up() -> vec3<f32> {
    let up = u.inv_vp * vec4<f32>(0.0, 1.0, 1.0, 1.0);
    let dn = u.inv_vp * vec4<f32>(0.0, -1.0, 1.0, 1.0);
    return normalize((up.xyz / max(abs(up.w), 1e-6)) - (dn.xyz / max(abs(dn.w), 1e-6)));
}

fn quad_corner(vid: u32) -> vec2<f32> {
    let x = select(-1.0, 1.0, (vid & 1u) != 0u);
    let y = select(-1.0, 1.0, (vid & 2u) != 0u);
    return vec2<f32>(x, y);
}

struct ParticleVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) kind: u32,
    @location(3) @interpolate(flat) layer: u32,
    @location(4) light: vec2<f32>,
    @location(5) dist: f32,
}

@vertex
fn vs_particle(@builtin(vertex_index) vid: u32, inst: ParticleInst) -> ParticleVarying {
    let c = quad_corner(vid);
    let spin = bitcast<f32>(inst.packed_info.w);
    let cs = cos(spin);
    let sn = sin(spin);
    let rc = vec2<f32>(c.x * cs - c.y * sn, c.x * sn + c.y * cs) * inst.pos_size.w;
    let is_flat = (inst.packed_info.z & (1u << 16u)) != 0u;
    var world: vec3<f32>;
    if is_flat {
        // packed_info.z 高位 1<<16 表示水平 XZ 平面贴地圆盘（低 16 位保留光照）。
        world = inst.pos_size.xyz + vec3<f32>(rc.x, 0.0, rc.y);
    } else {
        world = inst.pos_size.xyz + camera_right() * rc.x + camera_up() * rc.y;
    }
    let rel = vec4<f32>(world - u.eye_time.xyz, 1.0);
    let t = c * 0.5 + vec2<f32>(0.5, 0.5);
    let uv = mix(inst.uv_rect.xy, inst.uv_rect.zw, vec2<f32>(t.x, 1.0 - t.y));
    let bl = f32((inst.packed_info.z >> 8u) & 0xffu) / 15.0;
    let sl = f32(inst.packed_info.z & 0xffu) / 15.0;
    return ParticleVarying(u.view_proj * rel, uv, inst.color, inst.packed_info.x, inst.packed_info.y, vec2<f32>(bl, sl), length(rel.xyz));
}

fn sample_particle(uv: vec2<f32>, kind: u32, idx: u32) -> vec4<f32> {
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    if kind == 2u {
        let safe = min(idx, max(textureNumLayers(sprites), 1u) - 1u);
        return textureSampleGrad(sprites, fx_sampler, uv, i32(safe), dx, dy);
    }
    let page = idx / TILE_PAGE;
    let slice = idx % TILE_PAGE;
    if page == 0u {
        return textureSampleGrad(tiles0, fx_sampler, uv, i32(min(slice, max(textureNumLayers(tiles0), 1u) - 1u)), dx, dy);
    } else if page == 1u {
        return textureSampleGrad(tiles1, fx_sampler, uv, i32(min(slice, max(textureNumLayers(tiles1), 1u) - 1u)), dx, dy);
    } else if page == 2u {
        return textureSampleGrad(tiles2, fx_sampler, uv, i32(min(slice, max(textureNumLayers(tiles2), 1u) - 1u)), dx, dy);
    }
    return textureSampleGrad(tiles3, fx_sampler, uv, i32(min(slice, max(textureNumLayers(tiles3), 1u) - 1u)), dx, dy);
}

@fragment
fn fs_particle(in: ParticleVarying) -> FxOut {
    let tex = sample_particle(in.uv, in.kind, in.layer);
    let alpha = tex.a * in.color.a;
    if alpha < 0.03 {
        discard;
    }
    let day = max(u.sun_dir.w, 0.14);
    let lit = mix(0.16, 1.0, max(in.light.y * day, in.light.x * 0.92));
    let fog = smoothstep(u.fog_params.x, max(u.fog_params.y, u.fog_params.x + 1.0), in.dist) * u.fog_params.z;
    let rgb = mix(tex.rgb * in.color.rgb * lit, u.fog_color.rgb, clamp(fog, 0.0, 1.0));
    return FxOut(vec4<f32>(rgb, alpha * (1.0 - fog * 0.65)), vec2<f32>(0.0, 0.0));
}

struct EnergyInst {
    @location(0) from_r: vec4<f32>,
    @location(1) to_flat: vec4<f32>,
    @location(2) color: vec4<f32>,
}

struct EnergyVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec3<f32>,
    @location(2) @interpolate(flat) mode: u32,
}

@vertex
fn vs_energy(@builtin(vertex_index) vid: u32, inst: EnergyInst) -> EnergyVarying {
    let c = quad_corner(vid);
    let r = inst.from_r.w;
    let a = inst.from_r.xyz;
    let b = inst.to_flat.xyz;
    let flat_flag = inst.to_flat.w > 0.5;
    let diff = b - a;
    let len = length(diff);
    var world = a;
    var mode = 0u;
    if flat_flag {
        world = a + vec3<f32>(c.x * r, 0.0, c.y * r);
        mode = 0u;
    } else if len < 1e-3 {
        world = a + camera_right() * (c.x * r) + camera_up() * (c.y * r);
        mode = 1u;
    } else {
        let mid = (a + b) * 0.5;
        let dir = diff / len;
        let to_eye = normalize(u.eye_time.xyz - mid);
        let side = normalize(cross(dir, to_eye));
        world = mix(a, b, c.y * 0.5 + 0.5) + side * (c.x * r);
        mode = 2u;
    }
    let rel = vec4<f32>(world - u.eye_time.xyz, 1.0);
    return EnergyVarying(u.view_proj * rel, c, inst.color.rgb, mode);
}

@fragment
fn fs_energy(in: EnergyVarying) -> FxOut {
    var falloff = 0.0;
    if in.mode == 2u {
        let core = 1.0 - abs(in.uv.x);
        let ends = smoothstep(1.0, 0.85, abs(in.uv.y));
        falloff = (pow(clamp(core, 0.0, 1.0), 2.0) * 0.75 + pow(clamp(core, 0.0, 1.0), 6.0) * 0.9) * ends;
    } else {
        let d = length(in.uv);
        let glow = clamp(1.0 - d, 0.0, 1.0);
        falloff = pow(glow, select(2.1, 1.8, in.mode == 0u));
    }
    if falloff < 0.005 {
        discard;
    }
    return FxOut(vec4<f32>(in.color * falloff, falloff), vec2<f32>(0.0, 0.0));
}

struct PlumeInst {
    @location(0) pos_r: vec4<f32>,
    @location(1) info: vec4<f32>,
}

struct PlumeVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) alpha: f32,
    @location(2) dist: f32,
}

@vertex
fn vs_plume(@builtin(vertex_index) vid: u32, @builtin(instance_index) iid: u32, inst: PlumeInst) -> PlumeVarying {
    let c = quad_corner(vid);
    let mouth_idx = iid / 44u;
    let puff_idx = iid % 44u;
    let seed = f32(puff_idx) * 0.6180339 + f32(mouth_idx) * 1.37;
    let life = fract(u.eye_time.w * 0.075 + seed);
    let radius = inst.pos_r.w;
    let drift = vec3<f32>(
        sin(seed * 6.283 + u.eye_time.w * 0.25) * radius * 0.45 + life * radius * 1.2,
        life * (radius * 5.2 + 8.0),
        cos(seed * 5.11 + u.eye_time.w * 0.22) * radius * 0.45 + life * radius * 0.55,
    );
    let size = radius * (0.55 + life * 1.35);
    let world = inst.pos_r.xyz + drift + camera_right() * (c.x * size) + camera_up() * (c.y * size);
    let rel = vec4<f32>(world - u.eye_time.xyz, 1.0);
    let fade = smoothstep(0.0, 0.14, life) * smoothstep(1.0, 0.28, life) * inst.info.x;
    return PlumeVarying(u.view_proj * rel, c, fade, length(rel.xyz));
}

@fragment
fn fs_plume(in: PlumeVarying) -> FxOut {
    let d = length(in.uv);
    let soft = smoothstep(1.0, 0.15, d);
    let alpha = soft * soft * in.alpha * 0.26;
    if alpha < 0.004 {
        discard;
    }
    let day = max(u.sun_dir.w, 0.18);
    let base = mix(u.sky_horizon.rgb * 0.55, vec3<f32>(0.92, 0.94, 0.97), 0.72) * day;
    let fog = smoothstep(u.fog_params.x, max(u.fog_params.y, u.fog_params.x + 1.0), in.dist) * u.fog_params.z;
    let rgb = mix(base, u.fog_color.rgb, clamp(fog * 0.75, 0.0, 1.0));
    return FxOut(vec4<f32>(rgb, alpha * (1.0 - fog * 0.5)), vec2<f32>(0.0, 0.0));
}
