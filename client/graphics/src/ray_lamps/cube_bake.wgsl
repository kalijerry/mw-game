// 保存候选格子。此通道只负责查询，贴图与步进语义在取样时核对。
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
    var packed = 0u;
    if hit.kind == RAY_QUERY_INTERSECTION_TRIANGLE {
        let base = floor(lamp.xyz);
        let relative = vec3<u32>(floor(lamp.xyz + direction * (hit.t + 0.125)) - base + 48.);
        packed = 0x80000000u | relative.x | (relative.y << 7u) | (relative.z << 14u);
    }
    textureStore(cache, vec2<i32>(cell.xy), i32(cell.z), vec4(packed));
}
