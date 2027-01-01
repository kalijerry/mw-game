// 快门时间相对帧间隔的倍数，长曝光时改为当前帧占总曝光时间的比例。
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var<uniform> fraction: f32;
@group(0) @binding(2) var velocity: texture_2d<f32>;
@group(0) @binding(3) var depth: texture_depth_2d;
@group(0) @binding(4) var linear_sampler: sampler;

@vertex fn vs(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    let p = vec2(f32((k << 1u) & 2u), f32(k & 2u));
    return vec4(p.x * 2. - 1., 1. - p.y * 2., 0., 1.);
}

// 直接混合均值，避免累加高亮区时超过半精度范围。颜色始终在测光和映射之前。
@fragment fn accumulate(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let c = textureLoad(scene, vec2<i32>(p.xy), 0).rgb;
    return vec4(clamp(c, vec3(0.), vec3(65504.)), fraction);
}

@fragment fn motion(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(scene));
    let guide = vec2<f32>(textureDimensions(velocity));
    let uv = p.xy / size;
    let at = vec2<i32>(uv * guide);
    let center = textureLoad(scene, vec2<i32>(p.xy), 0).rgb;
    // 速度已经去除了时域抖动，单位是整幅宽高。限制快门跨度，避免传送时长距离拉丝。
    let delta = textureLoad(velocity, at, 0).xy * size * fraction;
    let span = length(delta);
    if !(span > 1.) { return vec4(center, 1.); }
    let width = min(span, 32.);
    let pairs = min(8, i32(ceil(width * 0.5)));
    let step = delta * (width / span) / (size * f32(pairs * 2 + 1));
    let z = textureLoad(depth, at, 0);
    let threshold = max(0.00001, (1. - z) * 0.08);
    var color = center;
    var weight = 1.;
    // 只沿速度方向成对取样，越过深度断层和屏幕边缘的样本不计入分母。
    for (var k = 1; k <= pairs; k++) {
        for (var side = -1; side <= 1; side += 2) {
            let pos = uv + step * f32(k * side);
            if any(pos < vec2(0.)) || any(pos >= vec2(1.)) { continue; }
            let other = textureLoad(depth, vec2<i32>(pos * guide), 0);
            let w = 1. - smoothstep(threshold, threshold * 2., abs(other - z));
            color += textureSampleLevel(scene, linear_sampler, pos, 0.).rgb * w;
            weight += w;
        }
    }
    return vec4(color / weight, 1.);
}
