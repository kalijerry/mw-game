// 贴地外圈和高空俯瞰共用地表页。每个 32×32 的地表页在图集中各带一圈边缘样本。
@group(0) @binding(10) var high_tiles: texture_2d<f32>;
@group(0) @binding(11) var<uniform> high_pages: array<vec4<u32>, 896>;

struct HighPage {
    slot: u32,
    base: vec2<f32>,
    stride: f32,
}

struct HighLayers { fine: HighPage, coarse: HighPage, mix_in: f32, entry: u32 }

// 对侧比当前页粗时，在至多五列内接回共同的父层。四角同样处理，
// 否则一条粗细交界线的端点会在侧边留下小裂口。
fn high_edge(col: vec2<f32>, entry: u32) -> f32 {
    let dist = vec4(col.x, 32. - col.x, col.y, 32. - col.y);
    let mask = vec4(entry >> 12u) & vec4(1u, 2u, 4u, 8u);
    let sides = select(vec4(32.), dist, mask != vec4(0u));
    let side = min(min(sides.x, sides.y), min(sides.z, sides.w));
    let corner = vec2<u32>(step(vec2(16.), col));
    let bit = 1u << (28u + corner.x + 2u * corner.y);
    let close = min(col, vec2(32.) - col);
    return min(side, select(32., max(close.x, close.y), (entry & bit) != 0u));
}

fn high_page(p: vec2<f32>, footprint: f32) -> HighLayers {
    let root = 33554432.;
    let r = floor((p - u.aerial.xy) / root);
    var layers: HighLayers;
    if (any(r < vec2(-2.)) || any(r >= vec2(2.))) { return layers; }
    var width = footprint;
    var node = u32(r.x + 2.) + 4u * u32(r.y + 2.);
    var base = u.aerial.xy + r * root;
    var side = root;
    // 只在到达的子页里下降，扩展队列还没算完时保留最后一层完整数据。
    for (var i = 0; i <= 20; i++) {
        let entry = high_pages[node >> 2u][node & 3u];
        let slot = entry & 4095u;
        if (slot == 0u) { break; }
        let stride = side / 32.;
        layers.entry = entry;
        layers.coarse = layers.fine;
        layers.fine = HighPage(slot, base, stride);
        if (i > 0 && (entry & 0xf000f000u) != 0u) {
            let edge = high_edge((p - base) / stride, entry);
            // 转身后另一侧还在加载时，不能让极粗父层的过渡带覆盖整幅画面。
            let span = min(5., 9. * footprint / stride);
            width = max(width, 2. * stride * (1. - smoothstep(0., span, edge)));
        }
        if (stride <= width && i > 0) {
            layers.mix_in = smoothstep(1., 2., width / stride);
            break;
        }
        let child = (entry >> 16u) & 4095u;
        if (child == 0u || stride <= width) { break; }
        side *= 0.5;
        let quadrant = vec2<u32>(step(base + vec2(side), p));
        base += vec2<f32>(quadrant) * side;
        node = child + quadrant.x + 2u * quadrant.y;
    }
    return layers;
}

fn high_read(page: HighPage, col: vec2<f32>) -> vec4<f32> {
    let slot = page.slot - 1u;
    let base = vec2<f32>(vec2(slot % 60u, slot / 60u) * 34u + 1u);
    let xy = base + clamp(col, vec2(-0.5), vec2(32.5));
    let texel = textureSampleLevel(high_tiles, band_linear, xy / 2040., 0.);
    // 与高空色图写入端对应。低地保留逐格精度，山地恢复到实际高度后再求坡度。
    let h = texel.a * 255.;
    let upper = max(0., h - 64.);
    return vec4(texel.rgb, h + upper * upper / 12.);
}

struct HighSample { rgb: vec3<f32>, slope: vec2<f32> }

// 估算坡度的四次取样同时过滤颜色。沿视线方向像素更长，斜看时多混入前后两点。
fn high_sample(page: HighPage, p: vec2<f32>, dir: vec3<f32>, pixel: f32) -> HighSample {
    let col = (p - page.base) / page.stride;
    let axis = select(vec2(1., 0.), normalize(dir.xz), dot(dir.xz, dir.xz) > 0.00001);
    let right = vec2(axis.y, -axis.x);
    let sample = high_read(page, col);
    let a = high_read(page, col + 0.5 * axis);
    let b = high_read(page, col - 0.5 * axis);
    let c = high_read(page, col + 0.5 * right);
    let d = high_read(page, col - 0.5 * right);
    let width = pixel / page.stride;
    let s = 0.44 * smoothstep(0.25, 1.2, width / max(abs(dir.y), 0.001));
    let t = 0.36 * smoothstep(0.25, 1.2, width);
    let avg = sample.rgb * (1. - s - t) + 0.5 * (s * (a.rgb + b.rgb) + t * (c.rgb + d.rgb));
    let slope = axis * (a.a - b.a) + right * (c.a - d.a);
    return HighSample(avg, slope / page.stride);
}

fn high_ground(at: vec2<f32>, size: vec2<f32>) -> Ground {
    let dir = view_ray(at, size);
    let h = u.aerial.w;
    let t = projected_surface(h, dir);
    if (t <= 0. || t * length(dir.xz) > u.range.y) { return missed(); }
    let p = u.eye.xz + dir.xz * t;
    // 用屏幕像素投到地面的面积选层，在相邻两层之间连续过滤。
    let up = vec3(u.eye_proj[0][1], u.eye_proj[1][1], u.eye_proj[2][1]);
    let pixel = 2. * t / (length(up) * size.y);
    let incidence = abs(dir.y + u.controls.x * t * dot(dir.xz, dir.xz));
    let layers = high_page(p, 1.35 * pixel * inverseSqrt(max(incidence, 0.001)));
    if (layers.fine.slot == 0u) { return missed(); }
    var sample = high_sample(layers.fine, p, dir, pixel);
    if (layers.mix_in > 0.) {
        let coarse = high_sample(layers.coarse, p, dir, pixel);
        sample.rgb = mix(sample.rgb, coarse.rgb, layers.mix_in);
        sample.slope = mix(sample.slope, coarse.slope, layers.mix_in);
    }
    let slope = sample.slope - u.controls.x * dir.xz * t;
    let normal = normalize(vec3(-slope.x, 1., -slope.y));
    let haze = 1. - smoothstep(0., 0.24, incidence);
    let tint = mix(sample.rgb, vec3(0.61, 0.72, 0.84), haze * haze * 0.75);
    // 独立压缩输出深度，让地表进入近景裁剪范围。
    let d = max(u.eye.w + 1., min(1550., u.fog.y * 0.62) * (0.5 + 0.5 * haze));
    return Ground(true, vec2(-1), normal, d * length(dir.xz), d, u.eye.xyz + dir * d,
        pow(tint, vec3(2.2)), false, 1.);
}

// 水底只在细场内重建。外圈压缩过深度，不能从最后的落点反推是否出界。
struct HorizonHit { hit: Ground, outside: bool }

// 穿出近地高度场后接三层外圈，已到达的四叉树瓦片细化外圈。
fn normal_ground(at: vec2<f32>, size: vec2<f32>, fill: bool) -> HorizonHit {
    // 首帧或传送时细场可能还在生成。只走有效外圈，留出相机附近的真实区块。
    if (u.field.w < -100000.) {
        if (u.rings.w <= 0.) { return HorizonHit(missed(), true); }
        return HorizonHit(beyond(view_ray(at, size), max(64., u.eye.w), !fill), true);
    }
    var hit = trace(at, size, fill);
    let reach = u.detail.x * u.field.z;
    if (hit.found && hit.flat_distance <= reach) {
        // 从高处看，细场出口可能正穿过雪山或海岸。提前过渡到同一位置的首圈地色。
        let dir = view_ray(at, size);
        let clear = smoothstep(640., 2050., u.eye.y - u.aerial.z) * smoothstep(0.03, 0.46, -dir.y);
        if (clear > 0. && u.rings.w > 0. && hit.flat_distance > 512. && (fill || !hit.wet)) {
            let edge = join_distance(normalize(dir.xz), reach);
            let k = smoothstep(max(512., edge - 540.), max(513., edge), hit.flat_distance);
            if (k > 0.) {
                var last: HighLayers;
                let up = vec3(u.eye_proj[0][1], u.eye_proj[1][1], u.eye_proj[2][1]);
                let pixel = 2.7 / (length(up) * size.y * max(length(dir.xz), 0.0001));
                let band_color = terrain_band(hit.at.xz, hit.flat_distance, pixel, &last);
                let rgb = vec3(max(band_color.r, 0.125), band_color.gb);
                if (hit.wet) {
                    hit.albedo = pow(textureLoad(colors, hit.cell, 0).rgb, vec3(2.2));
                    hit.wet = false;
                }
                hit.albedo = mix(hit.albedo, pow(rgb, vec3(2.2)), clear * k);
                hit.normal = normalize(mix(hit.normal, vec3(0., 1., 0.), clear * k * 0.6));
            }
        }
        return HorizonHit(hit, false);
    }
    if (u.rings.w > 0.) { return HorizonHit(beyond(view_ray(at, size), reach, !fill), true); }
    if (fill) { return HorizonHit(hit, true); }
    return HorizonHit(open_sea(at, size, reach), true);
}

// 高空图层接管前，垂直距离可能已经超过整段雾程。朝下看时只压缩远景
// 的绘制深度和雾距，保留真实交点供水下折射与坡度计算。贴地和水平视线不变。
fn flight_distance(hit: Ground) -> f32 {
    let down = (u.eye.y - hit.at.y) / max(hit.distance, 1.);
    let k = smoothstep(640., 2400., u.eye.y - u.aerial.z) * smoothstep(0.03, 0.46, down);
    let keep = max(512., u.eye.w + 1.);
    let excess = max(0., hit.distance - keep);
    let span = max(128., 0.4 * u.fog.y - keep);
    return hit.distance - k * excess * excess / (span + excess);
}

fn horizon_ground(at: vec2<f32>, size: vec2<f32>, fill: bool) -> HorizonHit {
    if (u.aerial.w == 0. || u.eye.y <= u.aerial.z + 4096.) {
        return normal_ground(at, size, fill);
    }
    var high = high_ground(at, size);
    if (!high.found) { return normal_ground(at, size, fill); }
    let k = smoothstep(4096., 6144., u.eye.y - u.aerial.z);
    if (k >= 1.) { return HorizonHit(high, true); }
    let low = normal_ground(at, size, fill).hit;
    // 外圈追踪在 65536 格结束。提前把颜色、法线和雾距都过渡到未命中时的值，
    // 否则低空补雾会在截止处突然消失，在高空图层上留下弧线。
    let ring = select(0., 1. - smoothstep(32768., 61440., low.flat_distance), low.found);
    let d = mix(mix(u.fog.y, low.distance, ring), high.distance, k);
    high.at = u.eye.xyz + view_ray(at, size) * d;
    high.distance = d;
    if (ring > 0.) {
        let weight = ring * (1. - k);
        let albedo = select(low.albedo, vec3(0.015, 0.075, 0.17), low.wet);
        high.albedo = mix(high.albedo, albedo, weight);
        high.normal = normalize(mix(high.normal, low.normal, weight));
        high.flat_distance = mix(high.flat_distance, low.flat_distance, weight);
        high.shade = mix(high.shade, low.shade, weight);
    }
    return HorizonHit(high, true);
}
