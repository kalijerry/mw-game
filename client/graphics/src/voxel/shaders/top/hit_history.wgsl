// 每个 2×2 组只有左上片元访问自己的槽。槽只保存本帧新追出的真实命中。
const HIT_REUSE = true;

struct HitCandidate {
    stamp: u32,
    receiver: u32,
    endpoint: u32,  // 相对视点所在格的有符号三轴偏移和命中面
    cell: u32,      // 完整的体素材质、形状标志和照明位
    offset: u32,    // 格内坐标，每轴 10 位
    color: u32,     // 贴图原色及发光标记，打光始终用当前帧
}
struct HitHistory {
    stamp: u32,
    count: u32,
    eligible: atomic<u32>,
    accepted: atomic<u32>,
    items: array<HitCandidate>,
}
@group(1) @binding(18) var<storage, read_write> hit_history: HitHistory;

var<private> hit_footprint: u32;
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
    let anchor = bitcast<vec3<u32>>(vec3<i32>(floor((to + fract(g.eye_time.xyz)) * 4. + 0.5)));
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

fn hit_wrote(slot: u32, stamp: u32, ray: vec3<f32>, start: vec3<f32>, wide: f32) -> Traced {
    let met = walk_grid(start, ray, wide, tracing.reach, NO_LAMP);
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
    if (cell & 0xffffu) != 0u && all(center == met.cell)
        && all(part >= vec3(-128)) && all(part <= vec3(127))
        && all(local >= vec3(-0.001)) && all(local <= vec3(1.001))
        && dot(met.side, met.side) == 1. && !grid_waiting(voxel)
    {
        let q = vec3<u32>(part + 128);
        let endpoint = q.x | (q.y << 8u) | (q.z << 16u) | (face_from(met.side) << 24u);
        let s = vec3<u32>(round(clamp(local, vec3(0.), vec3(1.)) * 1023.));
        let offset = s.x | (s.y << 10u) | (s.z << 20u);
        let color = pack4x8unorm(vec4(met.shown, f32(met.glow) / 255.));
        hit_history.items[slot] = HitCandidate(stamp, hit_footprint, endpoint, cell, offset, color);
    }
    return Traced(grid_light(base, met.cell + side, met.side, ray, met), 1., 0.);
}

fn hit_read(slot: u32, stamp: u32, start: vec3<f32>) -> Traced {
    let previous = hit_history.items[slot];
    if previous.stamp != stamp - 1u || previous.receiver != hit_footprint || previous.cell == 0u {
        return Traced(vec3(0.), 0., 0.);
    }
    let part = vec3<i32>((vec3(previous.endpoint) >> vec3(0u, 8u, 16u)) & vec3(255u)) - 128;
    let base = vec3<i32>(floor(g.eye_time.xyz));
    let voxel = base + part;
    let cell = grid_cell(voxel);
    if cell != previous.cell || grid_waiting(voxel) { return Traced(vec3(0.), 0., 0.); }
    let face = hit_face(previous.endpoint >> 24u);
    let offset = vec3<f32>((vec3(previous.offset) >> vec3(0u, 10u, 20u)) & vec3(1023u)) / 1023.;
    let point = vec3<f32>(part) + offset;
    let delta = point - fract(g.eye_time.xyz) - start;
    if dot(delta, face) >= -0.005 || dot(delta, delta) > tracing.reach * tracing.reach {
        return Traced(vec3(0.), 0., 0.);
    }
    let shaped = (cell & GRID_SHAPED) == GRID_SHAPED;
    let lamp = !shaped && (cell & GRID_LAMP_ONLY) != 0u;
    let outer_light = lamp || (shaped && ((cell >> 16u) & 0xffu) != 0u);
    let side = vec3<i32>(face);
    let center = voxel - select(vec3(0), side, outer_light);
    let color = unpack4x8unorm(previous.color);
    let metal = select(metal_of(cell), 0., lamp);
    let met = Met(MET_BLOCK, center, face, point, color.rgb, u32(round(color.a * 255.)), metal, false);
    return Traced(grid_light(base, center + side, face, normalize(delta), met), 1., 0.);
}

fn hit_history_lobe(s: Skin, face: vec3<f32>, v: vec3<f32>, start: vec3<f32>, pixel: vec2<f32>, alpha: f32, wide: f32, most: f32, phase: f32) -> Traced {
    let stamp = hit_history.stamp;
    if stamp == 0u || !hit_stable || s.rough < 0.15 || s.thin > 0. || dot(face, v) <= 0.2 || any_movers() {
        return Traced(vec3(0.), -1., 0.);
    }
    let p = vec2<u32>(sun_pixel);
    let row = (textureDimensions(depth_map).x + 1u) / 2u;
    let slot = p.x / 2u + (p.y / 2u) * row;
    if slot >= arrayLength(&hit_history.items) { return Traced(vec3(0.), -1., 0.); }
    let count = hit_history.count != 0u && all((p & vec2(7u)) == vec2(0u));
    if count { atomicAdd(&hit_history.eligible, 1u); }

    // 每帧交换内外层。历史严格来自上帧的另一层，同一个样本只借一次。
    let layer = f32((stamp + p.x / 2u + p.y / 2u) & 1u);
    let old = hit_read(slot, stamp, start);
    let ray = above(reflect(-v, scattered(s.n, alpha, pixel, layer, 2.)), face, true);
    var fresh = hit_wrote(slot, stamp, ray, start, wide);
    if old.found > 0. && fresh.found + fresh.open > 0. {
        if count { atomicAdd(&hit_history.accepted, 1u); }
        // 两个独立层各占一半。裁亮在取平均之前，和完整路径一致。
        fresh.light *= min(1., most / max(bright_of(fresh.light), 1e-4));
        let weight = min(1., most / max(bright_of(old.light), 1e-4));
        return Traced((fresh.light + old.light * weight) * 0.5, (fresh.found + old.found) * 0.5, fresh.open * 0.5);
    }
    // 已启用轮换时维持一条预算，缺失或到期的命中不能用于替代另一层。
    let both = phase < 0. || fresh.found + fresh.open == 0.;
    fresh.light *= min(1., most / max(bright_of(fresh.light), 1e-4));
    if !both { return fresh; }
    let other_ray = above(reflect(-v, scattered(s.n, alpha, pixel, 1. - layer, 2.)), face, true);
    let other = trace_grid(start, other_ray, wide, BodySeen(NO_BODY, vec3(0.)));
    let limit = min(1., most / max(bright_of(other.light), 1e-4));
    return Traced((fresh.light + other.light * limit) * 0.5, (fresh.found + other.found) * 0.5, (fresh.open + other.open) * 0.5);
}
