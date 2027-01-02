// 外圈深度压进了远裁剪面，后续屏幕雾无法区分同一深度附近的远山。
// 普通雾已经覆盖绘制深度，只补 band_depth 压掉的那段路。
fn aerial_share(hit: Ground) -> f32 {
    let d = hit.flat_distance;
    let shown = max(length(hit.at.xz - u.eye.xz), 1.);
    let run = max(0., d - max(shown, 2048.));
    // 用未压缩的高度估计贴地的雾量，抬高视点后仍能看清下面的群峰。
    let rise = (hit.at.y - u.eye.y) * (d / shown);
    let height = u.eye.y + rise;
    let valley = 1. - smoothstep(64., 265., height);
    let thick = mix(0.54, 1.0, valley) * mix(1., 0.68, smoothstep(400., 1400., u.eye.y));
    return run * thick / (run * thick + 6500.);
}

// 天光决定背光面的蓝色，靠近日月方向的光额外进入视线。
// 所有颜色来自本帧照明，阴天、夜间和水中倒影沿用同一份光照。
fn through_air(rgb: vec3<f32>, hit: Ground) -> vec3<f32> {
    if (u.rings.w <= 0. || hit.flat_distance <= 2048.) { return rgb; }
    // at 和 distance 使用同一份压缩距离。近处刚接管地面时交点可能就在眼前。
    let dir = (hit.at - u.eye.xyz) / max(hit.distance, 1.);
    let sun = clamp(dot(dir, u.sun.xyz), 0., 1.);
    let forward = sun * sun * sun * sun;
    let side = u.sky_side.rgb * vec3(0.69, 0.86, 1.08);
    let beam = u.main_light.rgb * (vec3(0.028, 0.052, 0.086) + 0.094 * forward);
    let scatter = side + beam;
    let share = aerial_share(hit);
    return mix(rgb, scatter, share);
}

// 以镜头正下方的切平面为基准。正曲率把地表压低，负曲率把它抬高。
// 曲率只影响投影和光照，查表始终使用未弯曲的水平世界坐标。
fn bend(d: f32) -> f32 {
    return 0.5 * u.controls.x * d * d;
}

// h + t*dir.y + bend(t*length(dir.xz)) = 0，取镜头前方最近的根。
// 朝下时有理化分母，曲率趋于零也稳定；朝上只有反向曲率能看见地面。
fn projected_surface(h: f32, dir: vec3<f32>) -> f32 {
    if (u.controls.x == 0.) {
        if (dir.y >= -0.00001) { return -1.; }
        return h / -dir.y;
    }
    let k = u.controls.x * dot(dir.xz, dir.xz);
    let discriminant = dir.y * dir.y - 2. * k * h;
    if (discriminant < 0.) { return -1.; }
    let root = sqrt(discriminant);
    if (dir.y < 0.) { return 2. * h / (root - dir.y); }
    if (k >= 0.) { return -1.; }
    return (root + dir.y) / -k;
}

// 同一条射线的相邻步点常在同一叶页。只复用完整邻域、无需层间过渡的叶页，
// 避免在每一步都从根节点往下走。缺页、页边和跨层仍走与俯瞰相同的查表。
fn ground_layers(p: vec2<f32>, width: f32, last: ptr<function, HighLayers>) -> HighLayers {
    let leaf = (*last).fine;
    let col = p - leaf.base;
    if (leaf.slot != 0u && ((*last).entry >> 12u) == 0u && width <= leaf.stride &&
        (*last).mix_in == 0. && all(col >= vec2(0.)) && all(col < vec2(32. * leaf.stride))) {
        return *last;
    }
    *last = high_page(p, width);
    return *last;
}

// 地面追踪只在四叉树比旧外圈细时接管。缺页或仅有粗略概览时沿用原本的连续外圈。
fn terrain_band(p: vec2<f32>, d: f32, pixel: f32, last: ptr<function, HighLayers>) -> vec4<f32> {
    var v = band_at(p, d);
    if (u.aerial.w > 0.) {
        let width = max(1., pixel * d);
        let layers = ground_layers(p, width, last);
        let fine = layers.fine;
        let stride = mix(fine.stride, layers.coarse.stride, layers.mix_in);
        let weight = 1. - smoothstep(0.45, 1., stride / max(32., d / 48.));
        if (fine.slot != 0u && weight > 0.) {
            var texel = high_read(fine, (p - fine.base) / fine.stride);
            if (layers.mix_in > 0.) {
                let parent = layers.coarse;
                let old = high_read(parent, (p - parent.base) / parent.stride);
                texel = mix(texel, old, layers.mix_in);
            }
            let wet = texel.a < 0.5;
            let color = vec3(select(texel.r, -1., wet), texel.gb);
            let height = u.aerial.z + select(texel.a + 0.225, 0., wet);
            v = mix(v, vec4(color, height), weight);
        }
    }
    v.a -= bend(d);
    return v;
}
