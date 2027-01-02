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

fn foliage(v: u32) -> vec3<f32> {
    return vec3<f32>(f32(v & 31u) / 31.0, f32((v >> 5u) & 63u) / 63.0, f32((v >> 11u) & 31u) / 31.0);
}

fn crown_of(cell: vec2<i32>) -> Crown {
    let v = textureLoad(crowns, cell, 0).r;
    let color = vec3(f32(v & 31u) / 31.0, f32((v >> 5u) & 31u) / 31.0, f32((v >> 10u) & 15u) / 15.0);
    return Crown(color, f32((v >> 16u) & 63u), f32((v >> 22u) & 15u), ((v >> 26u) & 1u) == 1u,
        vec2<f32>(f32((v >> 14u) & 3u), f32((v >> 27u) & 3u)) + 0.5);
}

fn clamped(c: vec2<i32>) -> vec2<i32> { return clamp(c, vec2<i32>(0), vec2<i32>(i32(SIZE) - 1)); }

// 贴图里的高度，和 `field.rs` 的 `level_of` 对应。
fn metres(v: vec2<u32>) -> vec2<f32> {
    let n = vec2<f32>(v);
    let low = min(n, vec2(32768.));
    return low / 32. - 512. + (n - low) / 8.;
}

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

// 树冠在离树干 `off`（方块）处从多高到多高，没有时下面高过上面。
fn crown_span(crown: Crown, foot: f32, off: vec2<f32>) -> vec2<f32> {
    let top = foot + crown.top;
    let base = top - crown.thick;
    let radius2 = dot(off, off);
    if (crown.pointed) {
        let reach = sqrt(radius2);
        return vec2<f32>(base + floor(reach * 0.5), top - floor(reach * crown.thick * 0.36));
    }
    // 圆冠下缘离树心约 1.67 格处抬一格，直接用半径平方判断。
    let rim = step(2.777778, radius2);
    return vec2<f32>(base + rim, top - min(floor(radius2 * 0.42), crown.thick));
}

// 粗层按生成器给出的实际树干偏移估计遮蔽。
fn crown_cover(crown: Crown, local: vec2<f32>) -> f32 {
    let off = local - crown.trunk;
    return smoothstep(1.0, 5.0, crown.top) * (1.0 - smoothstep(0.18, 2.25, dot(off, off)));
}

// 只在真正碰到地面时估算林影。取沿太阳方向挪过的树冠样本，影子便落在背阳侧。
fn forest_shade(cell: vec2<i32>, crown: Crown, local: vec2<f32>, footprint: f32) -> f32 {
    // 一个像素覆盖的地面大过软影时收起细节，免得远处的林间亮暗随像素抖动。
    let resolved = 1.0 - smoothstep(0.75, 2.0, footprint);
    if (resolved <= 0.0) { return 1.0; }
    let under = crown_cover(crown, local);
    let day = smoothstep(0.08, 0.30, u.sun.y);
    var projected = 0.0;
    if (day > 0.0) {
        // 用代表性树冠高度估长度，压短低太阳时的长影；每片元最多补读一次树冠。
        let probe = local + u.sun.xz * (3.2 / max(u.sun.y, 0.68));
        let offset = floor(probe / u.field.z);
        let at = cell + vec2<i32>(offset);
        if (all(offset == vec2<f32>(0.0))) {
            projected = crown_cover(crown, probe);
        } else if (all(vec2<u32>(at) < vec2<u32>(u32(SIZE)))) {
            projected = crown_cover(crown_of(at), probe - offset * u.field.z);
        }
    }
    return 1.0 - max(0.15 * under, 0.27 * day * projected) * resolved;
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
    leaf_color: vec3<f32>,
}

// 从 `t0` 到 `t1` 穿过竖直的一段 `span`，返回碰上的距离，没碰上为负；`from_side` 是从侧面进去的。
struct Cross { t: f32, from_side: bool }
fn crossing(span: vec2<f32>, y0: f32, y1: f32, climb: f32, t0: f32) -> Cross {
    if (span.x >= span.y) { return Cross(-1.0, false); }
    if (climb == 0.0) { return Cross(select(-1.0, t0, y0 > span.x && y0 <= span.y), true); }
    // 跨格时多走的一小步会略低于顶面，那不算撞在侧面上。
    if (y0 > span.x && y0 <= span.y - 0.1) { return Cross(t0, true); }
    // 很薄的一段可能同时满足两侧的判定，沿用顶面优先。
    let enter_top = y0 > span.y - 0.1 && y1 <= span.y;
    let enter_bottom = y0 <= span.x && y1 > span.x;
    if (enter_top || enter_bottom) { return Cross(max(t0, (select(span.x, span.y, enter_top) - u.eye.y) / climb), false); }
    return Cross(-1.0, false);
}

// 沿视线在第 `cell` 格里找。`o`、`d` 以格为单位，`side` 是从哪个方向跨进来的。
fn inside(cell: vec2<i32>, c: Corners, crown: Crown, o: vec2<f32>, d: vec2<f32>, climb: f32,
    start: f32, end: f32, side: i32, pixel: f32) -> Struck {
    var none: Struck;
    let wet = max(max(c.water.x, c.water.y), max(c.water.z, c.water.w));
    let foot = terrace(c, crown.trunk);
    // 一次跨几个方块。
    var size = 1.0;
    let small = start * pixel * FINEST;
    if (small > 1.0) { size = 2.0; }
    if (small > 2.0 || u.detail.y > 0.0 || start > u.range.x) { size = u.field.z; }
    let from_ = (o - vec2<f32>(cell)) * u.field.z;
    let way = d * u.field.z;
    let ahead = step(vec2<f32>(0.0), way);
    let last = u.field.z / size - 1.0;
    let detailed = u.surface.z > 0.0 && size < u.field.z && !built_here(cell);
    var t = start;
    var came = side;
    var at = clamp(floor((from_ + way * t) / size), vec2<f32>(0.0), vec2<f32>(last));
    for (var i = 0; i < 8; i++) {
        let next = ((at + ahead) * size - from_) / way;
        let out = min(max(min(next.x, next.y), t), end);
        let middle = (at + 0.5) * size;
        var col = vec4(0u);
        if (detailed) { col = precise_column(cell, middle); }
        let real = (col.r & 65535u) > 1u;
        let land = select(terrace(c, middle), f32(col.r & 65535u) - 32768.0, real);
        let y0 = u.eye.y + climb * t;
        let y1 = u.eye.y + climb * out;
        let is_wet = !real && land < wet;
        let top = select(land, wet, is_wet);
        var hit = crossing(vec2<f32>(-1e5, top), y0, y1, climb, t);
        var kind = select(0u, 1u, is_wet);
        var shade = 1.0;
        var smooth_ = vec3<f32>(0.0, 1.0, 0.0);
        if (u.range.z > 0.0 && (col.a >> 26u) > 0u) {
            hit = rock_hit(top, col.a, y0, y1, climb, t);
            let depth = top - (u.eye.y + hit.t * climb);
            shade = 1.0 - 0.54 * smoothstep(1.0, 4.0, depth);
        }
        var leaf_color = crown.color;
        let trees = t < u.controls.z;
        if (trees && col.r != 0u) {
            if (col.g != 0u) {
                let leaves = leaf_hit(col, top, y0, y1, climb, t);
                if (leaves.t >= 0.0 && (hit.t < 0.0 || leaves.t <= hit.t)) {
                    hit = leaves;
                    kind = 2u;
                    leaf_color = foliage(col.b);
                    shade = 1.0 - 0.28 * smoothstep(0.0, 4.0, f32(col.g >> 16u) - 32768.0 - (u.eye.y + climb * hit.t));
                }
            }
            if ((col.a & 65535u) != 0u) {
                let high = f32(col.a & 65535u) - 32768.0;
                let low = max(top, high - f32((col.a >> 16u) & 31u));
                let wood = crossing(vec2(low, high), y0, y1, climb, t);
                if (wood.t >= 0.0 && (hit.t < 0.0 || wood.t <= hit.t)) {
                    hit = wood;
                    kind = 3u;
                    shade = 0.65;
                }
            }
        } else if (trees && crown.top > 0.0) {
            let off = middle - crown.trunk;
            // 粗看时整格是一团树冠。
            let span = crown_span(crown, foot, select(off, vec2<f32>(0.5), size >= u.field.z));
            let leaves = crossing(vec2<f32>(max(span.x, top), span.y), y0, y1, climb, t);
            if (leaves.t >= 0.0 && (hit.t < 0.0 || leaves.t <= hit.t)) {
                hit = leaves;
                kind = 2u;
                // 用叶面实际命中处的朝向打光，粗档也能显出朝阳的一侧。
                let at_leaf = from_ + way * leaves.t - crown.trunk;
                let high = clamp((u.eye.y + climb * leaves.t - span.x) / max(crown.thick, 1.0), 0.0, 1.0);
                shade = 0.72 + 0.28 * high;
                smooth_ = normalize(vec3<f32>(at_leaf.x, 1.45, at_leaf.y));
            } else if (hit.t < 0.0 && size <= 1.0 && all(abs(off) < vec2<f32>(0.6))) {
                hit = crossing(vec2<f32>(top, span.x), y0, y1, climb, t);
                kind = 3u;
                shade = 0.6;
                smooth_ = vec3<f32>(0.0, 1.0, 0.0);
            }
        }
        if (hit.t >= 0.0) {
            if (kind == 0u && trees && u.controls.w > 0.0) {
                let local = from_ + way * hit.t;
                if (col.r != 0u) {
                    shade *= canopy_shadow(cell, local, col, hit.t * pixel);
                } else {
                    shade *= forest_shade(cell, crown, local, hit.t * pixel);
                }
            }
            var face = vec3<f32>(0.0, select(1.0, -1.0, climb > 0.0 && !hit.from_side), 0.0);
            if (hit.from_side && came == 0) { face = vec3<f32>(-sign(d.x), 0.0, 0.0); }
            if (hit.from_side && came == 1) { face = vec3<f32>(0.0, 0.0, -sign(d.y)); }
            return Struck(true, hit.t, face, smooth_, kind, shade, middle, leaf_color);
        }
        if (out >= end) { break; }
        if (next.x < next.y) { at.x += sign(way.x); came = 0; } else { at.y += sign(way.y); came = 1; }
        if (any(at < vec2<f32>(0.0)) || any(at > vec2<f32>(last))) { break; }
        t = out;
    }
    return none;
}

// 一格水面里最高的那片水在哪个角上，颜色和水底从那里取。
fn wet_corner(cell: vec2<i32>, w: vec4<f32>) -> vec2<i32> {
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
