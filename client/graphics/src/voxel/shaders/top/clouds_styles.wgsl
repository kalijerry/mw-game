// 天气与日照仍由世界驱动。云图、倒影、云影和近景共用同一组形态参数。
fn styled_clouds() -> bool { return cloud_grains.sampling.x > 0.; }

fn style_weather(amount: f32, kind: f32) -> vec2<f32> {
    let shape = cloud_grains.shape;
    let field = clamp(amount + (shape.x - 0.5) * 1.4, -1., 1.);
    let variety = clamp(kind * 0.5 + (1. - shape.y) * 0.5 + 0.3 * (shape.z - 1.), 0., 1.);
    return vec2(field, variety);
}

// 不延长近处步距。远方斜穿云底时，多走一段避免只采到稀薄的云脚。
fn style_span(near: f32, end: f32, reach: f32) -> f32 {
    return min(min(end, cloud_grains.sampling.x), near + max(reach, 0.28 * near));
}

fn style_fade(d: f32) -> f32 {
    let t = d / cloud_grains.sampling.x;
    return exp(-2.4 * t) * (1. - smoothstep(0.70, 1., t));
}

// 与原双瓣相函数一致。阶数增加时不用再朝太阳采云，只衰减已估计的光学厚度。
// 高阶时两瓣都趋于均匀，保留关于各向异性系数的一阶项，避免重复求幂。
fn style_lobe(c: f32, a: f32) -> f32 {
    let x = max(1. + a * a - 2. * a * c, 1e-3);
    return (1. - a * a) * inverseSqrt(x) / x;
}

fn style_glow(depth: f32, c: f32, direct: f32, fade: f32) -> f32 {
    let orders = i32(cloud_grains.sampling.y);
    var tau = depth;
    var power = 1.;
    var sharp = 1.;
    var sum = 0.;
    for (var k = 0; k < orders; k++) {
        // 双瓣的一阶系数为 3 × (0.55 × 0.82 − 0.45 × 0.35)。
        var phase = 1. + 0.8805 * sharp * c;
        if k < 4 {
            phase = mix(style_lobe(c, -0.35 * sharp), min(style_lobe(c, 0.82 * sharp), 9.), 0.55);
        }
        sum += select(power, direct, k == 0) * phase * exp(-tau);
        tau *= fade;
        power *= 0.6;
        sharp *= 0.5;
    }
    return sum * 0.36;
}
