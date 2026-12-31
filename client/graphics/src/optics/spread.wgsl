// 亮点类：光斑、光环、雾化眩光、污渍。都是定量取样，和灯数无关。
@group(0) @binding(7) var mask: texture_2d<f32>;

// 取样间距换成金字塔级别：间距比像素大时读粗一级，不出一圈圈的点。
fn level_for(spacing: f32) -> f32 {
    return log2(max(spacing * f32(textureDimensions(src).y), 1.0));
}

// 光阑形状的小卷积：六边形点阵，外圈减半让边缘不生硬。
@fragment fn spots(in: Screen) -> @location(0) vec4<f32> {
    let rings = i32(u.q.x);
    let radius = 0.028;
    let gap = radius / f32(rings);
    let lod = floor(level_for(gap) + 0.5);
    let turn = mat2x2<f32>(0.9659, 0.2588, -0.2588, 0.9659);
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var i = -rings; i <= rings; i++) {
        for (var j = max(-rings, -rings - i); j <= min(rings, rings - i); j++) {
            let ring = max(max(abs(i), abs(j)), abs(i + j));
            let out = f32(ring) / f32(rings);
            let w = select(0.75 + 0.6 * out * out, 0.55, ring == rings);
            let o = turn * vec2<f32>(f32(i) + 0.5 * f32(j), 0.866 * f32(j)) * gap;
            let uv = in.uv + o / vec2<f32>(u.view.x, 1.0);
            sum += w * textureSampleLevel(src, linear_clamp, uv, lod).rgb;
            weight += w;
        }
    }
    return vec4<f32>(sum / weight * 0.34 * u.a.z, 0.0);
}

// 在低一级上沿圆环取样；三色半径略不同，成淡彩细环。
@fragment fn halo(in: Screen) -> @location(0) vec4<f32> {
    let count = i32(u.q.y);
    let radius = 0.085;
    // 图本来就很小时用原级，再降一级环就糊没了。
    let finest = select(1.0, 0.0, textureDimensions(src).y < 100u);
    let lod = max(ceil(level_for(radius * 6.2831853 / f32(count)) - 0.25), finest);
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < count; i++) {
        let a = (f32(i) + 0.5) * 6.2831853 / f32(count);
        let o = vec2<f32>(cos(a) / u.view.x, sin(a)) * radius;
        sum.r += textureSampleLevel(src, linear_clamp, in.uv + o * 1.045, lod).r;
        sum.g += textureSampleLevel(src, linear_clamp, in.uv + o, lod).g;
        sum.b += textureSampleLevel(src, linear_clamp, in.uv + o * 0.955, lod).b;
    }
    return vec4<f32>(sum / f32(count) * 0.15 * u.b.x, 0.0);
}

// 光斑、光环和星芒先画在亮点图的分辨率上，省一大半取样，再整张叠上来。
@fragment fn lift(in: Screen) -> @location(0) vec4<f32> {
    return vec4<f32>(tent(in.uv, 0.0), 0.0);
}

// src 是放大链里最细的宽模糊。
@fragment fn haze(in: Screen) -> @location(0) vec4<f32> {
    return vec4<f32>(tent(in.uv, 0.0) * 0.3 * u.b.z, 0.0);
}

@fragment fn dirt(in: Screen) -> @location(0) vec4<f32> {
    let m = textureSampleLevel(mask, linear_clamp, in.uv, 0.0).r;
    let c = tent(in.uv, 0.0);
    // 只在真有光照过来的地方显出来，远处那点余光不把整屏的灰点出来。
    let l = luma(c) * exposure();
    return vec4<f32>(c * (l / (l + 0.025)) * m * 2.2 * u.b.y, 0.0);
}
