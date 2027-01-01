// 体素边界与面采样。
const GRID_STEP_EPS = 0.0015;

fn grid_step_side(each: vec3<f32>, d: vec3<f32>, t: f32) -> vec3<f32> {
    let side = -sign(d) * vec3<f32>(each <= vec3(t));
    // 正好穿过棱时只认一个面。
    if side.y != 0. { return vec3(0., side.y, 0.); }
    if side.x != 0. { return vec3(side.x, 0., 0.); }
    return side;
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

// 远景不再采样单格贴图或细小盒子，用材质的平均色避免远处闪烁。
fn distant_hit(cell: u32, v: vec3<i32>, side: vec3<f32>, hit: vec3<f32>, visibility: bool, miss: Met) -> Met {
    let id = cell & 0xffffu;
    if id == 0u { return miss; }
    let m = grid_materials[id].x;
    let glow = (m >> 24u) & 15u;
    if visibility && glow != 0u { return miss; }
    return Met(MET_BLOCK, v, side, hit, unpack4x8unorm(m).rgb, glow, f32(m >> 28u) / 15., miss.unsure);
}

fn same_subbrick(v: vec3<i32>, lamp: vec3<i32>) -> bool {
    return all(((v ^ lamp) & vec3(-2)) == vec3(0));
}
