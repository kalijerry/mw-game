// 每个 2×2 组只有左上片元访问自己的槽。槽只保存本帧新追出的真实命中。
const HIT_REUSE = true;

struct HitCandidate {
    stamp: u32,
    receiver: u32,
    endpoint: u32,  // 相对视点所在格的有符号三轴偏移和命中面
    cell: u32,      // 完整的体素材质、形状标志和照明位
    offset: u32,    // 格内坐标，每轴 10 位
    color: u32,     // 贴图原色及发光标记，打光始终用当前帧
    origin: u32,    // 旧射线的起点，相对接收面足迹锚点
}
struct HitHistory {
    stamp: u32,
    count: u32,
    eligible: atomic<u32>,
    accepted: atomic<u32>,
    replaced: atomic<u32>,
    items: array<HitCandidate>,
}
@group(1) @binding(18) var<storage, read_write> hit_history: HitHistory;

var<private> hit_footprint: u32;
var<private> hit_anchor: vec3<f32>;
var<private> hit_stable: bool;

fn hit_hash(h: u32, v: u32) -> u32 {
    return (h ^ v) * 16777619u;
}

// 同像素在抖动后仍应落在同一片面。先用几何贴图拒绝接缝，再比较
// 四分之一格足迹、面编号、纹理色、法线与反射材质。
fn hit_receiver(to: vec3<f32>, shape: vec2<f32>, mat: vec4<f32>, shown: vec4<f32>) {
    let geometry = vec3(shape, shown.a * 255.);
    let span = fwidthFine(to);
    let bend = fwidthFine(geometry);
    let p = vec2<u32>(sun_pixel);
    hit_stable = hit_history.stamp > 0u && all((p & vec2(1u)) == vec2(0u)) && mat.w <= 0. && u32(shown.a * 255. + 0.5) != LOFTY
        && max(span.x, max(span.y, span.z)) <= 0.35 && dot(bend, vec3(1.)) < 0.15;
    if !hit_stable { return; }
    let point = floor((to + fract(g.eye_time.xyz)) * 4. + 0.5);
    hit_anchor = point * 0.25 - fract(g.eye_time.xyz);
    let anchor = bitcast<vec3<u32>>(vec3<i32>(point));
    let normal = pack4x8unorm(vec4(shape, mat.xy));
    var h = hit_hash(2166136261u, anchor.x);
    h = hit_hash(h, anchor.y);
    h = hit_hash(h, anchor.z);
    h = hit_hash(h, pack4x8unorm(shown));
    hit_footprint = hit_hash(h, normal);
}

fn hit_face(face: u32) -> vec3<f32> {
    let side = select(1., -1., (face & 1u) != 0u);
    return vec3(f32(face < 2u), f32(face >= 2u && face < 4u), f32(face >= 4u)) * side;
}

fn hit_pack(v: vec3<f32>) -> u32 {
    let q = vec3<u32>(round(clamp(v, vec3(0.), vec3(1.)) * 1023.));
    return q.x | (q.y << 10u) | (q.z << 20u);
}

fn hit_unpack(v: u32) -> vec3<f32> {
    return vec3<f32>((vec3(v) >> vec3(0u, 10u, 20u)) & vec3(1023u)) / 1023.;
}

fn hit_ray(s: Skin, face: vec3<f32>, v: vec3<f32>, pixel: vec2<f32>, layer: f32, alpha: f32) -> vec3<f32> {
    return above(reflect(-v, scattered(s.n, alpha, pixel, layer, 2.)), face, true);
}

fn hit_wrote(slot: u32, stamp: u32, layer: f32, ray: vec3<f32>, start: vec3<f32>, wide: f32, seen: BodySeen) -> Traced {
    // 沿用普通路径的动态模型优先级；有动态命中或擦过就不写入缓存。
    let there = seen.body.t;
    let met = walk_grid(start, ray, wide, select(tracing.reach, there, there >= 0.), NO_LAMP);
    let block = met.end == MET_BLOCK && !met.unsure;
    if there >= 0. && !(block && dot(met.hit - fract(g.eye_time.xyz) - start, ray) < there) {
        return Traced(body_light(seen.body, start, ray, seen.shown), 1., 0.);
    }
    if met.unsure { return Traced(vec3(0.), 0., 0.); }
    if met.end != MET_BLOCK { return Traced(vec3(0.), 0., f32(met.end == MET_NOTHING)); }
    let base = vec3<i32>(floor(g.eye_time.xyz));
    let side = vec3<i32>(met.side);
    let part = vec3<i32>(floor(met.hit - met.side * 0.001));
    let voxel = base + part;
    let cell = grid_cell(voxel);
    let shaped = (cell & GRID_SHAPED) == GRID_SHAPED;
    let lamp = !shaped && (cell & GRID_LAMP_ONLY) != 0u;
    let outer_light = lamp || (shaped && ((cell >> 16u) & 0xffu) != 0u);
    let center = voxel - select(vec3(0), side, outer_light);
    let local = met.hit - vec3<f32>(part);
    let origin = start - hit_anchor + 0.5;
    if !mover_brushed && there < 0. && all(origin >= vec3(0.)) && all(origin <= vec3(1.))
        && (cell & 0xffffu) != 0u && all(center == met.cell)
        && all(part >= vec3(-128)) && all(part <= vec3(127))
        && all(local >= vec3(-0.001)) && all(local <= vec3(1.001))
        && dot(met.side, met.side) == 1. && !grid_waiting(voxel)
    {
        let q = vec3<u32>(part + 128);
        let endpoint = q.x | (q.y << 8u) | (q.z << 16u) | (face_from(met.side) << 24u) | (u32(layer) << 27u);
        let color = pack4x8unorm(vec4(met.shown, f32(met.glow) / 255.));
        hit_history.items[slot] = HitCandidate(stamp, hit_footprint, endpoint, cell, hit_pack(local), color, hit_pack(origin));
    }
    return Traced(grid_light(base, met.cell + side, met.side, ray, met), 1., 0.);
}

struct HitLayer { sample: Traced, layer: f32 }
const NO_HIT_LAYER = HitLayer(Traced(vec3(0.), 0., 0.), -1.);

fn hit_read(slot: u32, stamp: u32, start: vec3<f32>, wide: f32) -> HitLayer {
    let previous = hit_history.items[slot];
    if previous.stamp != stamp - 1u || previous.receiver != hit_footprint || previous.cell == 0u {
        return NO_HIT_LAYER;
    }
    let part = vec3<i32>((vec3(previous.endpoint) >> vec3(0u, 8u, 16u)) & vec3(255u)) - 128;
    let base = vec3<i32>(floor(g.eye_time.xyz));
    let voxel = base + part;
    let cell = grid_cell(voxel);
    if cell != previous.cell || grid_waiting(voxel) { return NO_HIT_LAYER; }
    let face = hit_face((previous.endpoint >> 24u) & 7u);
    let point = vec3<f32>(part) + hit_unpack(previous.offset);
    let origin = hit_anchor + hit_unpack(previous.origin) - 0.5;
    let delta = point - fract(g.eye_time.xyz) - origin;
    let distance = length(delta);
    if dot(delta, face) >= -0.005 || distance > tracing.reach || length(origin - start) > 0.25 {
        return NO_HIT_LAYER;
    }
    let ray = delta / distance;
    // 原射线的网格路径由严格的网格代次保证，只须检查这一帧的运动包围盒树。
    let mover = mover_ahead(origin, ray, wide, distance + 0.004);
    if mover_brushed || mover.body.t >= 0. { return NO_HIT_LAYER; }
    let shaped = (cell & GRID_SHAPED) == GRID_SHAPED;
    let lamp = !shaped && (cell & GRID_LAMP_ONLY) != 0u;
    let outer_light = lamp || (shaped && ((cell >> 16u) & 0xffu) != 0u);
    let side = vec3<i32>(face);
    let center = voxel - select(vec3(0), side, outer_light);
    let color = unpack4x8unorm(previous.color);
    let metal = select(metal_of(cell), 0., lamp);
    let met = Met(MET_BLOCK, center, face, point, color.rgb, u32(round(color.a * 255.)), metal, false);
    let sample = Traced(grid_light(base, center + side, face, ray, met), 1., 0.);
    return HitLayer(sample, f32((previous.endpoint >> 27u) & 1u));
}

fn hit_history_lobe(s: Skin, face: vec3<f32>, v: vec3<f32>, start: vec3<f32>, pixel: vec2<f32>, alpha: f32, wide: f32, most: f32, phase: f32) -> Traced {
    let stamp = hit_history.stamp;
    if stamp == 0u || !hit_stable || s.rough < 0.15 || s.thin > 0. || dot(face, v) <= 0.2 || mover_brushed {
        return Traced(vec3(0.), -1., 0.);
    }
    let p = vec2<u32>(sun_pixel);
    let row = (textureDimensions(depth_map).x + 1u) / 2u;
    let slot = p.x / 2u + (p.y / 2u) * row;
    if slot >= arrayLength(&hit_history.items) { return Traced(vec3(0.), -1., 0.); }
    let count = hit_history.count != 0u && all((p & vec2(7u)) == vec2(0u));
    if count { atomicAdd(&hit_history.eligible, 1u); }

    // 旧样本只使用相邻一帧，按实际记录的另一层选新样本，避免重复贡献。
    let cached = hit_read(slot, stamp, start, wide);
    let old = cached.sample;
    let scheduled = select(f32((stamp + p.x / 2u + p.y / 2u) & 1u), phase, phase >= 0.);
    let layer = select(scheduled, 1. - cached.layer, old.found > 0.);
    var ray = hit_ray(s, face, v, pixel, layer, alpha * MOVER_SPREAD);
    let seen = mover_ahead(start, ray, wide, tracing.reach);
    if seen.body.t < 0. { ray = hit_ray(s, face, v, pixel, layer, alpha); }
    var fresh = hit_wrote(slot, stamp, layer, ray, start, wide, seen);
    if old.found > 0. && fresh.found + fresh.open > 0. && !mover_brushed {
        if count {
            atomicAdd(&hit_history.accepted, 1u);
            if phase < 0. { atomicAdd(&hit_history.replaced, 1u); }
        }
        // 两个独立层各占一半。裁亮在取平均之前，和完整路径一致。
        fresh.light *= min(1., most / max(bright_of(fresh.light), 1e-4));
        let weight = min(1., most / max(bright_of(old.light), 1e-4));
        return Traced((fresh.light + old.light * weight) * 0.5, (fresh.found + old.found) * 0.5, fresh.open * 0.5);
    }
    // 使用普通轮换条件。另一层有模型或擦过模型时必须完整取样。
    fresh.light *= min(1., most / max(bright_of(fresh.light), 1e-4));
    var other_ray = hit_ray(s, face, v, pixel, 1. - layer, alpha * MOVER_SPREAD);
    let other_seen = mover_ahead(start, other_ray, wide, tracing.reach);
    let both = phase < 0. || fresh.found + fresh.open == 0.
        || mover_brushed || seen.body.t >= 0. || other_seen.body.t >= 0.;
    if !both {
        if PATH_REUSE { path_single = true; }
        return fresh;
    }
    if other_seen.body.t < 0. { other_ray = hit_ray(s, face, v, pixel, 1. - layer, alpha); }
    let other = trace_grid(start, other_ray, wide, other_seen);
    let limit = min(1., most / max(bright_of(other.light), 1e-4));
    return Traced((fresh.light + other.light * limit) * 0.5, (fresh.found + other.found) * 0.5, (fresh.open + other.open) * 0.5);
}
