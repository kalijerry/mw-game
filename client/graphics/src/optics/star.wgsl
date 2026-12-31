// 星芒：沿一个方向分三级拉长模糊，步长逐级放大四倍，接起来没有断点。
// p：xy 是一步在画面上的位移，z 是一步占几成芒长，w 是读源图的级别。
fn streak(uv: vec2<f32>, stretch: f32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var i = -3; i <= 3; i++) {
        let w = exp(-abs(f32(i)) * p.z * 3.2);
        sum += w * textureSampleLevel(src, linear_clamp, uv + p.xy * (f32(i) * stretch), p.w).rgb;
        weight += w;
    }
    return sum / weight;
}

@fragment fn grade(in: Screen) -> @location(0) vec4<f32> {
    return vec4<f32>(streak(in.uv, 1.0), 1.0);
}

// 最后一级直接叠到结果上；三色步长略不同，芒梢带一点色散。
@fragment fn rays(in: Screen) -> @location(0) vec4<f32> {
    let c = vec3<f32>(streak(in.uv, 1.07).r, streak(in.uv, 1.0).g, streak(in.uv, 0.93).b);
    return vec4<f32>(c * 0.17 * u.a.w, 0.0);
}
