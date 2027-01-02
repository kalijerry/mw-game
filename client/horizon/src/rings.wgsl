// 层间共用世界原点，步长分别为 64、256、1024 格；行中心采样，避免滤到邻层。
@group(0) @binding(8) var terrain_bands: texture_2d<f32>;
@group(0) @binding(9) var band_linear: sampler;

fn band(p: vec2<f32>, level: i32) -> vec4<f32> {
    let step = f32(64 << u32(2 * level));
    let uv = clamp((p - u.rings.xy) / step + 80.5, vec2(0.5), vec2(159.5));
    return textureSampleLevel(terrain_bands, band_linear, (uv + vec2(0., f32(level) * 160.)) / vec2(160., 480.), 0.);
}

fn band_at(p: vec2<f32>, d: f32) -> vec4<f32> {
    var level = select(0, 1, d >= 4096.);
    level = select(level, 2, d >= 16384.);
    let edge = select(4096., 16384., level > 0);
    var v = band(p, level);
    if (level < 2 && d > 0.82 * edge) {
        v = mix(v, band(p, level + 1), smoothstep(0.82 * edge, edge, d));
    }
    return v;
}

// 从高度场出口接手。窗口在平移时，最近的一边可能早于设定视距。
fn join_distance(dir: vec2<f32>, reach: f32) -> f32 {
    let eye = (u.eye.xz - u.field.xy) / u.field.z;
    if (any(eye < vec2(0.)) || any(eye >= vec2(SIZE))) { return reach; }
    let room = select(eye, vec2(SIZE) - eye, dir >= vec2(0.));
    let edge = select(vec2(reach), room * u.field.z / max(abs(dir), vec2(1e-6)), abs(dir) >= vec2(1e-6));
    return min(reach, min(edge.x, edge.y));
}

// 四个首圈步幅内接回粗层。只在这段读取一次细场的四角，不把树冠当成山脊。
const JOIN_WIDTH = 256.;
const JOIN_COLOR_WIDTH = 24.;
const WATER_HEIGHT_TOLERANCE = 0.125;
struct Join {
    start: f32,
    cell: vec2<i32>,
    fraction: vec2<f32>,
    top: f32,
    wet: bool,
}

fn join_at(axis: vec2<f32>, start: f32, d: f32) -> Join {
    var out: Join;
    out.start = start - JOIN_WIDTH;
    if (d >= start + JOIN_WIDTH) { return out; }
    // 朝内退一点，正负方向出界时都还落在细场最后一格。
    let p = (u.eye.xz - u.field.xy + axis * max(start - 0.02, 0.)) / u.field.z;
    if (any(p < vec2(0.)) || any(p >= vec2(SIZE))) { return out; }
    out.start = start;
    out.cell = vec2<i32>(floor(p));
    out.fraction = fract(p);
    let corners = corners_of(out.cell);
    let land = blend(corners.land, out.fraction);
    let water = max(max(corners.water.x, corners.water.y), max(corners.water.z, corners.water.w));
    out.top = max(land, water);
    out.wet = water > land;
    return out;
}

fn join_weight(anchor: Join, d: f32) -> f32 {
    return smoothstep(anchor.start, anchor.start + JOIN_WIDTH, d);
}

fn joined_height(anchor: Join, d: f32, coarse: f32) -> f32 {
    if (d >= anchor.start + JOIN_WIDTH) { return coarse; }
    return mix(anchor.top, coarse, join_weight(anchor, d));
}

// 只在远裁剪面以内为外围景物分配深度。世界取样和相交仍使用实际距离。
// 与近处单调衔接，避免远物挡住真实区块。最外一圈在雾带末端消隐。
fn band_depth(distance: f32) -> f32 {
    let tail = max(distance - 2048., 0.);
    let first = 520. * (1. - exp(-tail / 850.));
    let rest = 780. * log(1. + tail / 600.) / 4.67;
    return min(distance, 2048.) + first + rest;
}

fn band_stride(d: f32) -> f32 {
    return select(64., select(256., 1024., d >= 16384.), d >= 4096.);
}

struct Entry { d: f32, found: bool }

fn coarse_entry(axis: vec2<f32>, slope_y: f32, start: f32, coarse: f32,
                pixel: f32, last: ptr<function, HighLayers>) -> Entry {
    // 显式粗档只核对撞在接缝入口的射线，用最近的一格辨认悬空的侧壁。
    let p = (u.eye.xz - u.field.xy + axis * max(start - 0.02, 0.)) / u.field.z;
    if (any(p < vec2(0.)) || any(p >= vec2(SIZE))) { return Entry(start, true); }
    let h = metres(textureLoad(ground, clamped(vec2<i32>(floor(p + 0.5))), 0).rg);
    let fine = max(h.x, h.y);
    let gap = u.eye.y + slope_y * start - fine;
    if (gap <= 0.5) { return Entry(start, true); }

    // 用端点连成坡，直接算交点。飞过整个坡仍未碰上时，接着追踪粗地表。
    let end = start + clamp((coarse - fine) * 2., 32., JOIN_WIDTH);
    let close = terrain_band(u.eye.xz + axis * end, end, pixel, last).a - (u.eye.y + slope_y * end);
    if (close < 0.) { return Entry(end, false); }
    return Entry(mix(start, end, gap / (gap + close)), true);
}

fn beyond(dir: vec3<f32>, reach: f32, top_pass: bool) -> Ground {
    let flat = length(dir.xz);
    if (flat < 1e-4) { return missed(); }
    let axis = dir.xz / flat;
    let slope_y = dir.y / flat;
    let ready = u.field.w >= -100000.;
    let start = select(reach, join_distance(axis, reach), ready);
    var d = start;
    if (u.eye.y < u.main_light.w) {
        // 倒影的地形应在水面以上，和细场使用同样的裁切高度。
        if (dir.y <= 1e-5) { return missed(); }
        d = max(d, (u.main_light.w + 0.3 - u.eye.y) / slope_y);
    }
    let limit = min(65536., u.range.y);
    if (d > limit) { return missed(); }
    let up = vec3(u.eye_proj[0][1], u.eye_proj[1][1], u.eye_proj[2][1]);
    let pixel = 2.7 / (length(up) * u.sky_side.w * flat);
    var last: HighLayers;
    let base = u.eye.y + slope_y * d;
    let full_join = top_pass || u.detail.y <= 0.;
    // 反向曲率的最高点在末端。细页可能补上粗外圈恰好没采到的峰顶。
    let margin = select(0., max(64., (u.rings.z - u.aerial.z) * 0.2), u.aerial.w > 0.);
    let high = select(u.rings.z, max(u.rings.z, u.field.w), full_join) + margin - min(0., bend(limit));
    if (slope_y >= 0. && base > high) { return missed(); }
    if (slope_y < 0. && u.eye.y + limit * slope_y > high) { return missed(); }
    // 先解析跳至整张图的上界，再依距离同步放宽步幅。
    if (base > high) {
        // 跳过必空区后向下对齐到固定步点，窗口换图时别处的山高不能改变本射线的步点。
        let entry = (u.eye.y - high) / -slope_y;
        let stride = band_stride(entry);
        d = max(d, floor(entry / stride) * stride);
    }
    var anchor: Join;
    anchor.start = start - JOIN_WIDTH;
    if (ready && full_join) { anchor = join_at(axis, start, d); }
    var back = d;
    // 最坏从零开始取样，三圈各至多 64、48、48 步，加上起终点。
    for (var i = 0; i < 162; i++) {
        let p = u.eye.xz + axis * d;
        let ground = terrain_band(p, d, pixel, &last);
        let y = u.eye.y + slope_y * d;
        var height = ground.a;
        if (full_join) { height = joined_height(anchor, d, height); }
        if (y <= height) {
            if (ready && !full_join && d == start) {
                let seam = coarse_entry(axis, slope_y, d, ground.a, pixel, &last);
                d = seam.d;
                back = d;
                if (!seam.found) {
                    let stride = band_stride(d);
                    d = min((floor(d / stride) + 1.) * stride, limit);
                    continue;
                }
            }
            // 回退细分首次穿越的一小段，消除山脊前后移动时的阶梯。
            if (back < d) {
                for (var k = 0; k < 4; k++) {
                    let mid = (back + d) * 0.5;
                    var h = terrain_band(u.eye.xz + axis * mid, mid, pixel, &last).a;
                    if (full_join) { h = joined_height(anchor, mid, h); }
                    if (u.eye.y + slope_y * mid > h) { back = mid; } else { d = mid; }
                }
            }
            let at = u.eye.xz + axis * d;
            let v = terrain_band(at, d, pixel, &last);
            let t = band_depth(d / flat);
            if (top_pass) {
                // 只有还贴着细场或粗场水位的部分才画水面，接缝里的斜坡照常画实地。
                let weight = join_weight(anchor, d);
                let height = mix(anchor.top, v.a, weight);
                let coarse_water = v.r < -0.4 && abs(height - v.a) <= WATER_HEIGHT_TOLERANCE;
                let fine_water = weight < 1. && anchor.wet && abs(height - anchor.top) <= WATER_HEIGHT_TOLERANCE;
                if (coarse_water || fine_water) {
                    var water = on_water(vec2(-1), dir, flat, t);
                    water.flat_distance = d;
                    return water;
                }
            }
            let coarse_step = max(32., d / 64.);
            let w = select(coarse_step, min(coarse_step, last.fine.stride), last.fine.slot != 0u);
            let hx = terrain_band(at + vec2(w, 0.), d, pixel, &last).a;
            let hz = terrain_band(at + vec2(0., w), d, pixel, &last).a;
            let tilt = u.controls.x * axis * d;
            var lean = vec3((v.a - hx) / w + tilt.x, 1., (v.a - hz) / w + tilt.y);
            // 粗层表达的是一片地表的平均色。缓和单格裸岩、沙滩和雪地的色差，
            // 随距离增加让坡面光照和空气透视承担主要轮廓。
            let rgb = pow(vec3(max(v.r, 0.125), v.gb), vec3(2.2));
            let gray = dot(rgb, vec3(0.213, 0.715, 0.072));
            let slope_color = vec3(0.057, 0.091, 0.121) + gray * vec3(0.15, 0.18, 0.22);
            let fade = 0.52 + 0.44 * smoothstep(1800., 6000., d);
            var albedo = mix(rgb * 0.64, slope_color, fade);
            // 保留取样地表里偏绿的色差，提亮暗叶色。水和中性的雪、岩沿用粗地色。
            let green = min(v.g - v.r, v.g - v.b);
            let foliage = smoothstep(0.008, 0.10, green) * smoothstep(0., 0.12, v.r);
            let grove = vec3(0.027, 0.058, 0.047) + rgb * 0.67;
            albedo = mix(albedo, grove, 0.82 * foliage);
            // 俯瞰时外围占据大半画面。保留近圈山石、雪带的原色，向地平线逐渐褪去。
            let clear = smoothstep(640., 2050., u.eye.y - u.aerial.z) * smoothstep(0.03, 0.46, -dir.y);
            albedo = mix(albedo, rgb, clear * (1. - smoothstep(2500., 11000., d)));
            if (top_pass && d < anchor.start + JOIN_WIDTH) {
                let offset = d - anchor.start;
                let s = clamp(offset / JOIN_WIDTH, 0., 1.);
                let change = 1.5 * s * (1. - s) * (v.a - anchor.top) / JOIN_WIDTH;
                lean -= vec3(axis.x, 0., axis.y) * change;
                // 只在出口附近取细场地色，避免把一个取样点沿坡拖成长条。
                if (offset < JOIN_COLOR_WIDTH) {
                    let block = anchor.fraction * u.field.z;
                    let tint = ground_color(anchor.cell, block, anchor.top - 0.01);
                    let tint_weight = 1. - smoothstep(0., JOIN_COLOR_WIDTH, offset);
                    albedo = mix(albedo, pow(tint, vec3(2.2)), tint_weight);
                }
            }
            return Ground(true, vec2(0), normalize(lean), d, t, u.eye.xyz + dir * t, albedo, false, 1.);
        }
        if (d >= limit) { break; }
        back = d;
        let stride = band_stride(d);
        d = min((floor(d / stride) + 1.) * stride, limit);
    }
    return missed();
}
