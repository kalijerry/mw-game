// 额外灯只用两条遮挡射线：一条给近处强灯，一条按像素的剩余贡献抽签。
const LIGHT_BUDGET = false;
const LAMP_EXPLORATION = 0.06;
const BUDGET_POLISHED_ROUGHNESS = 0.16;

struct LampCandidate {
    index: u32,
    weight: f32,
}

struct LampReservoir {
    total: f32,
    count: u32,
    by_weight: LampCandidate,
    by_count: LampCandidate,
}

fn budget_hash(value: u32) -> u32 {
    var bits = (value ^ (value >> 16u)) * 0x7feb352du;
    bits = (bits ^ (bits >> 15u)) * 0x846ca68bu;
    return bits ^ (bits >> 16u);
}

fn budget_random(value: u32) -> f32 {
    return f32(budget_hash(value) >> 8u) * (1. / 16777216.);
}

fn budget_surface(s: Skin) -> bool {
    // 方向性强的高光和叶片逆光更容易被近似权重低估，保留原查询预算。
    return s.thin <= 0. && s.brush.w <= 0. && s.rough > BUDGET_POLISHED_ROUGHNESS;
}

fn budget_has_candidates(candidates: vec2<u32>, picks: u32) -> bool {
    // 灯表按正亮度紧凑排列。掩码或灯表已知灯数不够时，直接走原路径。
    let counts = countOneBits(candidates);
    return counts.x + counts.y > picks && near.more[picks].color.w > 0.;
}

// 用材质的朝向、颜色与高光峰估计贡献。这里只算标量近似，完整材质只在可见后着色。
fn budget_weight(s: Skin, v: vec3<f32>, surface: vec4<f32>, l: vec3<f32>, energy: f32) -> f32 {
    let nl = dot(s.n, l);
    let up = max(nl, 0.);
    let nh = max(nl + surface.x, 0.);
    let nh2 = min(nh * nh / max(2. + 2. * dot(v, l), 1e-4), 1.);
    let q = 1. - nh2 * (1. - surface.y);
    let shine = surface.y * up * surface.z / (q * q * max(up + abs(surface.x), 0.05));
    let diffuse = surface.w * up + s.thin * max(0.25, -nl);
    // 留一小部分能量估计，避免掠射、透光或拉丝方向误判时，高光靠极低概率碰见。
    return max(energy * (0.1 + diffuse + shine), 1e-12);
}

// 两个蓄水池共用一次遍历。较强的灯挤下原先保留的灯时，把原灯补进蓄水池。
fn budget_offer(pool: ptr<function, LampReservoir>, item: LampCandidate, seed: u32) {
    let total = (*pool).total + item.weight;
    let count = (*pool).count + 1u;
    let key = seed + item.index * 0x9e3779b9u;
    if budget_random(key) * total < item.weight { (*pool).by_weight = item; }
    if budget_random(key ^ 0x68bc21ebu) * f32(count) < 1. { (*pool).by_count = item; }
    (*pool).total = total;
    (*pool).count = count;
}

// 少灯时按原来的能量稳定排序。槽号只占 6 位，回退时最多重算四盏灯的能量。
// 前 picks-1 盏固定保留；若正好有 picks 盏，最后一盏是原抽签唯一的候选。
fn budget_sparse_lamps(s: Skin, eye_to: vec3<f32>, world: vec3<f32>, face: vec3<f32>,
                       block: f32, picks: u32, packed: u32, count: u32,
                       was: MoreLamps) -> MoreLampPicks {
    var best = vec4(0.);
    var which = vec4(0u);
    for (var j = 0u; j < 4u; j++) {
        if j >= count { break; }
        let k = (packed >> (6u * j)) & 63u;
        let lamp = near.more[k];
        let to = panel_light(lamp, lamp.at.xyz - world, eye_to);
        let w = lamp_weight(lamp, to, face, s.thin);
        if w > best.x {
            best = vec4(w, best.xyz); which = vec4(k, which.xyz);
        } else if w > best.y {
            best = vec4(best.x, w, best.yz); which = vec4(which.x, k, which.yz);
        } else if w > best.z {
            best = vec4(best.xy, w, best.z); which = vec4(which.xy, k, which.z);
        } else {
            best.w = w; which.w = k;
        }
    }
    if best.x < 1e-4 { return MoreLampPicks(which, vec4(0.), was); }

    var sum = was;
    var gain = clamp(best / vec4(1e-5), vec4(0.), vec4(1.));
    if count == picks {
        let slot = picks - 1u;
        let w = best[slot];
        // 兼容后端不支持用运行时下标写向量。只替换最后一盏的增益。
        gain = select(gain, vec4(w / max(w, 1e-9)), vec4(0u, 1u, 2u, 3u) == vec4(slot));
        let lamp = near.more[which[slot]];
        let to = panel_light(lamp, lamp.at.xyz - world, eye_to);
        sum.known = max(sum.known, lamp_known(lamp, to, block));
    }
    return MoreLampPicks(which, gain, sum);
}

fn pick_budget_lamps(s: Skin, v: vec3<f32>, eye_to: vec3<f32>, world: vec3<f32>,
                     face: vec3<f32>, block: f32, pixel: vec2<f32>, picks: i32,
                     bounced: Bounced, candidates: vec2<u32>) -> MoreLampPicks {
    let empty = LampCandidate(0u, 0.);
    var pool = LampReservoir(0., 0u, empty, empty);
    var kept = empty;
    var keep_rank = 0.;
    var sparse_slots = 0u;
    var known_unlit = 0.;
    var out = MoreLamps(vec3(0.), 0., bounced);
    let px = vec2<u32>(floor(pixel));
    let seed = budget_hash(px.x * 0x1f123bb5u ^ px.y * 0x5f356495u ^ u32(tracing.turn) * 0x27d4eb2du);
    let nv = dot(s.n, v);
    let rough = max(s.rough, LEAST_ROUGH);
    let a2 = rough * rough * rough * rough;
    let edge = 1. - clamp(abs(nv), 0., 1.);
    let f0 = bright_of(skin_f0(s));
    let fresnel = mix(f0, 1., edge * edge * edge * edge * edge);
    let surface = vec4(nv, a2, 0.5 * fresnel, bright_of(s.albedo) * (1. - s.metal));

    var remaining = candidates;
    for (var i = 0u; i < LAMP_MORE; i++) {
        let k = next_lamp(&remaining, i);
        if k >= LAMP_MORE { break; }
        let lamp = near.more[k];
        if lamp.color.w <= 0. { break; }
        let to = panel_light(lamp, lamp.at.xyz - world, eye_to);
        // 方块光亮度和反弹色随整张候选清单，避免抽签造成暗处呼吸。
        out.bounced = bounce_of(out.bounced, lamp, to, block);
        let known = lamp_known(lamp, to, block);
        out.known = max(out.known, known);
        let d = length(to);
        let energy = lamp_energy(lamp, to, face, s.thin, d);
        if energy <= 0. {
            known_unlit = max(known_unlit, known);
            continue;
        }
        let weight = budget_weight(s, v, surface, to / max(d, 1e-3), energy);
        let rank = weight * (2. - smoothstep(2., 5., d));
        var item = LampCandidate(k, weight);
        if rank > keep_rank {
            item = kept;
            kept = LampCandidate(k, weight);
            keep_rank = rank;
        }
        if item.weight > 0. { budget_offer(&pool, item, seed); }
        if pool.count < u32(picks) { sparse_slots |= k << (6u * pool.count); }
    }

    // 蓄水池少算了固定保留的那盏。少灯路径重用已有清单与反弹色。
    if pool.count < u32(picks) {
        out.known = known_unlit;
        let count = pool.count + select(0u, 1u, kept.weight > 0.);
        return budget_sparse_lamps(s, eye_to, world, face, block, u32(picks), sparse_slots, count, out);
    }
    var drawn = pool.by_weight;
    if budget_random(seed ^ 0xa511e9b3u) < LAMP_EXPLORATION { drawn = pool.by_count; }
    // 抽中的灯可能来自任一蓄水池，按两种概率的和补偿。
    let probability = mix(drawn.weight / pool.total, 1. / f32(pool.count), LAMP_EXPLORATION);
    return MoreLampPicks(vec4(kept.index, drawn.index, 0u, 0u), vec4(1., 1. / probability, 0., 0.), out);
}
