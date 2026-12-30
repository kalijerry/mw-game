// 高空俯瞰。每个 32×32 的地表页在图集中各带一圈边缘样本。
@group(0) @binding(10) var high_tiles: texture_2d<f32>;
@group(0) @binding(11) var<uniform> high_pages: array<vec4<u32>, 896>;

struct HighPage {
    slot: u32,
    base: vec2<f32>,
    stride: f32,
}

fn high_page(p: vec2<f32>, footprint: f32) -> HighPage {
    let root = 33554432.;
    let r = floor((p - u.aerial.xy) / root);
    var page: HighPage;
    if (any(r < vec2(-2.)) || any(r >= vec2(2.))) { return page; }
    var node = u32(r.x + 2.) + 4u * u32(r.y + 2.);
    var base = u.aerial.xy + r * root;
    var side = root;
    // 只在到达的子页里下降，扩展队列还没算完时保留最后一层完整数据。
    for (var i = 0; i <= 20; i++) {
        let entry = high_pages[node >> 2u][node & 3u];
        let slot = entry & 65535u;
        if (slot == 0u || slot > 3584u) { break; }
        page = HighPage(slot, base, side / 32.);
        let child = entry >> 16u;
        if (child == 0u || child > 3580u || page.stride <= footprint) { break; }
        side *= 0.5;
        let quadrant = vec2<u32>(step(base + vec2(side), p));
        base += vec2<f32>(quadrant) * side;
        node = child + quadrant.x + 2u * quadrant.y;
    }
    return page;
}

fn high_read(page: HighPage, col: vec2<f32>) -> vec4<f32> {
    let slot = page.slot - 1u;
    let base = vec2<f32>(vec2(slot % 60u, slot / 60u) * 34u + 1u);
    let xy = base + clamp(col, vec2(-0.5), vec2(32.5));
    return textureSampleLevel(high_tiles, band_linear, xy / 2040., 0.);
}

fn high_ground(at: vec2<f32>, size: vec2<f32>) -> Ground {
    let dir = view_ray(at, size);
    let h = u.eye.y - u.aerial.z;
    if (dir.y >= -0.00001) { return missed(); }
    let t = h / -dir.y;
    let p = u.eye.xz + dir.xz * t;
    // 地平线附近像素沿视线方向拉长，优先选能覆盖横向像素的已加载地表。
    let up = vec3(u.eye_proj[0][1], u.eye_proj[1][1], u.eye_proj[2][1]);
    let pixel = 2. * t / (length(up) * size.y);
    let page = high_page(p, pixel);
    if (page.slot == 0u) { return missed(); }
    let col = (p - page.base) / page.stride;
    let sample = high_read(page, col);
    let x = high_read(page, col + vec2(0.5, 0.)).a - high_read(page, col - vec2(0.5, 0.)).a;
    let z = high_read(page, col + vec2(0., 0.5)).a - high_read(page, col - vec2(0., 0.5)).a;
    let normal = normalize(vec3(-x, page.stride / 255., -z));
    let haze = 1. - smoothstep(0., 0.24, -dir.y);
    let tint = mix(sample.rgb, vec3(0.61, 0.72, 0.84), haze * haze * 0.75);
    // 只压缩输出深度，让地表进入近景裁剪范围；像素取样仍按真实射线求交。
    let d = max(u.eye.w + 1., min(1550., u.fog.y * 0.62) * (0.5 + 0.5 * haze));
    return Ground(true, vec2(-1), normal, d * length(dir.xz), d, u.eye.xyz + dir * d,
        pow(tint, vec3(2.2)), false, 1.);
}

// 水底只在细场内重建。外圈压缩过深度，不能从最后的落点反推是否出界。
struct HorizonHit { hit: Ground, outside: bool }

// 原有近地视图，穿出高度场之后接三层外圈。
fn normal_ground(at: vec2<f32>, size: vec2<f32>, fill: bool) -> HorizonHit {
    if (u.field.w < -100000.) { return HorizonHit(missed(), true); }
    let hit = trace(at, size, fill);
    let reach = u.detail.x * u.field.z;
    if (hit.found && hit.flat_distance <= reach) { return HorizonHit(hit, false); }
    if (u.rings.w > 0.) { return HorizonHit(beyond(view_ray(at, size), reach, !fill), true); }
    if (fill) { return HorizonHit(hit, true); }
    return HorizonHit(open_sea(at, size, reach), true);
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
    let d = mix(select(u.fog.y, low.distance, low.found), high.distance, k);
    high.at = u.eye.xyz + view_ray(at, size) * d;
    high.distance = d;
    if (low.found) {
        let albedo = select(low.albedo, vec3(0.015, 0.075, 0.17), low.wet);
        high.albedo = mix(albedo, high.albedo, k);
        high.normal = normalize(mix(low.normal, high.normal, k));
        high.flat_distance = mix(low.flat_distance, high.flat_distance, k);
        high.shade = mix(low.shade, high.shade, k);
    }
    return HorizonHit(high, true);
}
