// 视线穿过高度场的一格时在里面找碰上的方块：地面按四角高度铺成一格一级的坡，
// 树画成离地的树冠加一根树干，不把整格从地面填到树顶。

// 树干的颜色（线性）。
const BARK = vec3<f32>(0.075, 0.05, 0.032);
// 一个方块在画面上比这么多个像素还小就不再细分，免得闪，也省步数。
const FINEST = 1.1;
// 方块大到这么多个像素才看得清一级级的侧面，再小就按坡面本身的朝向打光。
const STEPS_SEEN = vec2<f32>(2.0, 7.0);

// 一格里长的树，由 `Tree::pack` 压成一个数。
struct Crown {
    color: vec3<f32>, // 显示编码
    top: f32,         // 离树脚多高，没有树时是 0
    thick: f32,       // 树冠从上到下多厚
    pointed: bool,    // 上尖下宽
    trunk: vec2<f32>, // 树干在这一格的哪里（方块）
}

fn crown_of(cell: vec2<i32>) -> Crown {
    let v = textureLoad(crowns, cell, 0).r;
    let color = vec3<f32>(f32(v & 31u) / 31.0, f32((v >> 5u) & 63u) / 63.0, f32((v >> 11u) & 31u) / 31.0);
    return Crown(color, f32((v >> 16u) & 63u), f32((v >> 22u) & 15u), ((v >> 26u) & 1u) == 1u,
        vec2<f32>(f32((v >> 27u) & 1u), f32((v >> 28u) & 1u)) + 1.5);
}

fn clamped(c: vec2<i32>) -> vec2<i32> { return clamp(c, vec2<i32>(0), vec2<i32>(i32(SIZE) - 1)); }

// 贴图里的高度，和 `field.rs` 的 `level_of` 对应。
fn metres(v: vec2<u32>) -> vec2<f32> { return vec2<f32>(v) / 32.0 - 512.0; }

// 一格的四角：实地高度和水面高度，没有水时水面极低。
struct Corners { land: vec4<f32>, water: vec4<f32> }

fn corners_of(cell: vec2<i32>) -> Corners {
    let a = metres(textureLoad(ground, cell, 0).rg);
    let b = metres(textureLoad(ground, clamped(cell + vec2<i32>(1, 0)), 0).rg);
    let c = metres(textureLoad(ground, clamped(cell + vec2<i32>(0, 1)), 0).rg);
    let d = metres(textureLoad(ground, clamped(cell + vec2<i32>(1, 1)), 0).rg);
    return Corners(vec4<f32>(a.x, b.x, c.x, d.x), vec4<f32>(a.y, b.y, c.y, d.y));
}

fn blend(v: vec4<f32>, f: vec2<f32>) -> f32 { return mix(mix(v.x, v.y, f.x), mix(v.z, v.w, f.x), f.y); }

// 实地在格内 `p`（方块）处的高度，取整到一格一级。
fn terrace(c: Corners, p: vec2<f32>) -> f32 { return floor(blend(c.land, p / u.field.z) + 0.5); }

fn land_at(c: vec2<i32>) -> f32 { return metres(textureLoad(ground, clamped(c), 0).rg).x; }

// 坡面本身的朝向：四角各看左右前后的高差再连起来，格与格之间不起棱。只在碰上之后算一次。
fn slope(cell: vec2<i32>, block: vec2<f32>) -> vec3<f32> {
    var lean: array<vec2<f32>, 4>;
    for (var k = 0; k < 4; k++) {
        let at = cell + vec2<i32>(k & 1, k >> 1u);
        lean[k] = vec2<f32>(land_at(at - vec2<i32>(1, 0)) - land_at(at + vec2<i32>(1, 0)),
            land_at(at - vec2<i32>(0, 1)) - land_at(at + vec2<i32>(0, 1)));
    }
    let f = block / u.field.z;
    let both = mix(mix(lean[0], lean[1], f.x), mix(lean[2], lean[3], f.x), f.y) * 0.5 / u.field.z;
    return normalize(vec3<f32>(both.x, 1.0, both.y));
}

struct FoliageHit {
    t: f32,
    normal: vec3<f32>,
    shade: f32,
}

// 树冠只在原来那一格里求交。轮廓从树干上方开始，往下向格心略倾，给相邻树冠留出空隙。
fn foliage_hit(crown: Crown, foot: f32, from_: vec2<f32>, way: vec2<f32>,
    climb: f32, start: f32, end: f32) -> FoliageHit {
    let miss = FoliageHit(-1.0, vec3<f32>(0.0), 1.0);
    let top = foot + crown.top;
    let base = top - crown.thick;
    let y0 = u.eye.y + climb * start;
    let y1 = u.eye.y + climb * end;
    if (min(y0, y1) > top || max(y0, y1) < base || crown.thick <= 0.0) { return miss; }

    var enter = start;
    var leave = end;
    if (climb != 0.0) {
        let caps = (vec2<f32>(base, top) - u.eye.y) / climb;
        enter = max(start, min(caps.x, caps.y));
        leave = min(end, max(caps.x, caps.y));
    }
    // 只用树自身的数据变动宽窄，滑动取样窗口时同一棵树的冠形不变。
    let width = fract(crown.top * 0.618 + crown.thick * 0.382);
    let inv_radius = 1.0 / select(mix(1.58, 1.70, width), mix(1.66, 1.88, width), crown.pointed);
    let lean = (u.field.z * 0.5 - crown.trunk) * 0.90;
    let inv_thick = 1.0 / crown.thick;
    let h = clamp((top - (u.eye.y + climb * enter)) * inv_thick, 0.0, 1.0);
    let dh = -climb * inv_thick;
    let q = (from_ + way * enter - crown.trunk - lean * h) * inv_radius;
    let dq = (way - lean * dh) * inv_radius;
    // h 从树顶往下。圆冠中间最宽；尖冠从梢到下缘逐渐展开。
    let profile = select(vec2<f32>(4.0, -4.0), vec2<f32>(0.10, 0.90), crown.pointed);
    let c = dot(q, q) - h * (profile.x + profile.y * h);
    var into = 0.0;
    if (c > 0.0) {
        let a = dot(dq, dq) - profile.y * dh * dh;
        let half_b = dot(q, dq) - dh * (profile.x * 0.5 + profile.y * h);
        let discriminant = half_b * half_b - a * c;
        if (discriminant < 0.0) { return miss; }
        let root = sqrt(discriminant) - half_b;
        if (root <= 0.0) { return miss; }
        into = c / root;
    }
    if (into > leave - enter) { return miss; }

    let at = clamp(h + dh * into, 0.0, 1.0);
    let side = 2.0 * (q + dq * into) * inv_radius;
    let up = (profile.x + 2.0 * profile.y * at + dot(side, lean)) * inv_thick;
    // 针叶下缘接向背光的底面。天光随冠内高度连续变化。
    let rim = select(0.0, smoothstep(0.83, 1.0, at), crown.pointed);
    let shade = mix(0.69, 1.0, smoothstep(0.04, 0.88, 1.0 - at));
    let normal = normalize(mix(vec3<f32>(side.x, up, side.y), vec3<f32>(0.0, -1.0, 0.0), rim));
    return FoliageHit(enter + into, normal, shade);
}

// 格里碰上的一面。
struct Struck {
    found: bool,
    t: f32,
    face: vec3<f32>,   // 方块这一面的朝向
    smooth_: vec3<f32>, // 远看时这一片的朝向，地面另由 slope 算
    kind: u32,         // 0 地面，1 水面，2 树叶，3 树干
    shade: f32,        // 被树冠挡住天光后剩几成
    block: vec2<f32>,  // 碰上的那个方块在格里的位置
}

// 从 `t0` 到 `t1` 穿过竖直的一段 `span`，返回碰上的距离，没碰上为负；`from_side` 是从侧面进去的。
struct Cross { t: f32, from_side: bool }
fn crossing(span: vec2<f32>, y0: f32, y1: f32, climb: f32, t0: f32) -> Cross {
    if (span.x >= span.y) { return Cross(-1.0, false); }
    // 跨格时多走的一小步会略低于顶面，那不算撞在侧面上。
    if (y0 > span.x && y0 <= span.y - 0.1) { return Cross(t0, true); }
    if (y0 > span.y - 0.1 && y1 <= span.y) { return Cross(max(t0, (span.y - u.eye.y) / climb), false); }
    if (y0 <= span.x && y1 > span.x) { return Cross(max(t0, (span.x - u.eye.y) / climb), false); }
    return Cross(-1.0, false);
}

// 沿视线在第 `cell` 格里找。`o`、`d` 以格为单位，`side` 是从哪个方向跨进来的。
fn inside(cell: vec2<i32>, o: vec2<f32>, d: vec2<f32>, climb: f32, start: f32, end: f32, side: i32, pixel: f32) -> Struck {
    var none: Struck;
    let c = corners_of(cell);
    let crown = crown_of(cell);
    let wet = max(max(c.water.x, c.water.y), max(c.water.z, c.water.w));
    let foot = terrace(c, crown.trunk);
    // 一次跨几个方块。
    var size = 1.0;
    let small = start * pixel * FINEST;
    if (small > 1.0) { size = 2.0; }
    if (small > 2.0 || u.detail.y > 0.0) { size = u.field.z; }
    let from_ = (o - vec2<f32>(cell)) * u.field.z;
    let way = d * u.field.z;
    let ahead = step(vec2<f32>(0.0), way);
    let last = u.field.z / size - 1.0;
    var t = start;
    var came = side;
    var at = clamp(floor((from_ + way * t) / size), vec2<f32>(0.0), vec2<f32>(last));
    // 与地面细分无关，每格只求一次。后面与各个台阶按射线距离比较。
    var foliage = FoliageHit(-1.0, vec3<f32>(0.0), 1.0);
    if (crown.top > 0.0) { foliage = foliage_hit(crown, foot, from_, way, climb, start, end); }
    for (var i = 0; i < 8; i++) {
        let next = ((at + ahead) * size - from_) / way;
        let out = min(max(min(next.x, next.y), t), end);
        let middle = (at + 0.5) * size;
        let land = terrace(c, middle);
        let y0 = u.eye.y + climb * t;
        let y1 = u.eye.y + climb * out;
        let is_wet = land < wet;
        let top = select(land, wet, is_wet);
        var hit = crossing(vec2<f32>(-1e5, top), y0, y1, climb, t);
        var kind = select(0u, 1u, is_wet);
        var shade = 1.0;
        if (crown.top > 0.0) {
            let off = middle - crown.trunk;
            if (size <= 1.0 && all(abs(off) < vec2<f32>(0.6))) {
                let twig = foot + crown.top - crown.thick * 0.78;
                let trunk = crossing(vec2<f32>(top, twig), y0, y1, climb, t);
                if (trunk.t >= 0.0 && (hit.t < 0.0 || trunk.t < hit.t)) {
                    hit = trunk;
                    kind = 3u;
                    shade = 0.67;
                }
            }
            if (foliage.t >= t && foliage.t <= out && (hit.t < 0.0 || foliage.t <= hit.t)) {
                return Struck(true, foliage.t, foliage.normal, foliage.normal, 2u, foliage.shade, middle);
            }
            if (hit.t >= 0.0 && kind == 0u) {
                // 按实际落点估算冠下天光，林缘和空隙逐渐变亮，水面沿用自己的光照。
                let under = from_ + way * hit.t - crown.trunk;
                shade = mix(0.73, 1.0, smoothstep(0.26, 2.10, dot(under, under)));
            }
        }
        if (hit.t >= 0.0) {
            var face = vec3<f32>(0.0, select(1.0, -1.0, climb > 0.0 && !hit.from_side), 0.0);
            if (hit.from_side && came == 0) { face = vec3<f32>(-sign(d.x), 0.0, 0.0); }
            if (hit.from_side && came == 1) { face = vec3<f32>(0.0, 0.0, -sign(d.y)); }
            return Struck(true, hit.t, face, vec3<f32>(0.0, 1.0, 0.0), kind, shade, middle);
        }
        if (out >= end) { break; }
        if (next.x < next.y) { at.x += sign(way.x); came = 0; } else { at.y += sign(way.y); came = 1; }
        if (any(at < vec2<f32>(0.0)) || any(at > vec2<f32>(last))) { break; }
        t = out;
    }
    return none;
}

// 一格水面里最高的那片水在哪个角上，颜色和水底从那里取。
fn wet_corner(cell: vec2<i32>) -> vec2<i32> {
    let w = corners_of(cell).water;
    var best = vec2<i32>(0);
    var high = w.x;
    if (w.y > high) { best = vec2<i32>(1, 0); high = w.y; }
    if (w.z > high) { best = vec2<i32>(0, 1); high = w.z; }
    if (w.w > high) { best = vec2<i32>(1, 1); }
    return clamped(cell + best);
}

fn speckle(p: vec3<f32>) -> vec2<f32> {
    let q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.xx + r.yz) * r.zy);
}

// 地面的颜色：按方块在最近的几个样本里错开取，交界处是散开的方块而不是 4 格见方的棋盘。
fn ground_color(cell: vec2<i32>, block: vec2<f32>, height: f32) -> vec3<f32> {
    let place = floor(vec3<f32>(vec2<f32>(cell) * u.field.z + block, height)) + 0.5;
    let near = (block + (speckle(place) - 0.5) * 3.0) / u.field.z;
    let pick = clamped(cell + vec2<i32>(floor(near + 0.5)));
    let texel = textureLoad(colors, pick, 0);
    if (texel.a >= 0.5) { return texel.rgb; }
    // 水边露出来的地用水底的颜色。
    return textureLoad(beds, pick, 0).rgb;
}
