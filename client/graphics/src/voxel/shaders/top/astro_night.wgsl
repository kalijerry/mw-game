// 天文星空，不上传额外纹理。日光块中天光系数未占用的 w 依次是星光、闪烁、银河、月光倍率。
// air.w 为 0 时用原天空，1 方盘，2 圆盘，3 实寸圆盘。
fn astro_square(dir: vec3<f32>, body: vec3<f32>) -> f32 {
    let tangent = cross(vec3(0., 1., 0.), body);
    let right = normalize(select(vec3(1., 0., 0.), tangent, dot(tangent, tangent) > 1e-8));
    let p = abs(vec2(dot(dir, right), dot(dir, cross(body, right))));
    return max(p.x, p.y);
}

fn astro_noise(p: vec2<f32>) -> f32 {
    let id = vec2<i32>(floor(p));
    let t = smoothstep(vec2(0.), vec2(1.), fract(p));
    let a = mix(cell_hash(id), cell_hash(id + vec2(1, 0)), t.x);
    let b = mix(cell_hash(id + vec2(0, 1)), cell_hash(id + vec2(1, 1)), t.x);
    return mix(a, b, t.y);
}

// 在倾斜的银道面上取两维连续坐标。没有经度接缝；暗尘沿亮带蜿蜒，向两翼淡出。
fn astro_galaxy(d: vec3<f32>, lat: f32) -> vec3<f32> {
    if abs(lat) > 0.46 || day.sky[2].w <= 0. { return vec3(0.); }
    let basis = vec2(d.x - 0.75 * d.z, d.y + 0.6 * d.z);
    let clouds = astro_noise(basis * 8. + lat * 13.);
    let wisps = astro_noise(basis * 41. - lat * 32.);
    let lane = lat + (clouds - 0.5) * 0.085 + (wisps - 0.5) * 0.03;
    let dust = 1. - 0.86 * exp(-lane * lane * 680.);
    let band = exp(-lat * lat * 32.) * (1. - smoothstep(0.30, 0.46, abs(lat)));
    let core = smoothstep(-0.5, 1.15, basis.y);
    let glow = (0.48 + clouds * 0.6 + 0.45 * wisps) * (0.55 + core);
    let tint = mix(vec3(0.44, 0.67, 1.), vec3(1., 0.8, 0.64), core);
    return tint * (0.012 * day.sky[2].w * glow * band * dust);
}

// 两个等积圆盘覆盖全天，半径平方为 1 - |y|。每格用整数种子选出至多一颗星。
// 只反投影当前候选，按真正角距和像素足迹画星点，避免极区挤成一团。
fn astro_star(d: vec3<f32>, lat: f32, height: f32, pixel: f32) -> vec3<f32> {
    let grid = 64. * d.xz * inverseSqrt(1. + abs(d.y));
    let cell = floor(grid);
    let id = vec2<i32>(cell) + vec2(select(131, 397, d.y > 0.), 709);
    let seed = cell_hash(id);
    if seed > 0.18 + 0.45 * exp(-lat * lat * 48.) { return vec3(0.); }
    let jitter = vec2(cell_hash(id + vec2(13, 79)), cell_hash(id + vec2(71, 29)));
    let at = (cell + 0.20 + jitter * 0.6) / 64.;
    let r2 = dot(at, at);
    if r2 > 1. { return vec3(0.); }
    let side = select(-1., 1., d.y > 0.);
    let center = vec3(at * sqrt(2. - r2), (1. - r2) * side).xzy;
    let delta = d - center;
    let d2 = dot(delta, delta) / (pixel * pixel);
    if d2 > 4. { return vec3(0.); }
    let rank = cell_hash(id + vec2(59, 23));
    let temp = cell_hash(id + vec2(37, 101));
    let warm = mix(vec3(1., 0.42, 0.18), vec3(1., 0.97, 0.88), smoothstep(0., 0.54, temp));
    let tint = mix(warm, vec3(0.49, 0.68, 1.), smoothstep(0.54, 1., temp));
    // 越低穿过的空气越多。两种不同频率的扰动避免整片星星同时闪。
    let t = g.eye_time.w * (2. + rank * 4.);
    let variation = 0.6 * sin(t + temp * 173.) + 0.4 * sin(1.73 * t + seed * 251.);
    let pulse = 1. + day.sky[1].w * (0.56 - 0.4 * height) * variation;
    let intensity = (0.003 + 0.16 * pow(rank, 12.)) * exp(-d2 * (2.8 - rank));
    return tint * intensity * pulse * day.sky[0].w;
}

fn astro_night(dir: vec3<f32>, pixel: f32) -> vec3<f32> {
    if day.moon_light.w <= 0. || dir.y <= 0. || day.cloud.w >= 0.6 { return vec3(0.); }
    if day.sky[0].w <= 0. && day.sky[2].w <= 0. { return vec3(0.); }
    // 跟随昼夜自转。沿日行轨道的法线确定天极，直视天顶也不翻转。
    let normal = normalize(vec3(0.44, 0., -0.9));
    let axis = select(normal, vec3(0., 1., 0.), abs(dot(normal, day.sun.xyz)) > 0.999);
    let v = normalize(cross(axis, day.sun.xyz));
    let pole = cross(day.sun.xyz, v);
    let d = vec3(dot(dir, day.sun.xyz), dot(dir, pole), dot(dir, v));
    let lat = dot(d, normalize(vec3(0.73, -0.43, 0.53)));
    var result = astro_galaxy(d, lat);
    if day.sky[0].w > 0. {
        result += astro_star(d, lat, dir.y, max(0.0001, pixel));
    }
    return result;
}
