// 移动灯的区域索引。每项两个字，按低字节到高字节排八个灯号。255 指向细分后的区域。
fn local_ids(bin: u32) -> vec2<u32> {
    let pair = near.bins[bin >> 1u];
    return select(pair.xy, pair.zw, (bin & 1u) != 0u);
}

fn local_weight(lamp: LocalLamp, world: vec3<f32>, face: vec3<f32>, thin: f32) -> f32 {
    let to = lamp.at.xyz - world;
    let d2 = dot(to, to);
    if d2 < 1e-6 || d2 >= lamp.at.w * lamp.at.w { return 0.; }
    if dot(face, to) <= 0. && thin <= 0. { return 0.; }
    let d = sqrt(d2);
    var weight = 1. - smoothstep(0.76, 1., d / lamp.at.w);
    if lamp.axis.w >= 0. {
        weight *= smoothstep(lamp.axis.w, lamp.power.w, dot(-to / d, lamp.axis.xyz));
    }
    return weight / (1. + LAMP_FALL * d2);
}

fn local_at(world: vec3<f32>) -> vec2<u32> {
    let delta = (world - near.area.xyz) / 16.;
    if any(delta < vec3(0.)) || any(delta >= vec3(8.)) { return vec2(0u); }
    let cell = vec3<u32>(delta);
    var ids = local_ids(cell.x + 8u * (cell.y + 8u * cell.z));
    if (ids.x & 255u) == 255u {
        let side = ids.x >> 8u;
        let sub = vec3<u32>(fract(delta) * f32(side));
        ids = local_ids(ids.y + sub.x + side * (sub.y + side * sub.z));
    }
    return ids;
}

// 手持和车船的灯不占静态灯影名额，也不扣世界方块光。主画面和倒影共享分区。
fn local_lights(s: Skin, v: vec3<f32>, eye_to: vec3<f32>, face: vec3<f32>) -> vec3<f32> {
    let world = eye_to + g.eye_time.xyz;
    let ids = local_at(world);
    if ids.x == 0u { return vec3(0.); }
    let trace = tracing.steps > 0. && tracing.lamps > 0. && on(FX_SHADOW);
    var result = vec3(0.);
    var best = vec4(0.);
    var which = vec4(0u);
    for (var k = 0u; k < 8u; k++) {
        let id = (ids[k >> 2u] >> ((k & 3u) * 8u)) & 255u;
        if id == 0u { break; }
        let lamp = near.moving[id - 1u];
        let weight = local_weight(lamp, world, face, s.thin);
        if weight <= 0. { continue; }
        if !trace {
            let dir = normalize(lamp.at.xyz - world);
            result += material_direct(s, v, dir, lamp.power.rgb * weight * lamp_crossing(world, face, lamp.at.xyz));
            continue;
        }
        // 先按像素处的实际贡献挑灯。按列表顺序截断会让一盏灯的外缘压暗旁边的光斑。
        let w = weight * bright_of(lamp.power.rgb);
        if w > best.x {
            best = vec4(w, best.xyz); which = vec4(id, which.xyz);
        } else if w > best.y {
            best = vec4(best.x, w, best.yz); which = vec4(which.x, id, which.yz);
        } else if w > best.z {
            best = vec4(best.xy, w, best.z); which = vec4(which.xy, id, which.z);
        } else if w > best.w {
            best.w = w; which.w = id;
        }
    }
    for (var k = 0u; k < 4u; k++) {
        if k >= u32(tracing.lamps) || which[k] == 0u { break; }
        var lamp = near.moving[which[k] - 1u];
        lamp.power = pool_energy(lamp.power, world, face, lamp.at.xyz);
        let dir = normalize(lamp.at.xyz - world);
        let start = eye_to + face * select(-0.04, 0.04, dot(face, dir) > 0.);
        let aim = lamp.at.xyz - (g.eye_time.xyz + start);
        let hit = walk_grid_visibility(start, aim / max(length(aim), 1e-5), length(aim), vec3<i32>(floor(lamp.at.xyz)), false);
        if hit.end != MET_NOTHING { continue; }
        let weight = local_weight(lamp, world, face, s.thin);
        result += material_direct(s, v, dir, lamp.power.rgb * weight);
    }
    return result * (1. - smoothstep(48., 56., length(eye_to)));
}
