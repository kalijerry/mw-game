// 相对相机的一点落在画面哪里；z 是沿视线走了几格。
fn on_screen(p: vec3<f32>) -> vec3<f32> {
    // 抖动过的相机，画面中心方向不垂直于画面，要用画面的法线。
    let out = cross(lens.right.xyz, lens.down.xyz);
    let ahead = dot(p, out) / dot(lens.corner.xyz, out);
    let q = p / max(ahead, 1e-4) - lens.corner.xyz;
    return vec3(dot(q, lens.right.xyz) / dot(lens.right.xyz, lens.right.xyz),
        dot(q, lens.down.xyz) / dot(lens.down.xyz, lens.down.xyz), ahead);
}

// 相对相机的一点在第几个像素。
fn pixel_of(p: vec3<f32>) -> vec2<f32> {
    return floor(on_screen(p).xy * vec2<f32>(textureDimensions(depth_map)) + 0.01);
}

fn pixel_clamped(uv: vec2<f32>, size_f: vec2<f32>, last: vec2<i32>) -> vec2<i32> {
    return clamp(vec2<i32>(uv * size_f), vec2(0), last);
}

fn seek_distance(step: i32) -> f32 {
    let part = (f32(step) + 0.7) / f32(SEEK_STEPS);
    return 0.06 + SEEK_FAR * part * part;
}
