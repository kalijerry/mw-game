// 缓存相邻静止帧中已经求过值的两条原始射线。采样的起点和终点都不重接。
@group(1) @binding(18) var<storage, read_write> path_cache: array<vec4<u32>>;
struct PathFrame { number: u32, stride: u32, _padding: vec2<u32> }
@group(1) @binding(19) var<uniform> path_frame: PathFrame;

struct PathLobe { start: vec3<f32>, alpha: f32, wide: f32, most: f32 }
const NO_PATH = Traced(vec3(0.), -1., 0.);

// 写入只发生在主打光全屏三角形中，每个像素独占一个地址。
var<private> path_record: bool;
var<private> path_material: vec4<f32>;
var<private> path_shape: vec2<f32>;
var<private> path_mode: u32;
var<private> path_unready: bool;
var<private> path_address: u32;
var<private> path_position: u32;
var<private> path_surface: u32;
var<private> path_metal: u32;
var<private> path_first: Traced;

fn path_check_met(met: Met, mover: f32) {
    if !path_record { return; }
    if met.unsure || mover >= 0. || met.end == MET_LIMIT { path_unready = true; }
    if met.end != MET_BLOCK { return; }
    let base = vec3<i32>(floor(g.eye_time.xyz));
    let cell = base + vec3<i32>(floor(met.hit - met.side * 0.015));
    let air = grid_cell(met.cell + vec3<i32>(met.side));
    // 逐帧软阴影取样、局部几何和镂空表面照常刷新。
    let sunlight = ((air >> 16u) & 15u) > 5u && dot(g.sun.xyz, met.side) > 0.;
    if sunlight || (grid_cell(cell) & GRID_SHAPED) != 0u { path_unready = true; }
}

fn path_capture(one: Traced, layer: f32, most: f32) {
    if !path_record || path_unready || mover_brushed { return; }
    // 和当前帧完全相同地逐样本限幅，保存原两条射线在当前帧的估计。
    let clamped = one.light * min(1., most / max(bright_of(one.light), 1e-4));
    if layer == 0. { path_first = Traced(clamped, one.found, one.open); return; }
    let first = path_first;
    if first.found + first.open != 1. || one.found + one.open != 1. { return; }
    let mean = (first.light + clamped) * 0.5;
    let flags = (path_frame.number << 7u) | (path_metal << 2u) | u32(first.found + one.found);
    path_cache[path_address] = vec4(pack2x16float(mean.rg),
        pack2x16float(vec2(mean.b, 0.)) | (flags << 16u), path_position, path_surface);
}

fn path_lobe(s: Skin, face: vec3<f32>, to: vec3<f32>, v: vec3<f32>, pixel: vec2<f32>, lobe: PathLobe) -> Traced {
    if s.metal < 0.9 || s.thin > 0. || tracing.turn == 0. || dot(face, v) < 0.35
        || any(abs(to) >= vec3(31.)) { return NO_PATH; }
    let p = vec2<u32>(sun_pixel);
    let tile = p / 16u;
    // 9 与镜头和倒影的相位周期互质。逐块分散，最多只复用紧邻的一帧。
    let phase = (path_frame.number + tile.x * 5u + tile.y * 7u) % 9u;
    let reuse = (phase & 1u) != 0u;
    if phase == 8u { return NO_PATH; }
    let material = path_material;
    let mode = path_mode;
    if mode > BRUSH_FACE || material.w > 0. { return NO_PATH; }
    let axis = abs(face);
    let world = to + fract(g.eye_time.xyz);
    // 抖动后的来源仍须落在同一个格内的同一平面，避开贴图边与剪影。
    let edge = (1. - axis) * abs(fract(world) - 0.5);
    if any(edge >= vec3(0.44)) { return NO_PATH; }
    let tangent = select(to.xz, to.yz, axis.x > 0.5);
    let across = select(tangent, to.xy, axis.z > 0.5);
    let step = max(length(lens.right.xyz) / f32(path_frame.stride),
        length(lens.down.xyz) / f32(textureDimensions(depth_map).y));
    let footprint = length(to) * step / dot(face, v);
    // 镜头和接收平面不动，抖动移动不到两个像素。足迹太大时不使用周期编码。
    if footprint > 0.08 { return NO_PATH; }
    let a = vec2<u32>(round(fract(across * 0.5) * 1024.)) & vec2(1023u);
    let plane = u32(round(dot(to, axis) * 64. + 2048.));
    let position = a.x | (a.y << 10u) | (plane << 20u);
    let normal = vec2<u32>(round(path_shape * 1023.));
    let brush = mode == BRUSH_FACE;
    let metal = u32(round(s.metal * 255.)) - 229u;
    let surface = normal.x | (normal.y << 10u) | (u32(round(material.x * 255.)) << 20u)
        | (face_from(face) << 28u) | (u32(brush) << 31u);
    let index = p.x + p.y * path_frame.stride;
    if reuse {
        let cached = path_cache[index];
        let flags = cached.y >> 16u;
        let when = flags >> 7u;
        if when != 0u && when + 1u == path_frame.number && cached.w == surface
            && ((flags >> 2u) & 31u) == metal && cached.z >> 20u == plane {
            let old = vec2(cached.z & 1023u, (cached.z >> 10u) & 1023u);
            let wrap = (a - old) & vec2(1023u);
            let delta = vec2<f32>(min(wrap, 1024u - wrap)) / 512.;
            // 加上两次量化的最大误差，并限制在主命中点的投影足迹内。
            if all(delta + 1. / 512. <= vec2(min(0.075, 1.5 * footprint + 1. / 512.))) {
                let light = vec3(unpack2x16float(cached.x), unpack2x16float(cached.y).x);
                let found = f32(flags & 3u) * 0.5;
                return Traced(light, found, 1. - found);
            }
        }
    } else {
        path_record = true;
        path_unready = false;
        path_address = index;
        path_position = position;
        path_surface = surface;
        path_metal = metal;
    }
    return NO_PATH;
}
