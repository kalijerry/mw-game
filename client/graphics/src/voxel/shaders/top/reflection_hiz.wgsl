// 主视图不透明深度的分块最近值。平面倒影相机绑定 1×1 占位图。
@group(1) @binding(17) var reflection_depth_map: texture_2d<f32>;

fn reflection_hiz_active() -> bool {
    return textureDimensions(reflection_depth_map).y > 1u;
}

// 在相机前的直线投影沿每轴单调，端点框覆盖中间的原始步点。
// 留出像素与眼空间余量，离近平面、画面边缘或分块边界太近时仍逐步读原深度。
fn reflection_hiz_clear(s: vec3<f32>, end: vec3<f32>, size: vec2<f32>, slack: f32) -> bool {
    if !(min(s.z, end.z) > lens.planes.x + slack) { return false; }
    let lo = min(s.xy, end.xy) * size - 1.;
    let hi = max(s.xy, end.xy) * size + 1.;
    if !all(lo > vec2(0.)) || !all(hi < size) { return false; }
    let first = vec2<i32>(lo);
    let last = vec2<i32>(hi);
    var tile = first / 4;
    if any(tile != last / 4) {
        tile = first / 16;
        if any(tile != last / 16) { return false; }
        tile.y += (i32(size.y) + 3) / 4;
    }
    let nearest = textureLoad(reflection_depth_map, tile, 0).r;
    return max(s.z, end.z) + slack < ahead_of(nearest);
}
