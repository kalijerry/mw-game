// 画面里找不到倒影时，在体素网格里沿反射方向找。空区块和区块里空的 4×4×4 小块一步跨过。网格布局见 grid.rs；没有网格时绑的是全零的小缓冲，步数为 0，不进循环。
struct GridSlot { chunk: vec3<i32>, filled: i32, mask: vec4<u32> } // mask.z 等待首次写入，mask.w 已就绪
struct Tracing {
    steps: f32,
    reach: f32,
    rough: f32, // 更粗糙的面不找
    turn: f32,  // 第几组方向，0 不散开
    rays: f32, // 0 时不映倒影，只给灯查遮挡
    lamps: f32, // 没有阴影图的灯，每个像素最多给几盏查遮挡
    stable_reflection: f32, // 静止场景的实验性反射采样调度
}
@group(1) @binding(6) var<uniform> tracing: Tracing;
fn mirrors() -> bool { return tracing.steps > 0. && tracing.rays > 0.; }
@group(1) @binding(7) var<storage, read> grid_slots: array<GridSlot>;
@group(1) @binding(8) var<storage, read> grid_cells: array<u32>;
@group(1) @binding(9) var<storage, read> grid_materials: array<vec4<u32>>;
@group(1) @binding(10) var grid_tiles: texture_2d_array<f32>;
@group(1) @binding(11) var grid_tiles_more: texture_2d_array<f32>;
@group(1) @binding(12) var grid_sampler: sampler;
@group(1) @binding(14) var grid_atlas: texture_2d_array<f32>;
@group(1) @binding(16) var grid_tiles_third: texture_2d_array<f32>;
const GRID_SPAN = vec3<i32>(16, 8, 16);
const GRID_LEAFY = 1u << 24u;     // 贴图有洞，透明处穿过去
const GRID_SHAPED = 3u << 24u;    // 盒子拼成的方块，材质里放的是盒子从哪一项开始、有几个
const GRID_LAMP_ONLY = 1u << 25u; // 不是整格的灯，材质里放的是两个盒子和亮处的颜色
// 这一格的区块已经加载，内容还没写进来。
fn grid_waiting(v: vec3<i32>) -> bool {
    let chunk = v >> vec3<u32>(4u);
    let slot = grid_slot(chunk);
    return grid_slots[slot].mask.z != 0u && all(grid_slots[slot].chunk == chunk);
}
fn grid_cell(v: vec3<i32>) -> u32 {
    let chunk = v >> vec3<u32>(4u);
    let slot = grid_slot(chunk);
    // 网格边上还没读到的区块按露天的空气算。
    if any(grid_slots[slot].chunk != chunk) || grid_slots[slot].mask.z != 0u { return 15u << 16u; }
    if slot >= grid_volume(arrayLength(&grid_slots)) { return grid_coarse(v, grid_slots[slot]); }
    let l = v & vec3<i32>(15);
    return grid_cells[slot * 4096 + l.x + l.z * 16 + l.y * 256];
}
// 贴图第 `level` 层的颜色。编号与 surface.wgsl 相同，每 2048 层换页。
fn grid_tile(uv: vec2<f32>, tile: u32, level: f32) -> vec4<f32> {
    if tile >= ATLAS { return textureSampleLevel(grid_atlas, grid_sampler, atlas_uv(uv, tile), atlas_layer(tile), level); }
    if tile >= PAGE * 2u { return textureSampleLevel(grid_tiles_third, grid_sampler, uv, tile - PAGE * 2u, level); }
    if tile >= PAGE { return textureSampleLevel(grid_tiles_more, grid_sampler, uv, tile - PAGE, level); }
    return textureSampleLevel(grid_tiles, grid_sampler, uv, tile, level);
}
// 粗糙面按粗糙度偏法线，由时域累积平均成模糊倒影；无时域累积时相邻 2×2 像素分走一组方向由 quad_mean 平均。`count`/`part` 为总条数与序号。
fn scattered(n: vec3<f32>, alpha: f32, pixel: vec2<f32>, part_here: f32, count_here: f32) -> vec3<f32> {
    let alone = tracing.turn == 0.;
    let quad = floor(pixel * 0.5);
    let own = pixel - quad * 2.;
    let part = select(part_here, part_here * 4. + own.x + own.y * 2., alone);
    let count = select(count_here, count_here * 4., alone);
    let p = select(pixel, quad, alone) + 5.588238 * tracing.turn;
    let a = fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
    let b = fract(a * 13. + 0.61803399 * tracing.turn);
    // 几条射线各占一圈。最外面那一成偏得太远，只会闪，不要。
    let q = (part + b) / count * 0.9;
    let far = alpha * sqrt(q / (1. - q));
    let side = normalize(cross(n, select(vec3(0., 1., 0.), vec3(1., 0., 0.), abs(n.y) > 0.9)));
    let turn = a * 6.2831853 + part * 2.3999632;
    return normalize(n + (side * cos(turn) + cross(n, side) * sin(turn)) * far);
}

// 没有时域累积时，把 2×2 个像素各自找到的倒影平均。`shape` 是法线和粗糙度，`ahead` 是深度，差得多的不是同一个面，不掺进来。要在各像素都会走到的地方调用。
fn quad_mean(light: vec3<f32>, shape: vec4<f32>, ahead: f32, pixel: vec2<f32>) -> vec3<f32> {
    let side = 1. - 2. * (floor(pixel) - floor(pixel * 0.5) * 2.);
    let bend = vec2(dot(abs(dpdxFine(shape)), vec4(1.)), dot(abs(dpdyFine(shape)), vec4(1.)));
    let step = abs(vec2(dpdxFine(ahead), dpdyFine(ahead))) / ahead;
    let same = (1. - smoothstep(vec2(0.04), vec2(0.12), bend)) * (1. - smoothstep(vec2(0.02), vec2(0.05), step));
    var sum = vec4(light, 1.);
    sum += (sum + side.x * dpdxFine(sum)) * same.x;
    sum += (sum + side.y * dpdyFine(sum)) * same.y;
    return sum.rgb / sum.a;
}

struct Traced {
    light: vec3<f32>,
    found: f32, // 1 照到东西
    open: f32,  // 1 一路没有挡住，外面的天空看得见
}

// 射线碰到的面。`end` 见下面三个常量，只有碰到时其余几项才有意义。
struct Met {
    end: u32,
    cell: vec3<i32>,
    side: vec3<f32>,
    hit: vec3<f32>, // 相对相机所在那一格的角
    shown: vec3<f32>,
    glow: u32,
    metal: f32,
    unsure: bool, // 路上穿过了还没写进来的区块
}
const MET_NOTHING = 0u; // 走到头也没有挡住
const MET_BLOCK = 1u;
const MET_LIMIT = 2u;   // 步数用完了
// 不找灯时的 `lamp`，走不到的一格。
const NO_LAMP = vec3<i32>(2147483647);
const LAMP_DARK = vec3(0.2); // 灯上不发光的部分的颜色
// 一格里的灯。`o` 是起点相对这一格的角，`inv` 是方向的倒数。没碰到时 `t` 小于 0。
struct LampHit { t: f32, side: vec3<f32>, glow: bool }
fn lamp_hit(m: vec4<u32>, o: vec3<f32>, inv: vec3<f32>) -> LampHit {
    var best = LampHit(-1., vec3(0.), false);
    for (var k = 1; k < 3; k++) {
        let bits = m[k];
        if (bits >> 31u) == 0u { continue; }
        let five = vec3<u32>(0u, 5u, 10u);
        let low = vec3<f32>((vec3(bits) >> five) & vec3(31u)) / 32.;
        let high = vec3<f32>(((vec3(bits) >> (five + 15u)) & vec3(31u)) + 1u) / 32.;
        let a = (low - o) * inv;
        let b = (high - o) * inv;
        let enter = min(a, b);
        let leave = max(a, b);
        let t = max(enter.x, max(enter.y, enter.z));
        if t <= 0. || t > min(leave.x, min(leave.y, leave.z)) || (best.t >= 0. && t >= best.t) { continue; }
        var side = vec3(0., 0., -sign(inv.z));
        if enter.x == t { side = vec3(-sign(inv.x), 0., 0.); } else if enter.y == t { side = vec3(0., -sign(inv.y), 0.); }
        best = LampHit(t, side, (bits & (1u << 30u)) != 0u);
    }
    return best;
}
// 盒子拼成的方块一格里最多几个盒子，和 `SHAPE_BOXES` 一致。
const SHAPE_BOXES = 16;
// 一格里的盒子。参数同 `lamp_hit`，`cell` 的 26–31 位是连着哪几个方向，没连上的臂不算。
// 没碰到时 `t` 小于 0。`tiles` 是碰到的盒子的六面贴图。
struct ShapeHit { t: f32, side: vec3<f32>, tiles: vec3<u32> }
fn shape_hit(cell: u32, o: vec3<f32>, inv: vec3<f32>) -> ShapeHit {
    var best = ShapeHit(-1., vec3(0.), vec3(0u));
    let place = grid_materials[cell & 0xffffu].y;
    let five = vec3<u32>(0u, 5u, 10u);
    for (var k = 0u; k < u32(SHAPE_BOXES); k++) {
        if k >= (place >> 16u) { break; }
        let part = grid_materials[(place & 0xffffu) + k];
        let arm = (part.y >> 12u) & 7u;
        if arm > 0u && ((cell >> (25u + arm)) & 1u) == 0u { continue; }
        let low = vec3<f32>((vec3(part.x) >> five) & vec3(31u)) / 32.;
        let high = vec3<f32>(((vec3(part.x) >> (five + 15u)) & vec3(31u)) + 1u) / 32.;
        let a = (low - o) * inv;
        let b = (high - o) * inv;
        let enter = min(a, b);
        let leave = max(a, b);
        let t = max(enter.x, max(enter.y, enter.z));
        if t <= 0. || t > min(leave.x, min(leave.y, leave.z)) || (best.t >= 0. && t >= best.t) { continue; }
        var side = vec3(0., 0., -sign(inv.z));
        if enter.x == t { side = vec3(-sign(inv.x), 0., 0.); } else if enter.y == t { side = vec3(0., -sign(inv.y), 0.); }
        best = ShapeHit(t, side, part.yzw);
    }
    return best;
}
fn metal_of(cell: u32) -> f32 { return f32(grid_materials[cell & 0xffffu].x >> 28u) / 15.; }
fn face_from(side: vec3<f32>) -> u32 {
    return select(select(4u + u32(side.z < 0.), 2u + u32(side.y < 0.), side.y != 0.), u32(side.x < 0.), side.x != 0.);
}
// `start` 相对相机，`dir` 是单位向量，`wide` 是每走一格倒影模糊开多少格，最远走 `reach` 格。
// `lamp` 是要找的灯在哪一格，走到就停；途中发光的方块不算挡住，和灯影图一致。
fn walk_grid(start: vec3<f32>, dir: vec3<f32>, wide: f32, reach: f32, lamp: vec3<i32>) -> Met {
    return walk_grid_query(start, dir, wide, reach, lamp, false, false);
}
// 灯光只用 end 和 unsure。和倒影共用区块跳空、步数及盒子和镂空贴图判定。
fn walk_grid_visibility(start: vec3<f32>, dir: vec3<f32>, reach: f32, lamp: vec3<i32>, require_ready: bool) -> Met {
    return walk_grid_query(start, dir, 0., reach, lamp, require_ready, true);
}
fn walk_grid_query(start: vec3<f32>, dir: vec3<f32>, wide: f32, reach: f32, lamp: vec3<i32>, require_ready: bool, visibility_only: bool) -> Met {
    // 整格和零头分开算，离原点很远也不丢精度。
    let base = vec3<i32>(floor(g.eye_time.xyz));
    var met = Met(MET_NOTHING, vec3<i32>(0), vec3(0.), vec3(0.), vec3(0.), 0u, 0., false);
    let o = start + fract(g.eye_time.xyz);
    let d = select(dir, vec3(1e-5), abs(dir) < vec3(1e-5));
    let inv = 1. / d;
    let ahead = vec3<f32>(d > vec3(0.));
    let limit = i32(tracing.steps);
    var t = 0.;
    // 保存上次跨界的三个轴距离。跳过空区块后，由非空槽的取样分支解出入射面。
    var each = vec3(0.);
    for (var i = 0; i < limit; i++) {
        let p = o + d * (t + GRID_STEP_EPS);
        let v = base + vec3<i32>(floor(p));
        let chunk = v >> vec3<u32>(4u);
        let slot = grid_slot(chunk);
        let entry = grid_slots[slot];
        let known = all(entry.chunk == chunk);
        if require_ready && (!known || entry.mask.w == 0u) { met.unsure = true; return met; }
        if all(v == lamp) { return met; }
        var size = 1;
        if !known || entry.filled == 0 {
            size = 16;
            met.unsure = met.unsure || (known && entry.mask.z != 0u);
        } else {
            let side = grid_step_side(each, d, t);
            let b = vec3<u32>(v & vec3<i32>(15)) >> vec3<u32>(2u);
            let bit = b.x + b.z * 4u + b.y * 16u;
            if (select(entry.mask.x, entry.mask.y, bit >= 32u) & (1u << (bit & 31u))) == 0u {
                size = 4;
            } else if grid_slots[slot].filled < 0 {
                size = 2;
                if t > 0. && !same_subbrick(v, lamp) {
                    let hit = distant_hit(grid_coarse(v, grid_slots[slot]), v, side, o + d * t, visibility_only, met);
                    if hit.end == MET_BLOCK { return hit; }
                }
            } else {
                let l = v & vec3(15);
                let cell = select(grid_cells[slot * 4096 + l.x + l.z * 16 + l.y * 256], 15u << 16u, entry.mask.z != 0u);
                // GRID_REFLECTION_HIT_BEGIN
                if (cell & GRID_SHAPED) == GRID_SHAPED {
                    let part = shape_hit(cell, o - vec3<f32>(v - base), inv);
                    if part.t >= 0. {
                        let face = face_from(part.side);
                        let hit = o + d * part.t;
                        let tile = (part.tiles[face / 2u] >> (16u * (face & 1u))) & 0xfffu;
                        let level = log2(max(f32(textureDimensions(grid_tiles).x) * part.t * wide, 1.));
                        let tex = grid_tile(fract(grid_uv(hit, face)), tile, level);
                        if tex.a >= 0.5 {
                            if visibility_only { met.end = MET_BLOCK; return met; }
                            // 盒子四周的光取这一格自己的；挡光的方块自己那格是黑的，取面外侧那格。
                            let own = v - vec3<i32>(part.side);
                            let dark = ((cell >> 16u) & 0xffu) == 0u;
                            return Met(MET_BLOCK, select(own, v, dark), part.side, hit, tex.rgb, 0u, metal_of(cell), met.unsure);
                        }
                    }
                } else if (cell & GRID_LAMP_ONLY) != 0u {
                    if lamp.x == NO_LAMP.x {
                        let m = grid_materials[cell & 0xffffu];
                        let part = lamp_hit(m, o - vec3<f32>(v - base), inv);
                        // 灯是小盒子，四周的光就取它自己这一格的。
                        if part.t >= 0. {
                            if visibility_only { met.end = MET_BLOCK; return met; }
                            let shown = select(LAMP_DARK, unpack4x8unorm(m.w).rgb, part.glow);
                            return Met(MET_BLOCK, v - vec3<i32>(part.side), part.side, o + d * part.t, shown, select(0u, 1u, part.glow), 0., met.unsure);
                        }
                    }
                } else if (cell & 0xffffu) != 0u && t > 0. {
                    let material = cell & 0xffffu;
                    let properties = grid_materials[material].x;
                    let glow = (properties >> 24u) & 15u;
                    let leafy = (cell & GRID_LEAFY) != 0u;
                    if glow == 0u || lamp.x == NO_LAMP.x {
                        if visibility_only && !leafy { met.end = MET_BLOCK; return met; }
                        let face = face_from(side);
                        let tile = (grid_materials[material][1u + face / 2u] >> (16u * (face & 1u))) & 0xffffu;
                        let hit = o + d * t;
                        let level = log2(max(f32(textureDimensions(grid_tiles).x) * t * wide, 1.));
                        let tex = grid_tile(fract(grid_uv(hit, face)), tile, level);
                        if !leafy || tex.a >= 0.5 {
                            if visibility_only { met.end = MET_BLOCK; return met; }
                            return Met(MET_BLOCK, v, side, hit, tex.rgb, glow, f32(properties >> 28u) / 15., met.unsure);
                        }
                    }
                }
                // GRID_REFLECTION_HIT_END
            }
        }
        // 走到这一块的边界。整数算边界，远处也不会卡在边上。
        let low = vec3<f32>((v & vec3<i32>(-size)) - base);
        each = (low + ahead * f32(size) - o) * inv;
        t = max(min(each.x, min(each.y, each.z)), t);
        if require_ready && t + GRID_STEP_EPS >= reach { return met; } // 下一步别越过灯心去查背后的区块。
        if t > reach { break; }
    }
    if t <= reach { met.end = MET_LIMIT; }
    return met;
}

// 沿 `dir` 看过去有多亮。参数同上，`mover` 是这条线上最先碰到的会动的模型，方块挡在它前面时才看不见它。
fn trace_grid(start: vec3<f32>, dir: vec3<f32>, wide: f32, mover: BodySeen, replay: HitReplay, record: u32, layer: f32) -> Traced {
    let there = mover.body.t;
    var met = replay.met;
    if !HIT_REUSE || !replay.valid {
        met = walk_grid(start, dir, wide, select(tracing.reach, there, there >= 0.), NO_LAMP);
        if HIT_REUSE && record != HIT_NO_SLOT { hit_record(record, layer, met, start, there); }
    }
    let block = met.end == MET_BLOCK && !met.unsure;
    if there >= 0. && !(block && dot(met.hit - fract(g.eye_time.xyz) - start, dir) < there) {
        return Traced(body_light(mover.body, start, dir, mover.shown), 1., 0.);
    }
    // 前面也许还挡着没写进来的方块，看见什么都不作数。
    if met.unsure { return Traced(vec3(0.), 0., 0.); }
    if met.end != MET_BLOCK { return Traced(vec3(0.), 0., select(0., 1., met.end == MET_NOTHING)); }
    let base = vec3<i32>(floor(g.eye_time.xyz));
    let light = grid_light(base, met.cell + vec3<i32>(met.side), met.side, dir, met);
    return Traced(light, 1., 0.);
}

// 照到的面有多亮，和画面里同一套光。`outer` 是面外侧那一格，天光和方块光取它的；`dir` 是射线方向。
fn grid_light(base: vec3<i32>, outer: vec3<i32>, n: vec3<f32>, dir: vec3<f32>, met: Met) -> vec3<f32> {
    let air = grid_cell(outer);
    let lit = vec4(f32((air >> 16u) & 15u) / 15., f32((air >> 20u) & 15u) / 15., 0., 0.);
    let c = albedo(met.shown);
    if met.glow > 0u && on(FX_LAMP) { return c * PLAIN_GLOW; }
    if met.metal > 0.5 { return metal_seen(c, n, dir, lit, 0.85); }
    return c * received(vec3<f32>(base) + met.hit, n, lit, 0.85);
}

// 倒影里的金属有多亮。金属不散射光，看见的全是它映着的四周：当成刷了漆的面算，背阴处的成片金属
// 在倒影里就黑下去一大块，和直接看它对不上。它自己的倒影不再往下找，只按天空、地面和四周的灯光估。
const METAL_ROUGH = 0.4; // 不知道它有多光滑，按磨砂算
fn metal_seen(c: vec3<f32>, n: vec3<f32>, dir: vec3<f32>, lit: vec4<f32>, ao: f32) -> vec3<f32> {
    let around = surrounding(n, lit, ao);
    let far = outside(reflect(dir, n), METAL_ROUGH);
    return min(c * 1.7, vec3(1.)) * mix(around, far, sky_reach(lit.x) * ao);
}
