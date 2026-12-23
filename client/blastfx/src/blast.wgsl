// 爆炸的画面：场里的火、烟、尘按固定的小方格画成一个个小方块，和世界的方块同一个朝向。
struct Uniform {
    eye_proj: mat4x4<f32>,
    inv: mat4x4<f32>,
    eye: vec4<f32>,      // w 秒
    sun: vec4<f32>,      // w 直射光占地面受光的几成
    origin: vec4<f32>,   // 场的最小角，w 格子边长
    counts: vec4<f32>,   // 炸点、引信、灯、闪光
    bursts: array<vec4<f32>, 32>,
    ages: array<vec4<f32>, 32>,
    fuses: array<vec4<f32>, 4>,
    lamps: array<vec4<f32>, 8>,
    size: vec4<f32>,
}
@group(0) @binding(0) var<uniform> u: Uniform;
@group(0) @binding(1) var field_a: texture_3d<f32>;   // 火温、烟、尘、天光
@group(0) @binding(2) var field_b: texture_3d<f32>;   // 太阳光、火光、方块
@group(0) @binding(3) var coarse: texture_3d<f32>;
@group(0) @binding(4) var noise: texture_3d<f32>;
@group(0) @binding(5) var smooth_: sampler;
@group(1) @binding(0) var depth_map: texture_depth_2d;
@group(1) @binding(1) var albedo_map: texture_2d<f32>;
@group(1) @binding(2) var shape_map: texture_2d<f32>;
@group(1) @binding(3) var material_map: texture_2d<f32>;

const CELLS = vec3<f32>(96., 80., 96.);
// 画的方块和场里的格子一样大：块大些、少些，看着才不碎。
const FINE = 1.;
const BRICK = 4.;
// 材质层里的暗号，表示这个像素是烟或火星，不是地面。
const MARK = 5. / 255.;

@vertex fn full_vs(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    return vec4(vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1., 1., 1.);
}

fn hash3(p: vec3<i32>) -> f32 {
    var h = u32(p.x) * 0x8da6b343u ^ u32(p.y) * 0xd8163841u ^ u32(p.z) * 0xcb1ab31fu;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777216.;
}

fn fold(n: vec3<f32>) -> vec2<f32> {
    let p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    let q = select((1. - abs(p.yx)) * select(vec2(-1.), vec2(1.), p >= vec2(0.)), p, n.z >= 0.);
    return q * 0.5 + 0.5;
}
fn unfold(q: vec2<f32>) -> vec3<f32> {
    let p = q * 2. - 1.;
    var n = vec3(p, 1. - abs(p.x) - abs(p.y));
    let t = max(-n.z, 0.);
    n.x += select(t, -t, n.x >= 0.);
    n.y += select(t, -t, n.y >= 0.);
    return normalize(n);
}

// 相对相机的位置。
fn from_eye(at: vec2<f32>, depth: f32) -> vec3<f32> {
    let q = at / u.size.xy;
    let p = u.inv * vec4(q.x * 2. - 1., 1. - q.y * 2., depth, 1.);
    return p.xyz / p.w;
}

struct Layers {
    @location(0) albedo: vec4<f32>,
    @location(1) shape: vec4<f32>,
    @location(2) light: vec4<f32>,
    @location(3) material: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// 火从热到冷的几级颜色，一级一级地变，不做平滑过渡。
struct Fire { color: vec3<f32>, bright: f32 }
fn fire(heat: f32) -> Fire {
    if heat > 1.00 { return Fire(vec3(1.00, 0.93, 0.66), 8.); }
    if heat > 0.80 { return Fire(vec3(1.00, 0.78, 0.30), 5.); }
    if heat > 0.62 { return Fire(vec3(1.00, 0.57, 0.13), 3.6); }
    if heat > 0.45 { return Fire(vec3(0.95, 0.37, 0.07), 2.4); }
    if heat > 0.31 { return Fire(vec3(0.62, 0.17, 0.06), 1.1); }
    return Fire(vec3(0.), 0.);
}

struct Bit { full: f32, a: vec4<f32>, puff: f32 }

// 一个小方块有多满。`c` 是小方块的编号。
fn bit_at(c: vec3<f32>) -> Bit {
    let q = (c + 0.5) / (CELLS * FINE);
    let a = textureSampleLevel(field_a, smooth_, q, 0.);
    let heat = a.x * 1.25;
    let thickness = (a.y + a.z) * 1.6;
    if thickness < 0.04 && heat < 0.2 { return Bit(0., a, 0.); }
    // 团块跟着烟一起往上走。
    let p = c / FINE - vec3(0.3, 1., 0.12) * u.eye.w * 1.6;
    let big = textureSampleLevel(noise, smooth_, p / 34., 0.).r;
    let small = textureSampleLevel(noise, smooth_, p / 13. + 0.37, 0.).r;
    let puff = big * 0.82 + small * 0.18;
    // 边缘按团块啃出缺口，团块上再有小团块；散的时候一颗颗掉，不是整片变淡。
    let dusty = a.z / max(a.y + a.z, 0.01);
    let bite = 1. - smoothstep(0.38, 0.78, puff);
    let grit = (hash3(vec3<i32>(c)) - 0.5) * mix(0.05, 0.3, dusty);
    let full = max(thickness - (1.15 + 0.25 * smoothstep(0.3, 0.8, u.origin.w)) * bite - 0.1 + grit * (1. - 0.5 * thickness), 1.2 * (heat - 0.25 - 0.9 * bite));
    return Bit(clamp(full * 5., 0., 1.), a, puff);
}

struct Hit { at: vec3<f32>, t: f32, face: vec3<f32>, cell: vec3<f32>, bit: Bit }

fn march(eye: vec3<f32>, dir: vec3<f32>) -> Hit {
    // 换成小方块为单位的坐标。
    let unit = u.origin.w / FINE;
    let start = (eye - u.origin.xyz) / unit;
    let inv = 1. / select(dir, vec3(1e-6), abs(dir) < vec3(1e-6));
    let whole = CELLS * FINE;
    let t0 = -start * inv;
    let t1 = (whole - start) * inv;
    let lo = min(t0, t1);
    let hi = max(t0, t1);
    var t = max(max(lo.x, max(lo.y, lo.z)), 0.) + 1e-3;
    let end = min(hi.x, min(hi.y, hi.z)) - 1e-3;
    var none: Hit;
    none.t = -1.;
    let up = vec3<f32>(dir > vec3(0.));
    var steps = 0;
    while t < end && steps < 420 {
        steps++;
        let p = start + dir * t;
        let block = floor(p / BRICK);
        if textureLoad(coarse, vec3<i32>(block), 0).r < 0.01 {
            let far = ((block + up) * BRICK - start) * inv;
            t = max(min(far.x, min(far.y, far.z)), t) + 1e-3;
            continue;
        }
        let c = floor(p);
        let bit = bit_at(c);
        if bit.full > 0. {
            // 越稀的地方方块越小，散掉时一颗颗缩没，不用半透明。
            let half = 0.5 * min(0.35 + 1.6 * bit.full, 1.);
            let a = (c + 0.5 - half - start) * inv;
            let b = (c + 0.5 + half - start) * inv;
            let near = min(a, b);
            let away = max(a, b);
            let hit = max(near.x, max(near.y, near.z));
            if hit < min(away.x, min(away.y, away.z)) && hit > 0. {
                let face = -sign(dir) * vec3<f32>(near == vec3(hit));
                return Hit(eye + dir * hit * unit, hit * unit, face, c, bit);
            }
        }
        let far = (c + up - start) * inv;
        t = max(min(far.x, min(far.y, far.z)), t) + 1e-3;
    }
    return none;
}

fn thick(q: vec3<f32>) -> f32 {
    let a = textureSampleLevel(field_a, smooth_, q, 0.);
    return a.x + a.y + a.z;
}

@fragment fn smoke_fs(@builtin(position) at: vec4<f32>) -> Layers {
    let dir = normalize(from_eye(at.xy, 0.5));
    let hit = march(u.eye.xyz, dir);
    if hit.t < 0. { discard; }
    let q = (hit.cell + 0.5) / (CELLS * FINE);
    let e = 5. / CELLS;
    let slope = vec3(
        thick(q - vec3(e.x, 0., 0.)) - thick(q + vec3(e.x, 0., 0.)),
        thick(q - vec3(0., e.y, 0.)) - thick(q + vec3(0., e.y, 0.)),
        thick(q - vec3(0., 0., e.z)) - thick(q + vec3(0., 0., e.z)));
    // 坡度太平时方向不可靠，让它慢慢归零，不要忽左忽右。
    let round = slope / (length(slope) + 0.12);
    // 以朝上为主：单靠坡度，翻滚时方块会从亮忽然跳到黑，看着晃眼。
    // 团块的明暗主要由下面取平均的光来画。
    let n = normalize(hit.face * 0.1 + round * 0.4 + vec3(0., 1., 0.));
    // 光按烟团外面一小片取平均，相邻的方块深浅才连得上，不会一块亮一块暗地闪。
    var b = vec4(0.);
    var sky = 0.;
    for (var k = 0; k < 8; k++) {
        let away = vec3(f32(k & 1), f32((k >> 1) & 1), f32((k >> 2) & 1)) * 3.6 - 1.8;
        let w = q + (round * 2.8 + away) / CELLS;
        b += textureSampleLevel(field_b, smooth_, w, 0.) / 8.;
        sky += textureSampleLevel(field_a, smooth_, w, 0.).w / 8.;
    }
    let spot = hash3(vec3<i32>(hit.cell));
    let a = hit.bit.a;
    // 表面往里看一点取温度；鼓出来的地方先凉，缝里还亮着。
    let inner = textureSampleLevel(field_a, smooth_, q - n * 1.4 / CELLS, 0.).x;
    let heat = max(a.x, inner) * 1.25 + (spot - 0.5) * 0.05 - (hit.bit.puff - 0.55) * 1.1;
    let burn = fire(heat);
    let soot = a.y;
    let dust = a.z;
    let age = 1. - clamp(soot * 1.5, 0., 1.);
    var smoke = mix(vec3(0.40, 0.395, 0.40), vec3(0.68, 0.685, 0.70), age);
    smoke = mix(smoke, vec3(0.76, 0.67, 0.54), clamp(dust * 1.4 / max(soot + dust, 0.02), 0., 1.));
    smoke *= 0.985 + 0.03 * spot;
    // 背光面慢慢暗下去，没有硬的明暗交界；凹处按大团块再暗一点。
    let toward = dot(round, u.sun.xyz) * 0.5 + 0.5;
    smoke *= mix(0.42, 1., smoothstep(0.1, 0.85, toward)) * mix(0.78, 1., smoothstep(0.4, 0.68, hit.bit.puff));
    // 火映在烟上：越靠近火越红。
    let near_fire = clamp(b.y * 3.2, 0., 1.);
    var color = mix(smoke, vec3(0.93, 0.42, 0.14), near_fire * 0.75);
    var bright = near_fire * near_fire * 1.5;
    if burn.bright > 0. { color = burn.color; bright = burn.bright; }
    let open = mix(0.6, 1., sky);
    let sun = mix(0.45, 1., smoothstep(0.02, 0.85, b.x));
    var o: Layers;
    o.albedo = vec4(color, 1.);
    o.shape = vec4(fold(n), open, 1.);
    o.light = vec4(sun, 0., sqrt(min(bright, 60.) / 64.), 0.);
    o.material = vec4(1., 0., MARK, 0.);
    let clip = u.eye_proj * vec4(hit.at - u.eye.xyz, 1.);
    o.depth = clip.z / clip.w;
    return o;
}

struct SparkOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) color: vec4<f32>,
    @location(1) @interpolate(flat) n: vec3<f32>,
}
@vertex fn spark_vs(@builtin(vertex_index) v: u32, @location(0) at: vec4<f32>, @location(1) color: vec4<f32>) -> SparkOut {
    let side = v / 6u;
    let k = array<vec2<f32>, 6>(vec2(-1., -1.), vec2(1., -1.), vec2(1., 1.), vec2(-1., -1.), vec2(1., 1.), vec2(-1., 1.))[v % 6u];
    let s = select(-1., 1., (side & 1u) == 1u);
    var p = vec3(k, s);
    var n = vec3(0., 0., s);
    if side / 2u == 1u { p = vec3(s, k); n = vec3(s, 0., 0.); }
    if side / 2u == 2u { p = vec3(k.x, s, k.y); n = vec3(0., s, 0.); }
    return SparkOut(u.eye_proj * vec4(at.xyz + p * at.w - u.eye.xyz, 1.), color, n);
}
@fragment fn spark_fs(i: SparkOut) -> Layers {
    var o: Layers;
    o.albedo = vec4(i.color.rgb, 1.);
    o.shape = vec4(fold(i.n), 1., 1.);
    o.light = vec4(1., 0., sqrt(min(i.color.a, 60.) / 64.), 0.);
    o.material = vec4(1., 0., MARK, 0.);
    o.depth = i.clip.z;
    return o;
}

struct Burnt { @location(0) dark: vec4<f32>, @location(1) ember: vec4<f32> }

// 炸过的地面按贴图的像素熏黑，近处还有没灭的火星；引信从炸药顶上一排排往下烧。
@fragment fn scorch_fs(@builtin(position) at: vec4<f32>) -> Burnt {
    let depth = textureLoad(depth_map, vec2<i32>(at.xy), 0);
    if depth >= 1. { discard; }
    let to = from_eye(at.xy, depth);
    let p = u.eye.xyz + to;
    let px = floor(p * 16. - normalize(to) * 0.02);
    let grain = hash3(vec3<i32>(px));
    let lump = textureSampleLevel(noise, smooth_, px / 16. / 9., 0.).r;
    var black = 0.;
    var ember = 0.;
    for (var i = 0u; i < u32(u.counts.x); i++) {
        let b = u.bursts[i];
        let d = distance(p, b.xyz) / b.w;
        let k = 1. - smoothstep(0.45, 1.05, d + (lump - 0.5) * 0.5);
        black = max(black, k);
        let age = u.ages[i].x;
        let live = (1. - smoothstep(1., 6., age)) * (1. - smoothstep(0.35, 0.85, d));
        ember = max(ember, live * step(0.985 - 0.05 * live, grain));
    }
    var dark = mix(vec3(1.), vec3(0.34, 0.31, 0.30), black * (0.55 + 0.45 * step(0.25, grain)));
    var glow = ember * 0.9;
    for (var i = 0u; i < u32(u.counts.y); i++) {
        let f = u.fuses[i];
        let q = p - f.xyz;
        if all(q > vec3(-0.02)) && all(q < vec3(1.02)) {
            let c = floor(clamp(q, vec3(0.), vec3(0.999)) * 16.);
            let line = (1. - f.w) * 17. + (hash3(vec3(i32(c.x + c.z * 3.), 7, 1)) - 0.5) * 3.;
            let over = c.y - line;
            if over > 0. {
                dark = vec3(0.42, 0.34, 0.30);
                glow = select(select(0., 0.35, grain > 0.86), 1.4 - over * 0.35, over < 2.5);
            }
        }
    }
    return Burnt(vec4(dark, 1.), vec4(0., 0., sqrt(glow * 4. / 64.), 0.));
}

// 从地面往灯走，看中间有没有方块挡着。
fn clear_to(p: vec3<f32>, lamp: vec3<f32>) -> f32 {
    var open = 1.;
    for (var k = 1; k < 10; k++) {
        let q = (mix(p, lamp, f32(k) / 10.) - u.origin.xyz) / u.origin.w / CELLS;
        if all(q > vec3(0.)) && all(q < vec3(1.)) {
            open = min(open, 1. - textureSampleLevel(field_b, smooth_, q, 0.).z);
        }
    }
    return open;
}

@fragment fn ground_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(at.xy);
    let depth = textureLoad(depth_map, px, 0);
    let mat = textureLoad(material_map, px, 0);
    if depth >= 1. || (abs(mat.z - MARK) < 0.002 && mat.x > 0.99) { discard; }
    let p = u.eye.xyz + from_eye(at.xy, depth);
    let n = unfold(textureLoad(shape_map, px, 0).xy);
    let base = pow(textureLoad(albedo_map, px, 0).rgb, vec3(2.2));
    let q = (p + n * u.origin.w - u.origin.xyz) / u.origin.w / CELLS;
    // 场外的地面顺着太阳方向走进场里再取。
    var through = 1.;
    if all(q > vec3(0.)) && all(q < vec3(1.)) {
        let edge = min(min(min(q.x, 1. - q.x), min(q.z, 1. - q.z)) * 12., 1.);
        through = mix(1., textureSampleLevel(field_b, smooth_, q, 0.).x, edge);
    }
    let shade = mix(1., through, u.sun.w * max(dot(n, u.sun.xyz), 0.) / max(u.sun.y, 0.3));
    var light = vec3(0.);
    for (var i = 0u; i < u32(u.counts.z); i++) {
        let l = u.lamps[i];
        let to = l.xyz - p;
        let d2 = dot(to, to);
        let face = clamp(dot(n, to / sqrt(d2)) * 0.8 + 0.2, 0., 1.);
        light += vec3(1., 0.50, 0.17) * (l.w * face / (d2 + l.w * 0.5 + 1.)) * clear_to(p + n * 0.6 * u.origin.w, l.xyz);
    }
    return vec4(base * light * (2.2 + 5. * u.counts.w), clamp(shade, 0., 1.));
}
