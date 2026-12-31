// 日月类：眩光和鬼影。可见比例为 0 时结果精确为 0。

// 太亮的光源往里压：正午也糊不满画面。
fn source_light(i: u32) -> vec3<f32> {
    let c = u.color[i].rgb;
    let seen = textureLoad(visibility_map, vec2<i32>(i32(i), 0), 0).r;
    return c * seen * u.at[i].w / (1.0 + luma(c) * exposure() / 4.0);
}

@fragment fn flare(in: Screen) -> @location(0) vec4<f32> {
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < 2u; i++) {
        let light = source_light(i);
        if all(light == vec3<f32>(0.0)) { continue; }
        let v = (in.uv - u.at[i].xy) * vec2<f32>(u.view.x, 1.0);
        let d = length(v);
        let a = atan2(v.y, v.x + 1e-6);
        let core = 0.2 * exp(-pow(d / (u.at[i].z * 1.5 + 0.012), 2.0));
        let tail = 0.05 / (1.0 + pow(d / 0.07, 2.0));
        // 几组不同疏密的起伏叠成柔和射线；角频率取整数，绕一圈接得上。
        let ray = 0.5 + 0.22 * sin(6.0 * a + 1.1) + 0.17 * sin(11.0 * a + 4.0)
            + 0.11 * sin(19.0 * a + 2.2);
        let rays = 0.05 * pow(ray, 3.0) * exp(-d / 0.16) * smoothstep(0.0, 0.05, d);
        sum += light * (core + (tail + rays) * exp(-d / 0.7));
    }
    return vec4<f32>(sum * u.a.x, 0.0);
}

const GHOSTS: u32 = 7u;

struct Ghost {
    @builtin(position) pos: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) size: f32,
    @location(2) @interpolate(flat) light: vec3<f32>,
}

@vertex fn ghost_quad(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> Ghost {
    // 在“光源—画面中心”连线上的位置（1 是光源自己）、大小、镀膜颜色、浓淡。
    var along = array<f32, 7>(-1.25, -0.78, -0.46, -0.17, 0.27, 0.58, 1.45);
    var size = array<f32, 7>(0.115, 0.05, 0.078, 0.022, 0.033, 0.062, 0.17);
    var tint = array<vec3<f32>, 7>(
        vec3<f32>(0.45, 0.7, 1.0), vec3<f32>(1.0, 0.72, 0.4), vec3<f32>(0.55, 1.0, 0.7),
        vec3<f32>(1.0, 0.55, 0.65), vec3<f32>(0.75, 0.62, 1.0), vec3<f32>(0.5, 0.9, 1.0),
        vec3<f32>(1.0, 0.85, 0.55));
    var gain = array<f32, 7>(0.016, 0.028, 0.019, 0.04, 0.026, 0.017, 0.009);
    let g = n % GHOSTS;
    let i = n / GHOSTS;
    let sky = u.at[i];
    // 光源越靠画面边缘越弱。
    let off = abs(sky.xy - 0.5) * 2.0;
    let fade = 1.0 - smoothstep(0.35, 1.15, max(off.x, off.y));
    let light = source_light(i) * tint[g] * gain[g] * fade * u.a.y;
    // 两个三角形拼一个方块。
    var quad = array<u32, 6>(0u, 1u, 2u, 2u, 1u, 3u);
    let q = quad[v];
    let corner = vec2<f32>(f32(q & 1u), f32(q >> 1u)) * 2.0 - 1.0;
    let local = corner * size[g] * 1.2;
    let center = 0.5 + (sky.xy - 0.5) * along[g];
    let uv = center + local / vec2<f32>(u.view.x, 1.0);
    var pos = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    // 没光就收成一点，不白铺像素。
    if all(light == vec3<f32>(0.0)) { pos = vec4<f32>(0.0, 0.0, 0.0, 1.0); }
    return Ghost(pos, local, size[g], light);
}

// 圆角正六边形的有向距离，r 是中心到边。
fn aperture(v: vec2<f32>, r: f32, round: f32) -> f32 {
    let sector = 1.0471976;
    let turned = atan2(v.y, v.x + 1e-7) + 0.26 + 6.2831853;
    let a = turned - sector * floor(turned / sector) - sector * 0.5;
    let q = length(v) * vec2<f32>(cos(a), abs(sin(a)));
    let flat_r = r - round;
    let half_edge = flat_r * 0.57735;
    let d = select(length(q - vec2<f32>(flat_r, half_edge)), q.x - flat_r, q.y <= half_edge);
    return d - round;
}

@fragment fn ghost(in: Ghost) -> @location(0) vec4<f32> {
    let soft = max(fwidth(in.local.y), in.size * 0.07);
    var shade = vec3<f32>(0.0);
    for (var c = 0; c < 3; c++) {
        // 三色大小略有出入，边缘带一点色差。
        let r = in.size * (1.035 - 0.035 * f32(c));
        let d = aperture(in.local, r, r * 0.28);
        let body = 1.0 - smoothstep(-soft, soft, d);
        let rim = exp(-pow((d + soft) / soft, 2.0));
        shade[c] = body * (0.55 + 0.45 * smoothstep(0.0, r, length(in.local))) + 0.5 * rim * body;
    }
    return vec4<f32>(in.light * shade, 0.0);
}
