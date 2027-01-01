// 原生离屏和游戏打光默认沿用同一份体素步进。
fn lamp_opaque_status(id: u32, start: vec3<f32>, dir: vec3<f32>, reach: f32, lamp: vec3<i32>) -> u32 {
    return MET_LIMIT;
}

fn lamp_visibility(id: u32, start: vec3<f32>, dir: vec3<f32>, reach: f32, lamp: vec3<i32>) -> Met {
    return walk_grid_visibility(start, dir, reach, lamp, false);
}
