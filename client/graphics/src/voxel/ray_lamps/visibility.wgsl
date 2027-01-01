// 硬件跳过长射线的空处。一旦需要材质或边界判定，保留原体素步进。
struct LampRayCoverage {
    low: vec4<f32>,
    high: vec4<f32>,
}
@group(4) @binding(0) var lamp_boxes: acceleration_structure;
@group(4) @binding(1) var<uniform> lamp_coverage: LampRayCoverage;

fn lamp_ray_in_bounds(p: vec3<f32>) -> bool {
    return all(p >= lamp_coverage.low.xyz + vec3(0.0625))
        && all(p <= lamp_coverage.high.xyz - vec3(0.0625));
}

// 给粗筛命中找一处严格在实心格内部的点。不能证明它是遮挡时继续用原步进。
fn lamp_solid_witness(start: vec3<f32>, d: vec3<f32>, reach: f32, lamp: vec3<i32>, t: f32) -> bool {
    if t <= 0. || t >= reach - 1.75 { return false; }
    let base = vec3<i32>(floor(g.eye_time.xyz));
    let o = start + fract(g.eye_time.xyz);
    if any(base + vec3<i32>(floor(o + d * reach)) != lamp) { return false; }
    let p = o + d * t;
    let f = fract(p);
    if any(f <= vec3(0.02)) || any(f >= vec3(0.98)) { return false; }
    let v = base + vec3<i32>(floor(p));
    if all(v == base + vec3<i32>(floor(o + d * GRID_STEP_EPS))) { return false; }
    let chunk = v >> vec3<u32>(4u);
    let slot = grid_slot(chunk);
    if any(grid_slots[slot].chunk != chunk) || grid_slots[slot].mask.w == 0u { return false; }
    let l = v & vec3(15);
    let cell = grid_cells[slot * 4096 + l.x + l.z * 16 + l.y * 256];
    let mat = cell & 0xffffu;
    return mat != 0u && (cell & GRID_SHAPED) == 0u && ((grid_materials[mat].x >> 24u) & 15u) == 0u;
}

fn lamp_ray_status(start: vec3<f32>, dir: vec3<f32>, reach: f32, lamp: vec3<i32>, local: bool) -> u32 {
    // 短射线和快速离开地面的射线可以很快走出体素网格的占用小块。
    if !(reach >= 12. && reach <= 40. && abs(dir.y) <= 0.30) { return MET_LIMIT; }
    let distance = abs(dir) * reach;
    // 移动灯把走完步数视为遮挡。避开分量很小的射线和步数预算可能耗尽的情况。
    let enough_steps = min(abs(dir.x), min(abs(dir.y), abs(dir.z))) >= 0.02 &&
        tracing.steps >= distance.x + distance.y + distance.z + 8.;
    if local && !enough_steps { return MET_LIMIT; }
    let origin = g.eye_time.xyz + start;
    let d = select(dir, vec3(1e-5), abs(dir) < vec3(1e-5));
    if !lamp_ray_in_bounds(origin) || !lamp_ray_in_bounds(origin + d * reach) {
        return MET_LIMIT;
    }
    // 延长一个小块的最大对角线，取到从盒子内部出发的射线的出口。
    // 距离外的候选只会增加回退。距离内还需要一个实心格作为遮挡依据。
    var query: ray_query;
    rayQueryInitialize(&query, lamp_boxes, RayDesc(
        RAY_FLAG_TERMINATE_ON_FIRST_HIT, 255u, 0., reach + 7.25, origin, d,
    ));
    while (rayQueryProceed(&query)) {}
    let hit = rayQueryGetCommittedIntersection(&query);
    if hit.kind == RAY_QUERY_INTERSECTION_NONE { return MET_NOTHING; }
    if enough_steps && lamp_solid_witness(start, d, reach, lamp, hit.t + 0.125) { return MET_BLOCK; }
    return MET_LIMIT;
}

fn lamp_opaque_status(id: u32, start: vec3<f32>, dir: vec3<f32>, reach: f32, lamp: vec3<i32>) -> u32 {
    return lamp_ray_status(start, dir, reach, lamp, id != 0u);
}

fn lamp_visibility(id: u32, start: vec3<f32>, dir: vec3<f32>, reach: f32, lamp: vec3<i32>) -> Met {
    let status = lamp_opaque_status(id, start, dir, reach, lamp);
    if status != MET_LIMIT {
        return Met(status, vec3<i32>(0), vec3(0.), vec3(0.), vec3(0.), 0u, 0., false);
    }
    return walk_grid_visibility(start, dir, reach, lamp, false);
}
