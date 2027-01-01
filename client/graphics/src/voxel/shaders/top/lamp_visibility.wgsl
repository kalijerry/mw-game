// 原生离屏和游戏打光默认沿用同一份体素步进。
fn lamp_visibility(local: bool, start: vec3<f32>, dir: vec3<f32>, reach: f32, lamp: vec3<i32>) -> Met {
    return walk_grid_visibility(start, dir, reach, lamp, false);
}
