// 从当前不透明深度生成 4×4 和 16×16 两级最近深度。粗层接在细层下面。
@group(0) @binding(0) var scene_depth: texture_depth_2d;
@group(0) @binding(1) var depth_tiles: texture_storage_2d<r32float, write>;

var<workgroup> nearest_depth: array<f32, 64>;

@compute @workgroup_size(8, 8)
fn build_reflection_depth(
    @builtin(workgroup_id) tile: vec3<u32>,
    @builtin(local_invocation_id) lane: vec3<u32>,
    @builtin(local_invocation_index) index: u32,
) {
    let size = textureDimensions(scene_depth);
    let last = size - 1u;
    let pixel = tile.xy * 16u + lane.xy * 2u;
    // 不足整块的尾部重复边缘像素，最小值仍覆盖该块的每个有效像素。
    let a = textureLoad(scene_depth, vec2<i32>(min(pixel, last)), 0);
    let b = textureLoad(scene_depth, vec2<i32>(min(pixel + vec2(1u, 0u), last)), 0);
    let c = textureLoad(scene_depth, vec2<i32>(min(pixel + vec2(0u, 1u), last)), 0);
    let d = textureLoad(scene_depth, vec2<i32>(min(pixel + 1u, last)), 0);
    nearest_depth[index] = min(min(a, b), min(c, d));
    workgroupBarrier();

    let fine_size = (size + 3u) / 4u;
    if all(lane.xy % 2u == vec2(0u)) {
        // 每个归约线程独占这块的四个共享元素，写回左上角供下一级读取。
        let depth = min(min(nearest_depth[index], nearest_depth[index + 1u]),
            min(nearest_depth[index + 8u], nearest_depth[index + 9u]));
        nearest_depth[index] = depth;
        let fine = tile.xy * 4u + lane.xy / 2u;
        if all(fine < fine_size) {
            textureStore(depth_tiles, vec2<i32>(fine), vec4(depth, 0., 0., 0.));
        }
    }
    workgroupBarrier();

    if index == 0u {
        var depth = 1.;
        for (var y = 0u; y < 8u; y += 2u) {
            for (var x = 0u; x < 8u; x += 2u) {
                depth = min(depth, nearest_depth[y * 8u + x]);
            }
        }
        let coarse = tile.xy + vec2(0u, fine_size.y);
        textureStore(depth_tiles, vec2<i32>(coarse), vec4(depth, 0., 0., 0.));
    }
}
