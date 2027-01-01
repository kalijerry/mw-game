// 每像素只读缓存候选；格子、距离或步进条件不成立时继续使用原遮挡。
@group(4) @binding(0) var<uniform> lamp_directions: LampDirections;
@group(4) @binding(1) var lamp_cells: texture_2d_array<u32>;

fn lamp_cube_candidate(id: u32, dir: vec3<f32>, lamp: vec3<i32>) -> vec4<i32> {
    let ids = lamp_directions.ids;
    var index = 0u;
    if ids.x != id {
        if ids.y == id { index = 1u; }
        else if ids.z == id { index = 2u; }
        else if ids.w == id { index = 3u; }
        else { return vec4(0); }
    }
    let face = lamp_cube_address(-dir);
    let size = vec2<f32>(textureDimensions(lamp_cells));
    let pos = clamp(vec2<i32>((face.uv * 0.5 + 0.5) * size), vec2(0), vec2<i32>(size) - 1);
    let packed = textureLoad(lamp_cells, pos, i32(index * 6u + face.face), 0).x;
    let delta = vec3<i32>((vec3(packed) >> vec3(0u, 7u, 14u)) & vec3(127u)) - 48;
    return vec4(lamp + delta, i32(packed >> 31u));
}

fn lamp_cube_blocked(id: u32, start: vec3<f32>, d: vec3<f32>, reach: f32, lamp: vec3<i32>) -> bool {
    if id == 0u || !(reach >= 12. && reach <= 40. && abs(d.y) <= 0.30) { return false; }
    let distance = abs(d) * reach;
    if any(abs(d) < vec3(0.02)) || tracing.steps < distance.x + distance.y + distance.z + 8. { return false; }
    let candidate = lamp_cube_candidate(id, d, lamp);
    if candidate.w == 0 { return false; }
    let base = vec3<i32>(floor(g.eye_time.xyz));
    let o = start + fract(g.eye_time.xyz);
    let voxel = candidate.xyz - base;
    if all(voxel == vec3<i32>(floor(o))) || any(base + vec3<i32>(floor(o + d * reach)) != lamp) {
        return false;
    }
    // 只在穿过格子内部时使用。守住边缘和端点，避免和旧步进的取样产生歧义。
    let offset = vec3<f32>(voxel) - o;
    let inverse = 1. / d;
    let a = (offset + 0.03) * inverse;
    let b = (offset + 0.97) * inverse;
    let low = min(a, b);
    let high = max(a, b);
    let near = max(low.x, max(low.y, low.z));
    let far = min(high.x, min(high.y, high.z));
    if near <= 0. || near + 0.006 >= min(far, reach - 1.75) { return false; }
    let chunk = candidate.xyz >> vec3<u32>(4u);
    let slot = grid_slot(chunk);
    if any(grid_slots[slot].chunk != chunk) || grid_slots[slot].mask.w == 0u || grid_slots[slot].filled <= 0 {
        return false;
    }
    let v = candidate.xyz & vec3(15);
    let cell = grid_cells[slot * 4096 + v.x + v.z * 16 + v.y * 256];
    let mat = cell & 0xffffu;
    return mat != 0u && (cell & GRID_SHAPED) == 0u && ((grid_materials[mat].x >> 24u) & 15u) == 0u;
}

fn lamp_visibility(id: u32, start: vec3<f32>, dir: vec3<f32>, reach: f32, lamp: vec3<i32>) -> Met {
    if lamp_cube_blocked(id, start, dir, reach, lamp) {
        return Met(MET_BLOCK, vec3<i32>(0), vec3(0.), vec3(0.), vec3(0.), 0u, 0., false);
    }
    return walk_grid_visibility(start, dir, reach, lamp, false);
}
