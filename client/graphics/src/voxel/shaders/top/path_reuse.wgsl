// 每个主视图像素只分享给下一帧的自己。两张整型贴图存储端点、表面签名、线性受光和抽样校正。
@group(1) @binding(18) var old_path_points: texture_2d<u32>;
@group(1) @binding(19) var old_path_light: texture_2d<u32>;
@group(1) @binding(20) var<storage, read> path_part_boxes: array<vec4<f32>>;

struct PathLobe { start: vec3<f32>, alpha: f32, wide: f32, most: f32 }
struct PathSample {
    end: vec3<f32>, // 相对相机所在格的角，平面轴上的坐标为整数
    face: u32,
    light: vec3<f32>, // 当前像素的亮度上限在重用时重新应用
    factor: f32, // 蓄水池选中后，原始候选对平均值的概率校正
    layer: u32, // 0、1 为原射线层，2 来自两个原射线层的加权抽样
}
const NO_PATH = PathSample(vec3(0.), 0u, vec3(0.), 0., 0u);

var<private> fresh_path: PathSample;
var<private> new_path_points: vec4<u32>;
var<private> new_path_light: vec4<u32>;

struct PathPixel {
    @location(0) color: vec4<f32>,
    @location(1) points: vec4<u32>,
    @location(2) light: vec4<u32>,
};

@fragment fn path_light_fs(@builtin(position) at: vec4<f32>) -> PathPixel {
    let color = shade_pixel(at);
    return PathPixel(color, new_path_points, new_path_light);
}

fn path_hash(bits: u32) -> u32 {
    var x = bits ^ (bits >> 16u);
    x *= 0x7feb352du;
    x ^= x >> 15u;
    x *= 0x846ca68bu;
    return x ^ (x >> 16u);
}

fn path_random(p: vec2<i32>) -> f32 {
    let n = path_hash(u32(p.x) ^ path_hash(u32(p.y)) ^ (u32(tracing.turn) * 0x9e3779b9u));
    return f32(n >> 8u) * (1. / 16777216.);
}

fn save_path(s: PathSample, start: vec3<f32>, surface: u32) {
    if s.factor <= 0. { return; }
    new_path_points = vec4(
        pack2x16float(start.xy), pack2x16float(vec2(start.z, s.end.x)),
        pack2x16float(s.end.yz), surface);
    let factor = u32(round(log2(s.factor) * 64. + 65.));
    let flags = factor | (s.face << 11u) | (s.layer << 14u);
    new_path_light = vec4(
        pack2x16float(vec2(s.light.r, 0.)), pack2x16float(vec2(s.light.g, 0.)),
        pack2x16float(vec2(s.light.b, 0.)), flags);
}

fn remember_path(met: Met, light: vec3<f32>) {
    if mover_brushed || met.metal > 0.5 || any(abs(met.hit) > vec3(32.)) { return; }
    let cell = grid_cell(met.cell);
    if (cell & (GRID_LEAFY | GRID_LAMP_ONLY)) != 0u { return; }
    let sky = (grid_cell(met.cell + vec3<i32>(met.side)) >> 16u) & 15u;
    if any_movers() && sky > 5u { return; }
    // 半精度存储会移动端点，拒绝格边以免落进另一块或贴图接缝。
    let edge = (1. - abs(met.side)) * abs(fract(met.hit) - 0.5);
    if max(edge.x, max(edge.y, edge.z)) >= 0.45 { return; }
    fresh_path = PathSample(met.hit, face_from(met.side), light, 1., 0u);
}

// 从一像素在首交点的投影范围求可接受的重接位移。接缝和轮廓用几何贴图筛除。
fn surface_footprint(face: vec3<f32>, to: vec3<f32>, v: vec3<f32>, p: vec2<i32>, size: vec2<i32>) -> f32 {
    if any(p <= vec2(0)) || any(p >= size - 1) || dot(face, v) < 0.5 { return 0.; }
    let albedo = textureLoad(albedo_map, p, 0);
    let material = textureLoad(material_map, p, 0);
    if albedo.a * 255. + 0.5 >= f32(BRUSH_TURNED) || material.w > 0. { return 0.; }
    let offsets = array<vec2<i32>, 4>(vec2(-1, 0), vec2(1, 0), vec2(0, -1), vec2(0, 1));
    let step = max(length(lens.right.xyz) / f32(size.x), length(lens.down.xyz) / f32(size.y));
    let footprint = max(0.004, min(0.12, on_screen(to).z * step / dot(face, v)));
    for (var k = 0u; k < 4u; k++) {
        let q = p + offsets[k];
        let d = textureLoad(depth_map, q, 0);
        let there = from_eye((vec2<f32>(q) + 0.5) / vec2<f32>(size), d);
        if d >= 1. || abs(dot(face, there - to)) > max(0.004, footprint * 0.2)
            || any(textureLoad(material_map, q, 0) != material)
            || textureLoad(albedo_map, q, 0).a != albedo.a { return 0.; }
    }
    return footprint;
}

fn read_path(p: vec2<i32>, surface: u32, footprint: f32, lobe: PathLobe, s: Skin, v: vec3<f32>, face: vec3<f32>) -> PathSample {
    if any(vec2<i32>(textureDimensions(old_path_light)) <= p) { return NO_PATH; }
    let flags = textureLoad(old_path_light, p, 0);
    let weight = flags.w & 2047u;
    if weight == 0u { return NO_PATH; }
    let factor = exp2((f32(weight) - 65.) / 64.);
    let points = textureLoad(old_path_points, p, 0);
    if points.w != surface { return NO_PATH; }
    let mix_pair = unpack2x16float(points.y);
    let previous_start = vec3(unpack2x16float(points.x), mix_pair.x);
    if distance(previous_start, lobe.start) > footprint { return NO_PATH; }

    let end = vec3(mix_pair.y, unpack2x16float(points.z));
    let side = normal_of((flags.w >> 11u) & 7u);
    let span = end - fract(g.eye_time.xyz) - lobe.start;
    let reach = length(span);
    if reach <= max(0.35, 8. * footprint) || reach + 0.02 >= tracing.reach { return NO_PATH; }
    let ray = span / reach;
    let previous_span = span + lobe.start - previous_start;
    // 只用接近恒等的重接。压住方向及距离变化，限制两帧立体角差异。
    if dot(ray, normalize(previous_span)) < 0.9998 || abs(length(previous_span) - reach) > reach * 0.025 {
        return NO_PATH;
    }
    let halfvec = normalize(v + ray);
    if dot(ray, face) < 0.04 || dot(ray, side) >= -0.25
        || dot(halfvec, s.n) < inverseSqrt(1. + 9. * lobe.alpha * lobe.alpha) { return NO_PATH; }

    // 斜落在次交点的反射锥覆盖必须比主命中足迹大，避免高密度的小锥移到旧端点。
    let bounce_footprint = reach * lobe.alpha * inverseSqrt(-dot(ray, side));
    if bounce_footprint < 2. * footprint { return NO_PATH; }

    // 核实重连线之前全部是空格，且首先进的是同一实心格的同一面。
    // 复杂盒子、镂空方块、未就绪区块、活动模型均交回原始追踪。
    let seen = mover_ahead(lobe.start, ray, lobe.wide, reach + 0.02);
    if mover_brushed || seen.body.t >= 0. { return NO_PATH; }
    if path_part_at(lobe.start, end - fract(g.eye_time.xyz))
        || !path_visible(lobe.start, ray, reach, end, side) { return NO_PATH; }
    let cell = vec3<i32>(floor(g.eye_time.xyz)) + vec3<i32>(floor(end - side * 0.02));
    let sky = (grid_cell(cell + vec3<i32>(side)) >> 16u) & 15u;
    if any_movers() && sky > 5u { return NO_PATH; }
    let light = vec3(unpack2x16float(flags.x).x, unpack2x16float(flags.y).x, unpack2x16float(flags.z).x);
    return PathSample(end, (flags.w >> 11u) & 7u, light, factor, (flags.w >> 14u) & 3u);
}

fn path_trace(s: Skin, face: vec3<f32>, v: vec3<f32>, pixel: vec2<f32>, lobe: PathLobe, layer: u32) -> Traced {
    fresh_path = NO_PATH;
    var ray = above(reflect(-v, scattered(s.n, lobe.alpha * MOVER_SPREAD, pixel, f32(layer), 2.)), face, true);
    let seen = mover_ahead(lobe.start, ray, lobe.wide, tracing.reach);
    if seen.body.t < 0. { ray = above(reflect(-v, scattered(s.n, lobe.alpha, pixel, f32(layer), 2.)), face, true); }
    let there = seen.body.t;
    let met = walk_grid(lobe.start, ray, lobe.wide, select(tracing.reach, there, there >= 0.), NO_LAMP);
    let block = met.end == MET_BLOCK && !met.unsure;
    if there >= 0. && !(block && dot(met.hit - fract(g.eye_time.xyz) - lobe.start, ray) < there) {
        let color = body_light(seen.body, lobe.start, ray, seen.shown);
        return Traced(path_clamp(color, lobe.most), 1., 0.);
    }
    if met.unsure { return Traced(vec3(0.), 0., 0.); }
    if !block { return Traced(vec3(0.), 0., select(0., 1., met.end == MET_NOTHING)); }
    let base = vec3<i32>(floor(g.eye_time.xyz));
    let light = grid_light(base, met.cell + vec3<i32>(met.side), met.side, ray, met);
    if !path_part_at(lobe.start, met.hit - fract(g.eye_time.xyz)) { remember_path(met, light); }
    fresh_path.layer = layer;
    return Traced(path_clamp(light, lobe.most), 1., 0.);
}

fn path_clamp(light: vec3<f32>, most: f32) -> vec3<f32> {
    return light * min(1., most / max(bright_of(light), 1e-4));
}

fn path_lobe(s: Skin, face: vec3<f32>, to: vec3<f32>, v: vec3<f32>, _pixel: vec2<f32>, lobe: PathLobe) -> Traced {
    if s.metal < 0.9 || s.thin > 0. || tracing.turn == 0. || lens.planes.z != 0.
        || any(abs(lobe.start) > vec3(24.)) { return Traced(vec3(0.), -1., 0.); }
    let p = vec2<i32>(sun_pixel);
    let pixel = pixel_of(to);
    let size = vec2<i32>(textureDimensions(depth_map));
    let footprint = surface_footprint(face, to, v, p, size);
    if footprint <= 0. || path_part_at(to, to) || on_mover(to) { return Traced(vec3(0.), -1., 0.); }
    let surface = path_hash(pack4x8unorm(textureLoad(albedo_map, p, 0)))
        ^ path_hash(pack4x8unorm(textureLoad(material_map, p, 0)))
        ^ path_hash(pack2x16unorm(textureLoad(shape_map, p, 0).xy));
    let dice = path_random(p);
    var past = NO_PATH;
    // 分散刷新时间，防止整面同时进入同一批射线。
    if dice >= 0.25 { past = read_path(p, surface, footprint, lobe, s, v, face); }
    let alternate = u32(dice >= 0.625);
    let layer = select(alternate, 1u - min(past.layer, 1u), past.factor > 0. && past.layer < 2u);
    let first = path_trace(s, face, v, pixel, lobe, layer);
    let first_path = fresh_path;
    // 命中同一小片区域的路径不叠加，历史也不会写回历史。
    let duplicate = first_path.factor > 0. && first_path.face == past.face
        && distance(first_path.end, past.end) < max(0.04, footprint * 2.);
    if past.factor > 0. && !duplicate && !mover_brushed && first_path.factor > 0. {
        save_path(first_path, lobe.start, surface);
        return Traced((first.light + path_clamp(past.light, lobe.most) * past.factor) * 0.5, 1., 0.);
    }

    let second = path_trace(s, face, v, pixel, lobe, 1u - layer);
    if first_path.factor > 0. && fresh_path.factor > 0. && !mover_brushed {
        let a = max(1e-3, bright_of(first.light));
        let b = max(1e-3, bright_of(second.light));
        let total = a + b;
        // 只给未来一帧抽样。本帧已算完两条路径，直接使用平均避免增加噪声。
        let choose_first = path_random(p + vec2(569, 191)) * total < a;
        var chosen = fresh_path;
        if choose_first { chosen = first_path; }
        chosen.factor = total / (2. * select(b, a, choose_first));
        chosen.layer = 2u;
        save_path(chosen, lobe.start, surface);
    }
    return Traced((first.light + second.light) * 0.5, (first.found + second.found) * 0.5, (first.open + second.open) * 0.5);
}


// 只验证线段的可见性。已知空的区块和小块可以跨过，不查询盒子或采样材质。
fn path_visible(start: vec3<f32>, ray: vec3<f32>, reach: f32, end: vec3<f32>, face: vec3<f32>) -> bool {
    let base = vec3<i32>(floor(g.eye_time.xyz));
    let endpoint = base + vec3<i32>(floor(end - face * 0.02));
    let origin = start + fract(g.eye_time.xyz);
    let dir = select(ray, vec3(1e-5), abs(ray) < vec3(1e-5));
    let inv = 1. / dir;
    let ahead = vec3<f32>(dir > vec3(0.));
    var t = 0.;
    var side = vec3(0.);
    for (var i = 0; i < i32(tracing.steps); i++) {
        let at = base + vec3<i32>(floor(origin + dir * (t + 0.0015)));
        let chunk = at >> vec3<u32>(4u);
        let slot = grid_slots[grid_slot(chunk)];
        if any(slot.chunk != chunk) || slot.mask.w == 0u { return false; }
        var size = 16;
        if slot.filled != 0 {
            let q = vec3<u32>(at & vec3<i32>(15)) >> vec3<u32>(2u);
            let bit = q.x + q.z * 4u + q.y * 16u;
            size = 4;
            if (slot.mask[bit >> 5u] & (1u << (bit & 31u))) != 0u {
                size = 1;
                let cell = grid_cell(at);
                if (cell & 0xffffu) != 0u {
                    return all(at == endpoint) && all(side == face) && abs(t - reach) <= 0.02
                        && (cell & (GRID_LEAFY | GRID_LAMP_ONLY)) == 0u;
                }
            }
        }
        let low = vec3<f32>((at & vec3<i32>(-size)) - base);
        let each = (low + ahead * f32(size) - origin) * inv;
        t = max(min(each.x, min(each.y, each.z)), t);
        if t > reach + 0.02 { return false; }
        side = -sign(dir) * vec3<f32>(each <= vec3(t));
        if side.y != 0. { side = vec3(0., side.y, 0.); }
        else if side.x != 0. { side = vec3(side.x, 0., 0.); }
    }
    return false;
}

// 机器部件的盒子只用于拒绝历史，不改变原有的体素反射交点。
// 端点相同则检查接收面；有长度时检查整个连接段。
fn path_part_at(start: vec3<f32>, end: vec3<f32>) -> bool {
    let count = u32(path_part_boxes[0].x);
    if count == 0u { return false; }
    let p = start + g.eye_time.xyz;
    let delta = end - start;
    let parallel = abs(delta) < vec3(1e-6);
    let inv = 1. / select(delta, vec3(1e-6), parallel);
    // 留出端点压缩、坐标变换和子像素抖动的余量。
    let pad = 0.04 + 0.002 * max(length(start), length(end));
    for (var i = 0u; i < count; i++) {
        let low = path_part_boxes[1u + 2u * i].xyz - pad;
        let high = path_part_boxes[2u + 2u * i].xyz + pad;
        if any(parallel & ((p < low) | (p > high))) { continue; }
        let a = (low - p) * inv;
        let b = (high - p) * inv;
        let enter = select(min(a, b), vec3(-1.), parallel);
        let leave = select(max(a, b), vec3(2.), parallel);
        if max(max(enter.x, enter.y), max(enter.z, 0.)) <= min(min(leave.x, leave.y), min(leave.z, 1.)) {
            return true;
        }
    }
    return false;
}
