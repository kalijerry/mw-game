// 日月露出几成：在圆面里按黄金角取深度，再跟上一帧按时间混合。横向第 0 个是太阳。
@fragment fn visible(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let i = u32(pos.x);
    let sky = u.at[i];
    var now = 0.0;
    if sky.w > 0.5 {
        let dims = vec2<f32>(textureDimensions(depth_map));
        let count = i32(u.view.y);
        var inside = vec2<f32>(0.0); // 画内露出数、画内总数
        var edged = 0.0;
        for (var k = 0; k < count; k++) {
            let r = sqrt((f32(k) + 0.5) / f32(count)) * sky.z;
            let a = f32(k) * 2.399963;
            let uv = sky.xy + vec2<f32>(cos(a) / u.view.x, sin(a)) * r;
            let at = min(clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)) * dims, dims - 1.0);
            // 深度等于天空才算露出。
            let open = step(1.0, textureLoad(depth_map, vec2<i32>(at), 0));
            edged += open;
            if all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0)) {
                inside += vec2<f32>(open, 1.0);
            }
        }
        // 整个圆面都出了画，就沿用画面边缘那一圈，过渡才连续。
        now = select(edged / f32(count), inside.x / max(inside.y, 1.0), inside.y > 0.0);
        let out = max(max(-sky.xy, sky.xy - 1.0), vec2<f32>(0.0)) * vec2<f32>(u.view.x, 1.0);
        now *= 1.0 - smoothstep(0.0, 0.2, length(out));
    }
    let was = textureLoad(src, vec2<i32>(i32(i), 0), 0).r;
    return vec4<f32>(mix(was, now, u.view.z), 0.0, 0.0, 1.0);
}
