// 每四个 8×8 像素块留一块。到期前只读取上帧追出的真实命中。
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
    let tile = vec2<u32>(sun_pixel) / 8u;
    let block = tile / 2u;
    // 加入组坐标的高位，避免选块和八帧刷新周期重合。每组仍只有一个块持有槽位。
    let owner = block.yx ^ (block >> vec2(2u));
    let owned = all((tile & vec2(1u)) == (owner & vec2(1u)));
    let refresh = (u32(max(tracing.turn, 1.)) - 1u + tile.x * 3u + tile.y * 5u) & 7u;
    let rotating = PATH_REUSE && path_surface && tracing.stable_reflection > 0.;
    hit_stable = hit_history.stamp > 0u && owned && (!rotating || refresh == 0u || refresh == 7u)
        && mat.w <= 0. && u32(shown.a * 255. + 0.5) != LOFTY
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

fn hit_record(slot: u32, layer: f32, met: Met, start: vec3<f32>, there: f32) {
    if met.end != MET_BLOCK || met.unsure || mover_brushed || there >= 0. { return; }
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
    if all(origin >= vec3(0.)) && all(origin <= vec3(1.))
        && (cell & 0xffffu) != 0u && all(center == met.cell)
        && all(part >= vec3(-128)) && all(part <= vec3(127))
        && all(local >= vec3(-0.001)) && all(local <= vec3(1.001))
        && dot(met.side, met.side) == 1. && !grid_waiting(voxel)
    {
        let q = vec3<u32>(part + 128);
        let endpoint = q.x | (q.y << 8u) | (q.z << 16u) | (face_from(met.side) << 24u) | (u32(layer) << 27u);
        let color = pack4x8unorm(vec4(met.shown, f32(met.glow) / 255.));
        hit_history.items[slot] = HitCandidate(hit_history.stamp, hit_footprint, endpoint, cell, hit_pack(local), color, hit_pack(origin));
    }
}

fn hit_counted() -> bool {
    return hit_history.count != 0u && all((vec2<u32>(sun_pixel) & vec2(3u)) == vec2(0u));
}

fn hit_plan(s: Skin, face: vec3<f32>, v: vec3<f32>, phase: f32) -> HitPlan {
    if !hit_stable || s.rough < 0.15 || s.thin > 0. || dot(face, v) <= 0.2 || mover_brushed {
        return NO_HIT_PLAN;
    }
    let p = vec2<u32>(sun_pixel);
    let tile = p / 8u;
    let block = tile / 2u;
    let row = ((textureDimensions(depth_map).x + 15u) / 16u) * 8u;
    let cell = block * 8u + p % vec2(8u);
    let slot = cell.x + row * cell.y;
    if slot >= arrayLength(&hit_history.items) { return NO_HIT_PLAN; }

    // 主线每八帧完整采两层，只在它前一帧存。不轮换的材质按块错开读写帧。
    // 一个槽同帧只能读或写，第二层读取不能看到刚追出的第一层。
    let next_refresh = ((u32(tracing.turn) + tile.x * 3u + tile.y * 5u) & 7u) == 0u;
    let keeps_rotating = PATH_REUSE && path_surface && tracing.stable_reflection > 0.;
    let write_now = select(((hit_history.stamp + block.x + block.y) & 1u) == 0u, next_refresh, keeps_rotating);
    if write_now { return HitPlan(HIT_NO_SLOT, slot, -1.); }
    if phase >= 0. { return NO_HIT_PLAN; }
    if hit_counted() { atomicAdd(&hit_history.eligible, 1u); }
    let stamp = hit_history.items[slot].stamp;
    let receiver = hit_history.items[slot].receiver;
    if stamp != hit_history.stamp - 1u || receiver != hit_footprint { return NO_HIT_PLAN; }
    let previous_layer = f32((hit_history.items[slot].endpoint >> 27u) & 1u);
    return HitPlan(slot, HIT_NO_SLOT, previous_layer);
}

fn hit_read(slot: u32, start: vec3<f32>, wide: f32) -> HitReplay {
    let previous = hit_history.items[slot];
    let part = vec3<i32>((vec3(previous.endpoint) >> vec3(0u, 8u, 16u)) & vec3(255u)) - 128;
    let base = vec3<i32>(floor(g.eye_time.xyz));
    let voxel = base + part;
    let cell = grid_cell(voxel);
    if cell != previous.cell || grid_waiting(voxel) { return NO_HIT_REPLAY; }
    let face = hit_face((previous.endpoint >> 24u) & 7u);
    let point = vec3<f32>(part) + hit_unpack(previous.offset);
    let origin = hit_anchor + hit_unpack(previous.origin) - 0.5;
    let delta = point - fract(g.eye_time.xyz) - origin;
    let distance = length(delta);
    if dot(delta, face) >= -0.005 || distance > tracing.reach || length(origin - start) > 0.25 {
        return NO_HIT_REPLAY;
    }
    let ray = delta / distance;
    // 原射线的网格路径由严格的网格代次保证，只须检查这一帧的运动包围盒树。
    let mover = mover_ahead(origin, ray, wide, distance + 0.004);
    if mover_brushed || mover.body.t >= 0. { return NO_HIT_REPLAY; }
    let shaped = (cell & GRID_SHAPED) == GRID_SHAPED;
    let lamp = !shaped && (cell & GRID_LAMP_ONLY) != 0u;
    let outer_light = lamp || (shaped && ((cell >> 16u) & 0xffu) != 0u);
    let side = vec3<i32>(face);
    let center = voxel - select(vec3(0), side, outer_light);
    let color = unpack4x8unorm(previous.color);
    let metal = select(metal_of(cell), 0., lamp);
    let met = Met(MET_BLOCK, center, face, point, color.rgb, u32(round(color.a * 255.)), metal, false);
    if hit_counted() {
        atomicAdd(&hit_history.accepted, 1u);
        atomicAdd(&hit_history.replaced, 1u);
    }
    return HitReplay(met, ray, true);
}
