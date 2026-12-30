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

// 整数算边界，远处也不会卡在边上。细砖内的单格面若紧贴出口，按原步进采样，
// 避免跨过恰好从棱角穿入的另一格，或改变刚好在两平面交点的命中法线。
fn grid_exit(v: vec3<i32>, low: vec3<i32>, size: i32, ahead: vec3<f32>, o: vec3<f32>, inv: vec3<f32>, t: f32) -> vec3<f32> {
    let each = (vec3<f32>(low) + ahead * f32(size) - o) * inv;
    if size == 2 {
        let edge = min(each.x, min(each.y, each.z));
        let inside = (vec3<f32>(low + vec3(1)) - o) * inv;
        let close = (inside > vec3(t)) & (inside <= vec3(edge)) & (inside >= vec3(edge - GRID_STEP_EPS));
        if any(close) { return (vec3<f32>(v) + ahead - o) * inv; }
    }
    return each;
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
