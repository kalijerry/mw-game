// 原生 Metal 天气着色器：程序化漂移云层 + 相机周围雨丝/水花/雪花粒子。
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

struct RainUniforms {
    info: vec4<f32>,                  // x: 降雨强度 0..1, yz: 风斜率, w: 细度
    origin: vec4<f32>,                // xyz: eye_world_mod32/eye_local, w: 启用雪开关
    cover: array<vec4<f32>, 256>,     // 32x32 露天最低高度
    snow: array<vec4<u32>, 8>,        // 32 行降雪位图
}

@group(0) @binding(0) var<uniform> u: SceneUniforms;
@group(0) @binding(1) var<uniform> rain: RainUniforms;

struct CloudVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) ray: vec3<f32>,
}

struct WeatherOut {
    @location(0) color: vec4<f32>,
    @location(1) motion: vec2<f32>,
}

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var sum = 0.0;
    var amp = 0.52;
    var freq = 1.0;
    var q = p;
    for (var i = 0; i < 4; i++) {
        sum += amp * value_noise(q * freq);
        q = vec2<f32>(q.x * 0.8 - q.y * 0.6, q.x * 0.6 + q.y * 0.8) + vec2<f32>(13.1, 7.7);
        freq *= 2.05;
        amp *= 0.5;
    }
    return sum;
}

@vertex
fn vs_cloud(@builtin(vertex_index) idx: u32) -> CloudVarying {
    let px = f32((idx << 1u) & 2u);
    let py = f32(idx & 2u);
    let ndc = vec2<f32>(px * 2.0 - 1.0, 1.0 - py * 2.0);
    let clip = vec4<f32>(ndc, 0.99998, 1.0);
    let far_world = u.inv_vp * vec4<f32>(ndc, 1.0, 1.0);
    let ray = far_world.xyz / max(abs(far_world.w), 1e-6);
    return CloudVarying(clip, ray);
}

@fragment
fn fs_cloud(in: CloudVarying) -> WeatherOut {
    let dir = normalize(in.ray);
    if dir.y <= 0.02 {
        return WeatherOut(vec4<f32>(0.0), vec2<f32>(0.0));
    }
    let clock = u.cloud_params.x;
    let overcast = clamp(u.cloud_params.y, 0.0, 1.0);
    let storm = clamp(u.cloud_params.z, 0.0, 1.0);
    let day = clamp(u.sun_dir.w, 0.12, 1.0);

    // 将视线投射到高空云平面（做 0..1 折叠防止远坐标精度碎裂）。
    let plane_xz = dir.xz / (dir.y + 0.18);
    let drift = vec2<f32>(clock * 0.018, clock * 0.006);
    let p = fract((plane_xz * 0.65 + drift) * 0.0625) * 16.0;
    let base = fbm(p);
    let detail = value_noise(p * 3.1 - drift * 1.4);
    let density = base * 0.78 + detail * 0.22;

    let lo = 0.56 - overcast * 0.34;
    let hi = 0.80 - overcast * 0.28;
    let cover = smoothstep(lo, hi, density);
    let horizon_fade = smoothstep(0.02, 0.24, dir.y);
    let alpha = clamp(cover * horizon_fade * mix(0.72, 0.94, overcast), 0.0, 0.95);
    if alpha < 0.005 {
        return WeatherOut(vec4<f32>(0.0), vec2<f32>(0.0));
    }

    let sun = normalize(u.sun_dir.xyz);
    let sun_align = max(dot(dir, sun), 0.0);
    let silver = pow(sun_align, 10.0) * (1.0 - overcast * 0.7) * 0.55;
    let light_step = fbm(p + sun.xz * 0.16);
    let sunlit = clamp(1.15 - (light_step - base) * 2.2, 0.32, 1.15);

    let clear_col = mix(vec3<f32>(0.68, 0.74, 0.84), vec3<f32>(0.98, 0.97, 0.94), sunlit) * day;
    let grey_col = mix(vec3<f32>(0.24, 0.27, 0.32), vec3<f32>(0.54, 0.58, 0.64), sunlit) * max(day, 0.18);
    let storm_col = grey_col * mix(1.0, 0.55, storm);
    var col = mix(clear_col, storm_col, overcast);
    col += vec3<f32>(1.0, 0.90, 0.72) * silver * day;
    return WeatherOut(vec4<f32>(col, alpha), vec2<f32>(0.0));
}

const SIDE: i32 = 32;
const BOX = vec3<f32>(25.6, 20.0, 25.6);
const RAIN_SPEED: f32 = 19.0;
const RAIN_LEN: f32 = 0.68;
const RAIN_HALF_W: f32 = 0.011;
const SNOW_SPEED: f32 = 1.65;
const SNOW_SIZE: f32 = 0.036;
const SPLASH_SEC: f32 = 0.35;

struct DropVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) fade: f32,
    @location(2) @interpolate(flat) shape: f32, // 0 雨丝, 1 水花, 2 雪花
}

fn drop_rand(i: u32, k: i32) -> f32 {
    return hash21(vec2<f32>(f32(i) * 0.713, f32(k) * 1.371));
}

fn cover_ground(world_xz: vec2<f32>) -> f32 {
    let c = vec2<i32>(floor(world_xz)) & vec2<i32>(SIDE - 1);
    let i = c.y * SIDE + c.x;
    return rain.cover[i / 4][i % 4];
}

fn is_snow_col(world_xz: vec2<f32>) -> bool {
    let c = vec2<i32>(floor(world_xz)) & vec2<i32>(SIDE - 1);
    return ((rain.snow[c.y / 4][c.y % 4] >> u32(c.x)) & 1u) != 0u;
}

fn wrap_around(p: vec3<f32>, eye: vec3<f32>) -> vec3<f32> {
    return eye + (fract((p - eye) / BOX) - 0.5) * BOX;
}

fn hidden_drop() -> DropVarying {
    return DropVarying(vec4<f32>(0.0, 0.0, -2.0, 1.0), vec2<f32>(0.0), 0.0, 0.0);
}

fn corner_of(v: u32) -> vec2<f32> {
    if v == 0u { return vec2<f32>(0.0, 0.0); }
    if v == 1u { return vec2<f32>(1.0, 0.0); }
    if v == 2u { return vec2<f32>(1.0, 1.0); }
    if v == 3u { return vec2<f32>(0.0, 0.0); }
    if v == 4u { return vec2<f32>(1.0, 1.0); }
    return vec2<f32>(0.0, 1.0);
}

fn project_local(pos: vec3<f32>) -> vec4<f32> {
    return u.view_proj * vec4<f32>(pos - u.eye_time.xyz, 1.0);
}

@vertex
fn vs_rain(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> DropVarying {
    let corner = corner_of(v);
    let q = corner * 2.0 - 1.0;
    let eye = u.eye_time.xyz;
    let world_off = rain.origin.xz;
    let t = u.eye_time.w;

    // 先检查雪花列（与 wgpu 逻辑保持一致）。
    let s_fall = t * SNOW_SPEED * (0.7 + 0.6 * drop_rand(i, 3)) / BOX.y;
    let phase = 6.28318 * drop_rand(i, 5);
    let sway = vec3<f32>(sin(t * 0.9 + phase), 0.0, cos(t * 0.7 + phase)) * 0.35;
    let sp = wrap_around(
        vec3<f32>(drop_rand(i, 0), drop_rand(i, 1) - fract(s_fall), drop_rand(i, 2)) * BOX + sway,
        eye,
    );
    let sp_xz = sp.xz + world_off;
    if is_snow_col(sp_xz) || rain.origin.w > 0.5 {
        let low = cover_ground(sp_xz);
        if sp.y < low + SNOW_SIZE {
            return hidden_drop();
        }
        let toward = sp - eye;
        let far = length(toward.xz);
        let size = max(SNOW_SIZE * (0.7 + 0.6 * drop_rand(i, 6)), length(toward) * 0.0012);
        let right = normalize(cross(toward, vec3<f32>(0.0, 1.0, 0.0)) + vec3<f32>(1e-4, 0.0, 0.0));
        let up = normalize(cross(right, toward));
        let at = sp + (right * q.x + up * q.y) * size;
        let fade = smoothstep(0.4, 1.5, far) * (1.0 - smoothstep(9.0, 12.8, far));
        return DropVarying(project_local(at), q, fade, 2.0);
    }

    // 每 5 个实例中 1 个作为地面溅水。
    if i % 5u == 0u {
        let turn = t / SPLASH_SEC + drop_rand(i, 4);
        let k = (i32(floor(turn)) % 1024) * 2 + 16;
        let rp = wrap_around(vec3<f32>(drop_rand(i, k), 0.0, drop_rand(i, k + 1)) * BOX, eye);
        let low = cover_ground(rp.xz + world_off);
        let far = length(rp.xz - eye.xz);
        if low > 1e8 || low < eye.y - 15.0 || low > eye.y + 0.5 {
            return hidden_drop();
        }
        let age = fract(turn);
        let size = 0.03 + 0.11 * age;
        let at = vec3<f32>(rp.x + q.x * size, low + 0.02 + far * 0.002, rp.z + q.y * size);
        let fade = (1.0 - age) * (1.0 - smoothstep(7.0, 12.0, far));
        return DropVarying(project_local(at), q, fade, 1.0);
    }

    // 普通降雨斜条带。
    let fall = t * RAIN_SPEED * (0.85 + 0.3 * drop_rand(i, 3)) / BOX.y;
    var p = wrap_around(
        vec3<f32>(drop_rand(i, 0), drop_rand(i, 1) - fract(fall), drop_rand(i, 2)) * BOX,
        eye,
    );
    let slant = vec3<f32>(rain.info.y, 1.0, rain.info.z);
    p = wrap_around(vec3<f32>(p.x + slant.x * p.y, p.y, p.z + slant.z * p.y), eye);
    let low = cover_ground(p.xz + world_off);
    if p.y + RAIN_LEN <= low {
        return hidden_drop();
    }
    let along = max(corner.y, (low - p.y) / RAIN_LEN);
    let toward = p - eye;
    let far = length(toward.xz);
    let thin = RAIN_HALF_W * max(rain.info.w, 0.5);
    let wide = max(thin, length(toward) * 0.0009);
    let side = normalize(cross(toward, slant) + vec3<f32>(1e-4, 0.0, 0.0));
    let at = p + slant * along * RAIN_LEN + side * q.x * wide;
    let fade = smoothstep(0.5, 1.6, far) * (1.0 - smoothstep(8.0, 12.8, far)) * (thin / wide);
    return DropVarying(project_local(at), vec2<f32>(q.x, along), fade, 0.0);
}

@fragment
fn fs_rain(in: DropVarying) -> WeatherOut {
    let rain_amt = clamp(rain.info.x, 0.0, 1.0);
    let day = clamp(u.sun_dir.w, 0.18, 1.0);
    if in.shape > 1.5 {
        let r = length(in.at);
        let alpha = smoothstep(1.0, 0.2, r) * in.fade * rain_amt * 0.78;
        if alpha < 0.01 { discard; }
        let col = mix(vec3<f32>(0.62, 0.68, 0.78), vec3<f32>(0.94, 0.96, 1.0), day);
        return WeatherOut(vec4<f32>(col, alpha), vec2<f32>(0.0));
    }
    if in.shape > 0.5 {
        let r = length(in.at);
        let ring = smoothstep(0.45, 0.72, r) * (1.0 - smoothstep(0.75, 1.0, r));
        let alpha = ring * in.fade * rain_amt * 0.42;
        if alpha < 0.01 { discard; }
        return WeatherOut(vec4<f32>(vec3<f32>(0.78, 0.86, 0.95) * day, alpha), vec2<f32>(0.0));
    }
    let edge = 1.0 - abs(in.at.x);
    let tip = smoothstep(0.0, 0.2, in.at.y) * smoothstep(1.0, 0.72, in.at.y);
    let alpha = edge * tip * in.fade * rain_amt * 0.55;
    if alpha < 0.01 { discard; }
    let col = mix(vec3<f32>(0.50, 0.58, 0.70), vec3<f32>(0.78, 0.86, 0.96), day);
    return WeatherOut(vec4<f32>(col, alpha), vec2<f32>(0.0));
}
