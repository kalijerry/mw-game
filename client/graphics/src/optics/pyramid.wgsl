// 亮点金字塔：提亮部、缩小、放大。
@fragment fn extract(in: Screen) -> @location(0) vec4<f32> {
    let e = exposure();
    let n = i32(u.q.z);
    // 一个目标像素对应的那块画面，分成 n×n 次双线性取样铺满。
    let block = 1.0 / p.xy;
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var y = 0; y < n; y++) {
        for (var x = 0; x < n; x++) {
            let o = (vec2<f32>(f32(x), f32(y)) + 0.5) / f32(n) - 0.5;
            let c = textureSampleLevel(src, linear_clamp, in.uv + o * block, 0.0).rgb;
            let b = bright_part(c, e);
            // 按亮度压权重，单像素的闪点不会一跳一跳。
            let w = 1.0 / (1.0 + 0.25 * luma(b) * e);
            sum += b * w;
            weight += w;
        }
    }
    return vec4<f32>(sum / weight, 1.0);
}

@fragment fn down(in: Screen) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(src));
    var sum = 4.0 * textureSampleLevel(src, linear_clamp, in.uv, 0.0).rgb;
    for (var i = 0u; i < 4u; i++) {
        let o = vec2<f32>(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
        sum += textureSampleLevel(src, linear_clamp, in.uv + o * t, 0.0).rgb;
    }
    return vec4<f32>(sum / 8.0, 1.0);
}

// p.x 是更宽一级占的份额；混合到已有的本级上，总量不变。
@fragment fn up(in: Screen) -> @location(0) vec4<f32> {
    return vec4<f32>(tent(in.uv, 0.0), p.x);
}
