// 有图灯的整块遮挡和移动物仍用原图。细节判定与无图灯、移动灯共用同一条体素线段。
// 高位只在对应类型下使用。盒子的连接方向也占这些位，不能单独判断。
const LAMP_GLASS = 1u << 28u;
const LAMP_FLAME = 1u << 29u;

fn emitting_face(lamp: NearLamp, center: vec3<f32>) -> f32 {
    if (u32(near.control.x) & 2u) == 0u || all(lamp.side.xyz == vec3(0.)) { return 1.; }
    // 发光面沿法线出光，边缘随视角渐暗，避免单格嵌灯照穿背板。
    return smoothstep(0., 0.45, -dot(lamp.side.xyz, center) / max(length(center), 1e-4));
}

// 灯芯透光，非发光部件遮住灯芯和穿过它的其他光源。沿用倒影的灯具盒子。
fn frame_blocks(material: vec4<u32>, local: vec3<f32>, inv: vec3<f32>, reach: f32) -> bool {
    let key = material.w >> 24u;
    if key != 0u {
        let part = shape_hit(grid_materials[0].w + key - 1u, local, inv);
        return part.t > 0. && part.t < reach - GRID_STEP_EPS;
    }
    var frame = material;
    if (frame.y & (1u << 30u)) != 0u { frame.y = 0u; }
    if (frame.z & (1u << 30u)) != 0u { frame.z = 0u; }
    let part = lamp_hit(frame, local, inv);
    return part.t > 0. && part.t < reach - GRID_STEP_EPS;
}

// 只在有内容的四格砖里逐格走。空区块跨十六格，远处粗砖保持原来的遮挡规则。
fn lamp_filter(start: vec3<f32>, aim: vec3<f32>, at: vec3<f32>, mapped: bool, placed_lamp: bool) -> vec3<f32> {
    if tracing.steps <= 0. || tracing.lamps <= 0. || !on(FX_SHADOW) { return vec3(1.); }
    let flags = u32(near.control.x);
    let shapes = (flags & 1u) != 0u;
    let mask = (flags & 2u) != 0u;
    let base = vec3<i32>(floor(g.eye_time.xyz));
    let o = start + fract(g.eye_time.xyz);
    let lamp = vec3<i32>(floor(at));
    let reach = length(aim);
    let dir = aim / max(reach, 1e-5);
    let d = select(dir, vec3(1e-5), abs(dir) < vec3(1e-5));
    let inv = 1. / d;
    let ahead = vec3<f32>(d > vec3(0.));
    var kept = vec3(1.);
    var t = 0.;
    var side = vec3(0.);
    for (var i = 0; i < min(i32(tracing.steps), 64); i++) {
        let v = base + vec3<i32>(floor(o + d * (t + GRID_STEP_EPS)));
        let last = all(v == lamp);
        let chunk = v >> vec3<u32>(4u);
        let slot = grid_slot(chunk);
        let entry = grid_slots[slot];
        var size = 16;
        // 已有灯图负责整格和无细节区块，可跳过整个区块的二次遮挡查询。
        if all(entry.chunk == chunk) && entry.filled != 0 && (!mapped || (entry.mask.w & 2u) != 0u) {
            let l = v & vec3(15);
            let b = vec3<u32>(l) >> vec3(2u);
            let bit = b.x + b.z * 4u + b.y * 16u;
            size = 4;
            if (entry.mask[bit >> 5u] & (1u << (bit & 31u))) != 0u {
                if entry.filled < 0 {
                    size = 2;
                    if !mapped && t > 0. && !same_subbrick(v, lamp) {
                        let id = grid_coarse(v, entry) & 0xffffu;
                        if id != 0u && (grid_materials[id].x & 0xf000000u) == 0u { return vec3(0.); }
                    }
                } else {
                    size = 1;
                    let cell = grid_cells[slot * 4096 + l.x + l.z * 16 + l.y * 256];
                    let id = cell & 0xffffu;
                    let kind = cell & GRID_SHAPED;
                    let local = o - vec3<f32>(v - base);
                    if kind == GRID_LAMP_ONLY {
                        if select(shapes, mask, last && placed_lamp) && frame_blocks(grid_materials[id], local, inv, reach) { return vec3(0.); }
                        if last && placed_lamp && (cell & LAMP_FLAME) != 0u { kept *= flame_gain(v); }
                    } else if !last && kind == GRID_SHAPED && (shapes || !mapped) {
                        let part = shape_hit(cell, local, inv);
                        if part.t >= 0. && part.t < reach {
                            let face = face_from(part.side);
                            let tile = (part.tiles[face / 2u] >> (16u * (face & 1u))) & 0xfffu;
                            if grid_tile(fract(grid_uv(o + d * part.t, face)), tile, 0.).a >= 0.5 { return vec3(0.); }
                        }
                    } else if !last && id != 0u && t > 0. && kind != GRID_SHAPED {
                        if kind == GRID_LEAFY {
                            let face = face_from(side);
                            let material = grid_materials[id];
                            let tile = (material[1u + face / 2u] >> (16u * (face & 1u))) & 0xffffu;
                            let uv = fract(grid_uv(o + d * t, face));
                            let tex = grid_tile(uv, tile, 0.);
                            if (cell & LAMP_GLASS) != 0u {
                                if tex.a > 0.9 && min(min(uv.x, uv.y), min(1. - uv.x, 1. - uv.y)) < 0.0625 { return vec3(0.); }
                                kept *= lamp_glass(tex);
                            } else if !mapped && tex.a >= 0.5 { return vec3(0.); }
                        } else if !mapped && (grid_materials[id].x & 0xf000000u) == 0u {
                            return vec3(0.);
                        }
                    }
                }
            }
        }
        if last { return kept; }
        let low = vec3<f32>((v & vec3(-size)) - base);
        let each = (low + ahead * f32(size) - o) * inv;
        t = max(min(each.x, min(each.y, each.z)), t);
        if t >= reach { return kept; }
        side = grid_step_side(each, d, t);
    }
    return select(vec3(0.), kept, mapped || placed_lamp);
}

// 硬件能证实整格遮挡时直接拒绝。空射线仍须补查不进加速结构的灯框和火苗。
// 其余情况只走一次带滤色的网格步进，避免先走普通步进把玻璃当成实心格。
fn lamp_detail(id: u32, start: vec3<f32>, aim: vec3<f32>, at: vec3<f32>) -> vec3<f32> {
    if !on(FX_SHADOW) { return vec3(1.); }
    let far = length(aim);
    let status = lamp_opaque_status(id, start, aim / max(far, 1e-5), far, vec3<i32>(floor(at)));
    if status == MET_BLOCK { return vec3(0.); }
    return lamp_filter(start, aim, at, status == MET_NOTHING, id == 0u);
}
