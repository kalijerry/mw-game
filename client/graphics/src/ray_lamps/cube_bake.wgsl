// 记录从灯出发到最近遮挡盒的距离。零表示没有候选，不能据此断定可见。
@group(0) @binding(0) var lamp_boxes: acceleration_structure;
@group(1) @binding(0) var<uniform> directions: LampDirections;
@group(1) @binding(1) var cache: texture_storage_2d_array<r32uint, write>;

@compute @workgroup_size(8, 8)
fn bake(@builtin(global_invocation_id) cell: vec3<u32>) {
    let size = vec2<f32>(textureDimensions(cache));
    let direction = lamp_cube_vector(cell.z % 6u, ((vec2<f32>(cell.xy) + 0.5) / size) * 2. - 1.);
    let lamp = directions.lamps[cell.z / 6u];
    var query: ray_query;
    rayQueryInitialize(&query, lamp_boxes, RayDesc(
        RAY_FLAG_NONE, 255u, 0., lamp.w, lamp.xyz, direction,
    ));
    while (rayQueryProceed(&query)) {}
    let hit = rayQueryGetCommittedIntersection(&query);
    let depth = select(0., hit.t, hit.kind == RAY_QUERY_INTERSECTION_TRIANGLE);
    textureStore(cache, vec2<i32>(cell.xy), i32(cell.z), vec4(bitcast<u32>(depth)));
}
