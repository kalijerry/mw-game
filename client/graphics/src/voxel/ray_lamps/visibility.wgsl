// 任意粗筛命中都沿用体素步进，保留贴图、形状、灯格和距离规则。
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

fn lamp_ray_clear(start: vec3<f32>, dir: vec3<f32>, reach: f32, check_steps: bool) -> bool {
    if !(reach > 0.01 && reach <= 40.) { return false; }
    let distance = abs(dir) * reach;
    // 移动灯把走完步数视为遮挡。避开分量很小的射线和步数预算可能耗尽的情况。
    if check_steps && (min(abs(dir.x), min(abs(dir.y), abs(dir.z))) < 0.02 ||
        tracing.steps < distance.x + distance.y + distance.z + 8.) {
        return false;
    }
    let origin = g.eye_time.xyz + start;
    let d = select(dir, vec3(1e-5), abs(dir) < vec3(1e-5));
    if !lamp_ray_in_bounds(origin) || !lamp_ray_in_bounds(origin + d * reach) {
        return false;
    }
    // 延长一个小块的最大对角线，取到从盒子内部出发的射线的出口。
    // 距离外的候选只会增加回退。盒子从外部命中时也不直接判断遮挡。
    var query: ray_query;
    rayQueryInitialize(&query, lamp_boxes, RayDesc(
        RAY_FLAG_TERMINATE_ON_FIRST_HIT, 255u, 0., reach + 7.25, origin, d,
    ));
    while (rayQueryProceed(&query)) {}
    return rayQueryGetCommittedIntersection(&query).kind == RAY_QUERY_INTERSECTION_NONE;
}

fn lamp_ray_visibility(check_steps: bool, start: vec3<f32>, dir: vec3<f32>, reach: f32, lamp: vec3<i32>, require_ready: bool) -> Met {
    if !require_ready && lamp_ray_clear(start, dir, reach, check_steps) {
        return Met(MET_NOTHING, vec3<i32>(0), vec3(0.), vec3(0.), vec3(0.), 0u, 0., false);
    }
    return walk_grid_visibility(start, dir, reach, lamp, require_ready);
}
