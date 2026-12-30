// 体素边界与细砖寻址。格子和稀疏砖块的缓冲布局见 grid.rs 与 grid/bricks.rs。
const GRID_SLOTS = GRID_SPAN.x * GRID_SPAN.y * GRID_SPAN.z;
const GRID_CELL_WORDS = GRID_SLOTS * 4096;
const GRID_BRICK_WORDS = 16;
const GRID_STEP_EPS = 0.0015;

fn grid_has_bricks() -> bool {
    return arrayLength(&grid_cells) >= u32(GRID_CELL_WORDS + GRID_SLOTS * GRID_BRICK_WORDS);
}

// 调用方已核对槽位归属、等待标志与粗掩码。只读当前区块内对齐的 2×2×2 砖。
fn grid_brick_occupied(slot: i32, v: vec3<i32>) -> bool {
    let b = vec3<u32>(v & vec3<i32>(15)) >> vec3<u32>(1u);
    let bit = b.x + b.z * 8u + b.y * 64u;
    let word = GRID_CELL_WORDS + slot * GRID_BRICK_WORDS + i32(bit >> 5u);
    return (grid_cells[word] & (1u << (bit & 31u))) != 0u;
}

fn grid_step_side(each: vec3<f32>, d: vec3<f32>, t: f32) -> vec3<f32> {
    let side = -sign(d) * vec3<f32>(each <= vec3(t));
    // 正好穿过棱时只认一个面。
    if side.y != 0. { return vec3(0., side.y, 0.); }
    if side.x != 0. { return vec3(side.x, 0., 0.); }
    return side;
}

struct EmptyRun { t: f32, side: vec3<f32>, steps: i32 }

// 空砖内仍逐格扣除原步数、检查最远距离并用同样的偏移采样，不再读网格。
fn grid_walk_empty_brick(
    v: vec3<i32>, base: vec3<i32>, o: vec3<f32>, d: vec3<f32>, inv: vec3<f32>,
    ahead: vec3<f32>, start_t: f32, reach: f32, limit: i32,
) -> EmptyRun {
    let brick = v & vec3<i32>(-2);
    var at = v;
    var t = start_t;
    var each = vec3(0.);
    var steps = 0;
    loop {
        each = (vec3<f32>(at - base) + ahead - o) * inv;
        t = max(min(each.x, min(each.y, each.z)), t);
        steps += 1;
        if t > reach || steps >= limit { break; }
        let p = o + d * (t + GRID_STEP_EPS);
        at = base + vec3<i32>(floor(p));
        if any((at & vec3<i32>(-2)) != brick) { break; }
    }
    return EmptyRun(t, grid_step_side(each, d, t), steps);
}

// 面上一点的贴图坐标，朝向和区块网格一致：侧面 u 向右、v 向下，顶底面沿 +X、+Z。
fn grid_uv(p: vec3<f32>, face: u32) -> vec2<f32> {
    switch face {
        case 0u: { return vec2(-p.z, -p.y); }
        case 1u: { return vec2(p.z, -p.y); }
        case 4u: { return vec2(p.x, -p.y); }
        case 5u: { return vec2(-p.x, -p.y); }
        default: { return p.xz; }
    }
}
