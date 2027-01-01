// 按运动外推一帧，步骤见 lib.rs。
struct Params {
    render: vec2<u32>,
    display: vec2<f32>,
    ahead: f32,
}
@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var motion: texture_2d<f32>;
// 落点上最近的深度，按位取反后存；零表示没有像素落到这里，越大越近。
@group(0) @binding(3) var<storage, read_write> depths: array<atomic<u32>>;
@group(0) @binding(4) var<storage, read_write> motions: array<atomic<u32>>;

struct Landing {
    index: u32,
    key: u32,
    motion: vec2<f32>,
    inside: bool,
}

fn landing(at: vec2<u32>) -> Landing {
    let m = textureLoad(motion, at, 0).xy;
    let to = floor(vec2<f32>(at) + 0.5 - p.ahead * m * vec2<f32>(p.render));
    let inside = all(to >= vec2(0.)) && all(to < vec2<f32>(p.render));
    let cell = vec2<u32>(max(to, vec2(0.)));
    let key = ~bitcast<u32>(clamp(textureLoad(depth, at, 0), 0., 1.));
    return Landing(cell.y * p.render.x + cell.x, key, m, inside);
}

@compute @workgroup_size(8, 8) fn land(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= p.render) { return; }
    let l = landing(id.xy);
    if l.inside { atomicMax(&depths[l.index], l.key); }
}

@compute @workgroup_size(8, 8) fn claim(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= p.render) { return; }
    let l = landing(id.xy);
    if l.inside && atomicLoad(&depths[l.index]) == l.key {
        atomicStore(&motions[l.index], pack2x16float(l.motion));
    }
}

@group(0) @binding(3) var<storage, read> landed: array<u32>;
@group(0) @binding(4) var<storage, read> moved: array<u32>;
@group(0) @binding(5) var color: texture_2d<f32>;
@group(0) @binding(6) var smooth_sampler: sampler;

// 从本像素向外找表面，每圈距离加倍。
const RINGS = 8u;

@vertex fn vs(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    let q = vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1.;
    return vec4(q, 0., 1.);
}

fn slot(c: vec2<i32>) -> u32 {
    if any(c < vec2(0)) || any(c >= vec2<i32>(p.render)) { return 0xffffffffu; }
    return u32(c.y) * p.render.x + u32(c.x);
}

// 空洞宽度取决于前后两层的相对运动。前景即使不动，背景也可能向另一侧移。
// 从第一处落点穿过空洞向对面探查，取采样命中的第一个表面。
fn opposite(here: vec2<i32>, first: vec2<i32>, radius: i32) -> vec2<i32> {
    let dir = clamp(here - first, vec2(-1), vec2(1));
    let key = landed[slot(first)];
    for (var step = radius; step <= 32; step *= 2) {
        let probe = here + dir * step;
        let texel = clamp(probe, vec2(0), vec2<i32>(p.render) - 1);
        let other = landed[slot(texel)];
        if other != 0u {
            return select(first, texel, other < key);
        }
        if any(texel != probe) { break; }
    }
    return first;
}

// 倍增搜索会越过背景边沿一段。二分收回到同层最后可见的一列或一行，
// 避免向外延伸不同距离的纹理，看起来像锯齿。斜角没有可靠的行列方向，沿用原落点。
fn border(here: vec2<i32>, found: vec2<i32>) -> vec2<i32> {
    let d = found - here;
    var hi = max(abs(d.x), abs(d.y));
    if hi <= 1 || all(d != vec2(0)) { return found; }
    let dir = clamp(d, vec2(-1), vec2(1));
    let z = bitcast<f32>(~landed[slot(found)]);
    var lo = 0;
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        let key = landed[slot(here + dir * mid)];
        // 透视深度差按逆距离缩放，容许缓坡上约百分之一的变化。
        if key != 0u && abs(bitcast<f32>(~key) - z) <= (1. - z) * 0.01 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    return here + dir * hi;
}

// 快速转头时，原画面外没有可以重投影的颜色。钳在边界会把一整列拉成横条，
// 直接镜像又会复制清晰的物体。越出越远，就在内侧越宽的范围取平均。
// 按显示像素计算法线和切线，避免宽屏的上下边和左右边模糊程度不同。
fn exposed(source: vec2<f32>) -> vec4<f32> {
    let edge = clamp(source, vec2(0.), vec2(1.));
    let gap = (edge - source) * p.display;
    let along = vec2(-gap.y, gap.x) / p.display;
    let inward = edge - source;
    let a = edge + inward * 0.125 + along * 0.125;
    let b = edge + inward * 0.375 - along * 0.25;
    let c = edge + inward * 0.625 + along * 0.25;
    let d = edge + inward * 0.875 - along * 0.125;
    return 0.25 * (textureSampleLevel(color, smooth_sampler, a, 0.)
                 + textureSampleLevel(color, smooth_sampler, b, 0.)
                 + textureSampleLevel(color, smooth_sampler, c, 0.)
                 + textureSampleLevel(color, smooth_sampler, d, 0.));
}

@fragment fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = at.xy / p.display;
    let size = vec2<f32>(p.render);
    let here = min(vec2<i32>(uv * size), vec2<i32>(p.render) - 1);
    let index = slot(here);
    if landed[index] != 0u {
        let shift = p.ahead * unpack2x16float(moved[index]);
        return textureSampleLevel(color, smooth_sampler, uv + shift, 0.);
    }
    // 刚露出来的地方：由近到远一圈圈找，取最先碰到的那圈里最远的表面，延伸它的颜色。
    var farthest = 0u;
    var candidate = here;
    var reach = 1;
    for (var ring = 0u; ring < RINGS && farthest == 0u; ring++) {
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                if x == 0 && y == 0 { continue; }
                let i = slot(here + vec2(x, y) * reach);
                if i == 0xffffffffu { continue; }
                let key = landed[i];
                // 等深时优先同行或同列，避免把邻行纹理带入横移的空洞。
                let axial = x == 0 || y == 0;
                if key != 0u && (farthest == 0u || key < farthest || (key == farthest && axial)) {
                    farthest = key;
                    candidate = here + vec2(x, y) * reach;
                }
            }
        }
        reach *= 2;
    }
    if farthest == 0u {
        // 斜移时倍增搜索可能跨过最后几行，快速转头也可能超过最外一圈。
        // 只在同位置运动也指向画外时补边。整屏移出或内部没有依据时保留真实帧。
        let guess = p.ahead * textureLoad(motion, here, 0).xy;
        let src = uv + guess;
        if all(abs(guess) < vec2(1.)) && (any(src < vec2(0.)) || any(src > vec2(1.))) {
            return exposed(src);
        }
        return textureSampleLevel(color, smooth_sampler, uv, 0.);
    }
    candidate = border(here, opposite(here, candidate, reach / 2));
    let shift = p.ahead * unpack2x16float(moved[slot(candidate)]);
    let source = uv + shift;
    if any(source < vec2(0.)) || any(source > vec2(1.)) {
        return exposed(source);
    }
    // 反解 landing 的向下取整。横跨边沿的轴取原像素中心，防止线性采样混回前景。
    // 平行边沿的轴保留子像素相位，细条纹才能连续。
    let center = (vec2<f32>(candidate) + 0.5 + ceil(shift * size - 0.5)) / size;
    let base = select(source, center, candidate != here);
    return textureSampleLevel(color, smooth_sampler, base, 0.);
}
