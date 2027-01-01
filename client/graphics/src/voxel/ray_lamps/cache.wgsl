// 从灯的方向缓存中找一个可能被遮住的深度。只在当前像素自己的射线上验证实心格。
@group(4) @binding(0) var<uniform> lamp_directions: LampDirections;
@group(4) @binding(1) var lamp_cells: texture_2d_array<u32>;

fn lamp_cube_depth(id: u32, dir: vec3<f32>) -> f32 {
    let ids = lamp_directions.ids;
    var index = 0u;
    if ids.x != id {
        if ids.y == id { index = 1u; }
        else if ids.z == id { index = 2u; }
        else if ids.w == id { index = 3u; }
        else { return 0.; }
    }
    let face = lamp_cube_address(-dir);
    let size = vec2<f32>(textureDimensions(lamp_cells));
    let pos = clamp(vec2<i32>((face.uv * 0.5 + 0.5) * size), vec2(0), vec2<i32>(size) - 1);
    return bitcast<f32>(textureLoad(lamp_cells, pos, i32(index * 6u + face.face), 0).x);
}

fn lamp_cube_blocked(id: u32, start: vec3<f32>, dir: vec3<f32>, reach: f32, lamp: vec3<i32>) -> bool {
    if id == 0u || !(reach >= 5. && reach <= 40.) { return false; }
    // 沿光线深入约三分之一格，容忍相邻方向间的距离差。错误深度只会增加回退。
    let distance = lamp_cube_depth(id, dir) + 0.31;
    let t = reach - distance;
    if t <= 0. || distance <= 1.75 { return false; }
    let base = vec3<i32>(floor(g.eye_time.xyz));
    let o = start + fract(g.eye_time.xyz);
    let d = select(dir, vec3(1e-5), abs(dir) < vec3(1e-5));
    if any(base + vec3<i32>(floor(o + d * reach)) != lamp) { return false; }
    let p = o + d * t;
    let f = fract(p);
    if any(f <= vec3(0.004)) || any(f >= vec3(0.996)) { return false; }
    let voxel = vec3<i32>(floor(p));
    // 与体素步进的首个取样位置一致。移动灯步数耗尽同样算遮挡。
    if all(voxel == vec3<i32>(floor(o + d * GRID_STEP_EPS))) { return false; }
    let candidate = voxel + base;
    let chunk = candidate >> vec3<u32>(4u);
    let slot = grid_slot(chunk);
    if any(grid_slots[slot].chunk != chunk) || grid_slots[slot].mask.w == 0u || grid_slots[slot].filled <= 0 {
        return false;
    }
    let v = candidate & vec3(15);
    let cell = grid_cells[slot * 4096 + v.x + v.z * 16 + v.y * 256];
    let mat = cell & 0xffffu;
    return mat != 0u && (cell & GRID_SHAPED) == 0u && ((grid_materials[mat].x >> 24u) & 15u) == 0u;
}

fn lamp_opaque_status(id: u32, start: vec3<f32>, dir: vec3<f32>, reach: f32, lamp: vec3<i32>) -> u32 {
    return select(MET_LIMIT, MET_BLOCK, lamp_cube_blocked(id, start, dir, reach, lamp));
}

fn lamp_visibility(id: u32, start: vec3<f32>, dir: vec3<f32>, reach: f32, lamp: vec3<i32>) -> Met {
    if lamp_opaque_status(id, start, dir, reach, lamp) == MET_BLOCK {
        return Met(MET_BLOCK, vec3<i32>(0), vec3(0.), vec3(0.), vec3(0.), 0u, 0., false);
    }
    return walk_grid_visibility(start, dir, reach, lamp, false);
}
