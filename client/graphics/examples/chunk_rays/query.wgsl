// 离屏探针，查询最近的封闭实体三角面并返回区块实例。
enable wgpu_ray_query;

struct Ray {
    origin: vec3<f32>,
    min_distance: f32,
    direction: vec3<f32>,
    max_distance: f32,
}

struct Hit {
    distance: f32,
    instance: u32,
}

@group(0) @binding(0) var scene: acceleration_structure;
@group(0) @binding(1) var<storage, read> rays: array<Ray>;
@group(0) @binding(2) var<storage, read_write> hits: array<Hit>;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&rays)) {
        return;
    }
    let ray = rays[id.x];
    var query: ray_query;
    rayQueryInitialize(&query, scene, RayDesc(
        RAY_FLAG_NONE, 255u, ray.min_distance, ray.max_distance, ray.origin, ray.direction,
    ));
    while (rayQueryProceed(&query)) {}
    let hit = rayQueryGetCommittedIntersection(&query);
    if (hit.kind == RAY_QUERY_INTERSECTION_TRIANGLE) {
        hits[id.x] = Hit(hit.t, hit.instance_custom_data);
    } else {
        hits[id.x] = Hit(-1.0, 0xffffffffu);
    }
}
