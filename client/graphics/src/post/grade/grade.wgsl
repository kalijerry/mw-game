// 仅在增强合成路径使用。按段跳过，掩码对整帧一致。
struct Grade {
    balance: vec4<f32>, // 白平衡和启用位
    basic: vec4<f32>,   // 对比度、轴心、自然饱和度、高光压缩
    zones: array<vec4<f32>, 3>, // 第一个 w 存暗部抬升
    hsl: array<vec4<f32>, 8>,
    lift: vec4<f32>,
    inv_gamma: vec4<f32>,
    gain: vec4<f32>,
    curve: array<vec4<f32>, 6>,
    split: array<vec4<f32>, 2>,
    slope: vec4<f32>,
    offset: vec4<f32>,
    power: vec4<f32>, // w 存饱和度
}

fn grade_basic(lin: vec3<f32>) -> vec3<f32> {
    let b = params.grade.basic;
    var c = lin * params.grade.balance.rgb;
    let y = luma(c);
    c += params.grade.zones[0].w * (1. - smoothstep(0., 0.35, y));
    c = max((c - b.y) * b.x + b.y, vec3(0.));
    let hi = max(c.r, max(c.g, c.b));
    let lo = min(c.r, min(c.g, c.b));
    let vibrance = b.z * lo / max(hi, 1e-6);
    c = max(c + (c - luma(c)) * vibrance, vec3(0.));
    // 高光段压缩只调亮度比例，保持通道间比例。
    let over = max(luma(c) - 0.6, 0.);
    return c * ((0.6 + over / (1. + b.w * over)) / (0.6 + over));
}

fn grade_zones(c: vec3<f32>) -> vec3<f32> {
    let y = luma(c);
    let low = 1. - smoothstep(0.02, 0.18, y);
    let high = smoothstep(0.18, 1., y);
    let tint = low * params.grade.zones[0].rgb
        + (1. - low - high) * params.grade.zones[1].rgb
        + high * params.grade.zones[2].rgb;
    return max(c + tint * y, vec3(0.));
}

// 六个主色区间细分出橙和紫。只读相邻两档，红色在首尾连续。
fn grade_hsl(c: vec3<f32>) -> vec3<f32> {
    let hi = max(c.r, max(c.g, c.b));
    let lo = min(c.r, min(c.g, c.b));
    let delta = hi - lo;
    if delta < 1e-6 { return c; }
    var h = (c.g - c.b) / delta;
    if hi != c.r {
        h = select(4. + (c.r - c.g) / delta, 2. + (c.b - c.r) / delta, hi == c.g);
    }
    h = select(h, h + 6., h < 0.);
    let band = h + min(1., h) + clamp(h - 4., 0., 1.);
    let i = u32(band) % 8u;
    let adj = mix(params.grade.hsl[i].xyz, params.grade.hsl[(i + 1u) % 8u].xyz,
                  smoothstep(0., 1., fract(band)));
    // 只归一化超过显示白的颜色，调完恢复原有亮度范围。
    let scale = max(1., hi);
    let l = (hi + lo) * 0.5 / scale;
    let sat = delta / max(1e-6, scale * (1. - abs(2. * l - 1.)));
    let new_l = saturate(l + 0.5 * adj.z * sat);
    let chroma = (1. - abs(2. * new_l - 1.)) * saturate(sat * (1. + adj.y));
    let hue = h / 6. + adj.x;
    let rgb = saturate(abs(fract(hue + vec3(0., 2. / 3., 1. / 3.)) * 6. - 3.) - 1.);
    return (new_l + (rgb - 0.5) * chroma) * scale;
}

fn grade_scene(lin: vec3<f32>, mask: u32) -> vec3<f32> {
    var c = lin;
    if (mask & 1u) != 0u { c = grade_basic(c); }
    if (mask & 2u) != 0u { c = grade_zones(c); }
    if (mask & 4u) != 0u { c = grade_hsl(c); }
    return c;
}

fn grade_curve(x: f32) -> f32 {
    let index = u32(x >= 0.1) + u32(x >= 0.25) + u32(x >= 0.5) + u32(x >= 0.75) + u32(x >= 0.9);
    let spans = array<vec2<f32>, 6>(
        vec2(0., 10.), vec2(0.1, 1./0.15), vec2(0.25, 4.),
        vec2(0.5, 4.), vec2(0.75, 1./0.15), vec2(0.9, 10.));
    let t = saturate((x - spans[index].x) * spans[index].y);
    let p = params.grade.curve[index];
    return ((p.x * t + p.y) * t + p.z) * t + p.w;
}

// 色度方向与亮度权重正交。最先触及色域边界的通道限制整组偏移，避免逐通道截断带来明暗跳变。
fn grade_split(c: vec3<f32>) -> vec3<f32> {
    let y = luma(c);
    let dir = mix(params.grade.split[0].rgb, params.grade.split[1].rgb, smoothstep(0.22, 0.78, y));
    let room = select(c, 1. - c, dir >= vec3(0.)) / max(abs(dir), vec3(1e-6));
    let intensity = min(y * (1. - y), min(room.r, min(room.g, room.b)));
    return c + dir * intensity;
}

fn grade_display(display: vec3<f32>, mask: u32) -> vec3<f32> {
    var c = display;
    if (mask & 8u) != 0u {
        c = pow(saturate((1. - c) * params.grade.lift.rgb + c * params.grade.gain.rgb),
                params.grade.inv_gamma.rgb);
    }
    if (mask & 16u) != 0u {
        c = saturate(vec3(grade_curve(c.r), grade_curve(c.g), grade_curve(c.b)));
    }
    if (mask & 32u) != 0u { c = grade_split(c); }
    return c;
}

fn grade_cdl(c: vec3<f32>) -> vec3<f32> {
    let v = pow(saturate(c * params.grade.slope.rgb + params.grade.offset.rgb), params.grade.power.rgb);
    return saturate(mix(vec3(luma(v)), v, params.grade.power.w));
}
