// 在天空像素上追踪高度场：按缩小层跳过空处，越靠近地面走得越细。
struct Frame {
    inv_eye_proj: mat4x4<f32>,
    eye: vec4<f32>,      // xyz 相机，w 开始追踪的水平距离
    sun: vec4<f32>,      // xyz 指向太阳，w 白天亮度
    field: vec4<f32>,    // xy 高度场原点，z 一格边长，w 最高处
    fog: vec4<f32>,      // x 雾起，y 雾满，z 输出线性颜色
    eye_proj: mat4x4<f32>, // 和上面的逆矩阵一样以相机为原点
    sky_up: vec4<f32>,   // 最高档：天光落在朝上和朝四周的白面上的亮度
    sky_side: vec4<f32>,
    main_light: vec4<f32>, // w 画水中倒影时是水面高度，这时相机在它下面；平时非常低
    detail: vec4<f32>,   // x 画到多远（格），y 不为 0 时不细分到方块，z 每像素最多走几步，w 近处方块覆盖到多低
    rings: vec4<f32>, // 外层中心、最高高度与启用标志，标志为零时沿用原地平线
}
@group(0) @binding(4) var beds: texture_2d<f32>;
@group(0) @binding(5) var waters: texture_2d<f32>;
@group(0) @binding(0) var<uniform> u: Frame;
// 各层每格里最高的东西（地面、水面或树顶），只用来跳过空处。
@group(0) @binding(2) var heights: texture_2d<u32>;
@group(0) @binding(3) var colors: texture_2d<f32>;
// 每个取样点的实地和水面高度，和以它为西北角的那一格里的树，读法在 cell.wgsl。
@group(0) @binding(6) var ground: texture_2d<u32>;
@group(0) @binding(7) var crowns: texture_2d<u32>;

// 与近处水面的水色表相同。
const WATER_TONE = array<vec3<f32>, 4>(
    vec3(1., 1., 1.), vec3(0.62, 1.2, 0.98), vec3(0.9, 1.0, 0.55), vec3(0.66, 0.74, 1.04));
const SIZE = 1024.0;
const TOP_LEVEL = 10;

// 盖满画面的三角形的三个角。
fn angle(i: u32) -> vec2<f32> { return vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0; }

@vertex
fn corner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return vec4<f32>(angle(i), 0.0, 1.0); }

// 最高档：三角形放在远景最近可能出现的地方，比它更近的真方块挡住的像素不用追踪。
@vertex
fn corner_top(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = angle(i);
    // 追踪从水平距离 eye.w 或高度 detail.w 开始，先出哪一边就从哪里起，见 `begin`。
    let start = min(u.eye.w, max(u.eye.y - u.detail.w, 0.0));
    // 同样的距离，画面四角离镜头平面最近。
    let rim = min(deep_along(vec2<f32>(1.0), 1.0).y, deep_along(vec2<f32>(-1.0), 1.0).y);
    let plane = start * rim * 0.98;
    // 同一个平面上的深度在画面上是线性的，三个角各算各的。有一个角算不出来就整张放到最前。
    var first = 1.0;
    for (var k = 0u; k < 3u; k++) { first = min(first, depth_on(angle(k), plane)); }
    return vec4<f32>(p, select(depth_on(p, plane), 0.0, first <= 0.0), 1.0);
}

// 画面上 `p` 处的视线走 `far` 格后的裁剪空间 z 和 w，w 是离镜头平面多远。
fn deep_along(p: vec2<f32>, far: f32) -> vec2<f32> {
    let through = u.inv_eye_proj * vec4<f32>(p, 0.5, 1.0);
    return (u.eye_proj * vec4<f32>(normalize(through.xyz / through.w) * far, 1.0)).zw;
}

fn depth_on(p: vec2<f32>, plane: f32) -> f32 {
    let at = deep_along(p, plane / max(deep_along(p, 1.0).y, 1e-4));
    return clamp(at.x / max(at.y, 1e-4), 0.0, 1.0);
}

struct Ground {
    found: bool,
    cell: vec2<i32>,     // 是水面时是取水色的那个样本
    normal: vec3<f32>,   // 打光用的朝向
    flat_distance: f32,
    distance: f32,
    at: vec3<f32>,
    albedo: vec3<f32>,   // 线性，水面不用
    wet: bool,
    shade: f32,
}

fn missed() -> Ground { var g: Ground; return g; }

fn on_water(cell: vec2<i32>, dir: vec3<f32>, flat_len: f32, t: f32) -> Ground {
    return Ground(true, cell, vec3<f32>(0.0, 1.0, 0.0), t * flat_len, t, u.eye.xyz + dir * t, vec3<f32>(0.0), true, 1.0);
}

@fragment
fn far(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    // 近处已经画了东西的像素不动。
    if (depth_at(vec2<i32>(at.xy)) < 1.0) { discard; }
    let size = vec2<f32>(depth_size());
    var hit = trace(at.xy, size, true);
    let reach = u.detail.x * u.field.z;
    if (u.rings.w > 0. && (!hit.found || hit.flat_distance > reach)) {
        hit = beyond(view_ray(at.xy, size), reach, false);
    }
    if (!hit.found) { discard; }
    return shade(hit);
}

struct Lit {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// 最高档：画进场景通道并写深度，雾和天空由渲染器接着处理，这里只给不含雾的线性颜色。
@fragment
fn far_top(@builtin(position) at: vec4<f32>) -> Lit {
    let size = vec2<f32>(u.sky_up.w, u.sky_side.w);
    // 这里和真方块比深度，不能画进它们管的范围，否则会和脚下的地面叠在一起。
    var hit = trace(at.xy, size, false);
    let reach = u.detail.x * u.field.z;
    if (!hit.found || hit.flat_distance > reach) {
        if (u.rings.w > 0.) {
            hit = beyond(view_ray(at.xy, size), reach, true);
        } else {
            hit = open_sea(at.xy, size, reach);
        }
    }
    if (!hit.found) { discard; }
    let clip = u.eye_proj * vec4<f32>(hit.at - u.eye.xyz, 1.0);
    let depth = clamp(clip.z / clip.w, 0.0, 0.999999);
    // 倒影不经过最后那遍雾，画得到的尽头在这里淡出，起止与 air.wgsl 相同；a 是不透明度，颜色先乘好。
    var kept = 1.0;
    if (u.eye.y < u.main_light.w) { kept = 1.0 - smoothstep(0.85, 1.0, hit.distance / u.fog.y); }
    if (kept <= 0.0) { discard; }
    // 水面四周没有比它低的，擦着格边也算顶面。
    if (hit.wet) {
        let water = under_sea(hit.cell, normalize(hit.at - u.eye.xyz));
        let sea = vec4(through_air(water.rgb, hit), water.a);
        // 倒影里碰得到的是更高处的湖，不用给水面通道做记号。
        return Lit(select(sea, vec4<f32>(sea.rgb * kept, kept), u.eye.y < u.main_light.w), depth);
    }
    let sky = mix(u.sky_side.rgb, u.sky_up.rgb, hit.normal.y * 0.5 + 0.5);
    let color = hit.albedo * (sky * hit.shade + u.main_light.rgb * max(dot(hit.normal, u.sun.xyz), 0.0));
    return Lit(vec4<f32>(through_air(color, hit) * kept, kept), depth);
}

// 朝下的视线越过高度场：看它出界处是不是海，是就按那个海面高度算交点。
fn open_sea(at: vec2<f32>, size: vec2<f32>, reach: f32) -> Ground {
    let miss = missed();
    let dir = view_ray(at, size);
    if (dir.y >= -1e-5) { return miss; }
    let flat_len = max(length(dir.xz), 1e-4);
    let edge = (u.eye.xz + dir.xz / flat_len * reach - u.field.xy) / u.field.z;
    let cell = clamp(vec2<i32>(edge), vec2<i32>(0), vec2<i32>(i32(SIZE) - 1));
    if (textureLoad(colors, cell, 0).a >= 0.5) { return miss; }
    let t = (metres(textureLoad(ground, cell, 0).rg).y - u.eye.y) / dir.y;
    if (t * flat_len < reach * 0.9) { return miss; }
    return on_water(cell, dir, flat_len, t);
}

// 透过海面看见的颜色，水面的反光和波纹由渲染器的水面通道补。a 是 -1 减去有几成像海。
fn under_sea(cell: vec2<i32>, dir: vec3<f32>) -> vec4<f32> {
    // 外围没有水底贴图，沿用海面的反光、波纹和深水散射。
    if (cell.x < 0) {
        let light = u.sky_up.rgb + u.main_light.rgb * max(u.sun.y, 0.0);
        return vec4(deep_glow(1., vec3(1.), light), -2.);
    }
    let bed = textureLoad(beds, cell, 0);
    let water = textureLoad(waters, cell, 0);
    let tone = tone_of(water.rgb);
    // 水面比整格低一点，见 `Inbox::sea`。
    let deep = max(bed.a * 255.0 - 0.225, 0.0);
    // 四周水面占到这么多开始像海，与 seas.rs 的 `SHARE` 相同。
    let sea = smoothstep(0.55, 0.75, water.a);
    let bent = length(dir.xz) * INTO_WATER;
    let path = deep / sqrt(1.0 - bent * bent);
    let extinct = extinct_in(sea, tone);
    let lit = u.sky_up.rgb + u.main_light.rgb * max(u.sun.y, 0.0);
    let seen = pow(bed.rgb, vec3<f32>(2.2)) * lit * exp(-extinct * (path + 0.8 * deep));
    return vec4<f32>(seen + deep_glow(sea, tone, lit) * filled_in(extinct, path), -1.0 - sea);
}

fn view_ray(at: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    let ndc = vec2<f32>(at.x / size.x * 2.0 - 1.0, 1.0 - at.y / size.y * 2.0);
    let through = u.inv_eye_proj * vec4<f32>(ndc, 0.5, 1.0);
    return normalize(through.xyz / through.w);
}

// 从视线上多远开始追踪：近处的真方块管到水平距离 eye.w、高度 detail.w，先出哪一边就从哪里起。
// `fill` 是只画没有真方块的像素，那里可以补上还没载入的近处。
fn begin(dir: vec3<f32>, flat_len: f32, o: vec2<f32>, d: vec2<f32>, fill: bool) -> f32 {
    var t = u.eye.w / flat_len;
    if (dir.y < 0.0) { t = min(t, max(u.eye.y - u.detail.w, 0.0) / -dir.y); }
    // 起点已经钻进地下，而镜头在地面之上：真方块还没载入，从镜头处找起，免得拿起点那一格顶替。
    // 倒影的视线从水面起算。抬高一点，免得把起点那格水面当成碰上的东西。
    if (u.eye.y < u.main_light.w) { t = max(t, (u.main_light.w + 0.3 - u.eye.y) / max(dir.y, 1e-5)); }
    if (fill && u.eye.y + dir.y * t < surface(o + d * t) && u.eye.y > surface(o)) { return 0.0; }
    return t;
}

// 地面或水面有多高，不算树。
fn surface(p: vec2<f32>) -> f32 {
    let c = corners_of(clamped(vec2<i32>(floor(p))));
    let wet = max(max(c.water.x, c.water.y), max(c.water.z, c.water.w));
    return max(terrace(c, fract(p) * u.field.z), wet);
}

fn trace(at: vec2<f32>, size: vec2<f32>, fill: bool) -> Ground {
    let miss = missed();
    let dir = view_ray(at, size);
    let flat_len = max(length(dir.xz), 1e-4);
    // 镜头已高过整张高度场，平视和仰视都可以省去起点的地表取样。
    if (dir.y >= 0.0 && u.eye.y > u.field.w) { return miss; }
    // 以格为单位的水平起点和方向，避开方向分量恰好为零。
    let o = (u.eye.xz - u.field.xy) / u.field.z;
    var d = dir.xz / u.field.z;
    d = select(d, vec2<f32>(1e-7), abs(d) < vec2<f32>(1e-7));
    let ahead = step(vec2<f32>(0.0), d);
    var t = begin(dir, flat_len, o, d, fill);
    var level = 4;
    var side = -1;
    // 离开一格远时，一个像素有多高。
    let up_row = vec3<f32>(u.eye_proj[0][1], u.eye_proj[1][1], u.eye_proj[2][1]);
    let pixel = 2.0 / (length(up_row) * size.y);
    // 细分同一个区间时，格内起点和射线高度都不变。
    var p = o + d * t;
    var y = u.eye.y + dir.y * t;
    var hit: Struck;
    var here: vec2<i32>;
    var corners: Corners;
    var crown: Crown;
    for (var i = 0; i < i32(u.detail.z); i++) {
        if (any(p < vec2<f32>(0.0)) || any(p >= vec2<f32>(SIZE))) { break; }
        if (dir.y >= 0.0 && y > u.field.w) { break; }
        let width = f32(1 << u32(level));
        let cell = floor(p / width);
        let tx = ((cell + ahead) * width - o) / d;
        let exit = max(min(tx.x, tx.y), t);
        let top = metres(textureLoad(heights, vec2<i32>(cell), level).rr).x;
        if (min(y, u.eye.y + dir.y * exit) <= top) {
            if (level > 0) {
                level -= 1;
                continue;
            }
            here = vec2<i32>(cell * width);
            // 格内求交和命中着色共用同一批样本。
            corners = corners_of(here);
            crown = crown_of(here);
            hit = inside(here, corners, crown, o, d, dir.y, t, exit, side, pixel);
            if (hit.found) { break; }
        }
        side = select(1, 0, tx.x < tx.y);
        t = exit + 0.02;
        p = o + d * t;
        y = u.eye.y + dir.y * t;
        level = min(level + 1, TOP_LEVEL);
    }
    // 只为命中的面取颜色和坡面朝向。
    if (hit.found) {
        if (hit.kind == 1u) { return on_water(wet_corner(here, corners.water), dir, flat_len, hit.t); }
        var albedo = BARK;
        var broad = hit.smooth_;
        if (hit.kind == 0u) {
            albedo = pow(ground_color(here, hit.block, u.eye.y + dir.y * hit.t - 0.01), vec3<f32>(2.2));
            broad = slope(here, hit.block);
        }
        if (hit.kind == 2u) { albedo = pow(crown.color, vec3<f32>(2.2)); }
        let seen = smoothstep(STEPS_SEEN.x, STEPS_SEEN.y, 1.0 / max(hit.t * pixel, 1e-4));
        let normal = normalize(mix(broad, hit.face, seen));
        return Ground(true, here, normal, hit.t * flat_len, hit.t, u.eye.xyz + dir * hit.t, albedo, false, hit.shade);
    }
    return miss;
}

fn shade(hit: Ground) -> vec4<f32> {
    let normal = hit.normal;
    let flat_distance = hit.flat_distance;
    let distance = hit.distance;
    var albedo = hit.albedo;
    if (hit.wet) { albedo = pow(textureLoad(colors, hit.cell, 0).rgb, vec3<f32>(2.2)); }
    let day = u.sun.w;
    let sky = mix(vec3<f32>(0.05, 0.07, 0.11), vec3<f32>(0.55, 0.62, 0.74), day);
    let face = mix(0.75, 1.0, clamp(normal.y, 0.0, 1.0)) * hit.shade;
    let sun = vec3<f32>(1.0, 0.93, 0.8) * max(dot(normal, u.sun.xyz), 0.0) * day;
    var color = albedo * (sky * face + sun * smoothstep(0.05, 0.16, u.sun.y));
    color = min(color, vec3<f32>(1.0));
    // 和近处地形同一条雾曲线；靠透明度混进后面已经画好的天空。
    let thick = smoothstep(u.fog.x, u.fog.y, distance);
    let thin = 0.22 * smoothstep(0.15, 1.0, distance / u.fog.y);
    let edge = smoothstep(SIZE * 0.4, SIZE * 0.49, flat_distance / u.field.z);
    // 普通档直接露出后面的天空，这里只补山谷与山顶之间的浓度差。
    var amount = max(max(thick, thin), select(edge, 0., u.rings.w > 0.));
    if (u.rings.w > 0.) {
        amount += (1. - amount) * 0.42 * aerial_share(hit);
    }
    if (u.fog.z < 0.5) { color = pow(color, vec3<f32>(1.0 / 2.2)); }
    return vec4<f32>(color, 1.0 - amount);
}
