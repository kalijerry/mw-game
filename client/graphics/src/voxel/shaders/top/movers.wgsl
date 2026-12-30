// 倒影里会动的模型：玩家（第一人称时自己也在）、生物、掉落物和载具。
// 它们不在体素网格里，每帧把面排成一棵包围盒树送来，布局见 voxel/movers.rs：
// 第 0 项是节点数和第一个面在哪一项，然后每个节点两项、每个面三项。
// 节点的两个 w 各有高 16 位装方向掩码。每个方向四位，叶子逐面标记，里层标记整枝。
// 打光和半透明的第 1 组在同一个编号上绑它。没有模型时节点数为 0，一步不走。
@group(1) @binding(13) var<storage, read> movers: array<vec4<u32>>;

const MOVER_NODES = 384u;   // 一条射线最多看几个节点，正常几十个就走完
const MOVER_NEAR = 0.002;  // 比这还近的是射线出发的那个面
const MOVER_HOLES = 3;     // 最多穿过几层贴图上的洞
const MOVER_WAKE = 0.12;   // 离模型的盒子这么近也算擦过：它上一帧可能就在这里，单位格

// 这个像素的射线有没有擦过会动的模型。
var<private> mover_brushed: bool;

fn any_movers() -> bool { return movers[0].x > 0u; }

// 射线碰到的面。`t` 小于 0 是没碰到。
struct Body {
    t: f32,
    n: vec3<f32>,
    uv: vec2<f32>,
    drawn: f32,      // 一格里有几张贴图那么宽，挑清晰度用
    look: u32,       // 贴图、标志、遮蔽
    light: u32,      // 高 16 位是方块光、天光
}
const NO_BODY = Body(-1., vec3(0.), vec2(0.), 1., 0u, 0u);

fn mover_uv(bits: u32, look: u32) -> vec2<f32> {
    let uv = vec2(f32(bits & 255u), f32((bits >> 8u) & 255u));
    return select(uv, uv / 32., ((look >> 16u) & FINE_UV) != 0u);
}

// 只记最近面的相交数据，走完树才解贴图和受光。
struct MoverHit {
    t: f32,
    side: vec2<f32>,
    n: vec3<f32>,
    nn: f32,
    first: u32,
}
const NO_MOVER_HIT = MoverHit(-1., vec2(0.), vec3(0.), 0., 0u);

// 在面外、背对射线或不在 low 到 high 之间时 t 小于 0。
fn meet_quad(first: u32, o: vec3<f32>, d: vec3<f32>, low: f32, high: f32) -> MoverHit {
    let a = bitcast<vec3<f32>>(movers[first + 1u].xyz);
    let b = bitcast<vec3<f32>>(movers[first + 2u].xyz);
    let n = cross(a, b);
    let facing = dot(n, d);
    if facing >= 0. { return NO_MOVER_HIT; }
    let from_o = bitcast<vec3<f32>>(movers[first].xyz) - o;
    let t = dot(from_o, n) / facing;
    if t <= low || t >= high { return NO_MOVER_HIT; }
    let p = d * t - from_o;
    let nn = dot(n, n);
    let x = dot(cross(p, b), n) / nn;
    let y = dot(cross(a, p), n) / nn;
    let inside = x >= 0. && y >= 0. && x <= 1. && y <= 1.;
    if inside {
        mover_brushed = true;
    } else if !mover_brushed {
        let pad = MOVER_WAKE / vec2(length(a), length(b));
        if x >= -pad.x && y >= -pad.y && x <= 1. + pad.x && y <= 1. + pad.y {
            mover_brushed = true;
        }
    }
    if x < 0. || y < 0. || x > 1. || y > 1. { return NO_MOVER_HIT; }
    return MoverHit(t, vec2(x, y), n, nn, first);
}

fn mover_body(hit: MoverHit) -> Body {
    if hit.t < 0. { return NO_BODY; }
    let look = movers[hit.first].w;
    let one = movers[hit.first + 1u];
    let two = movers[hit.first + 2u];
    let a = bitcast<vec3<f32>>(one.xyz);
    let b = bitcast<vec3<f32>>(two.xyz);
    let uv = mover_uv(one.w, look);
    let across = mover_uv(one.w >> 16u, look) - uv;
    let along = mover_uv(two.w, look) - uv;
    let drawn = max(length(across) / length(a), length(along) / length(b));
    return Body(hit.t, hit.n / sqrt(hit.nn), uv + across * hit.side.x + along * hit.side.y, drawn, look, two.w);
}

// 穿过贴图洞时沿同一条射线再找，重复使用射线和包围盒所需的数据。
struct MoverRay {
    o: vec3<f32>,
    d: vec3<f32>,
    inv: vec3<f32>,
    slack: vec3<f32>,
    octant: u32,
}
fn mover_ray(start: vec3<f32>, dir: vec3<f32>) -> MoverRay {
    let d = select(dir, vec3(1e-6), abs(dir) < vec3(1e-6));
    let inv = 1. / d;
    let positive = select(vec3(0u), vec3(1u, 2u, 4u), d > vec3(0.));
    return MoverRay(start + g.eye_time.xyz, d, inv, MOVER_WAKE * abs(inv), positive.x | positive.y | positive.z);
}

// 沿射线在 low 到 high 格之间最先碰到哪个面。
fn meet_mover(ray: MoverRay, header: vec2<u32>, low: f32, high: f32) -> Body {
    var best = NO_MOVER_HIT;
    var far = high;
    let count = header.x;
    let bits = 16u + 4u * (ray.octant & 3u);
    var i = 0u;
    for (var k = 0u; k < MOVER_NODES; k++) {
        if i >= count { break; }
        let lo = movers[1u + 2u * i];
        let hi = movers[2u + 2u * i];
        let skip = lo.w & 0xffffu;
        let back = (select(lo.w, hi.w, ray.octant >= 4u) >> bits) & 15u;
        // 全是背面时不用测盒子。仍保留旧遍历上限，否则跳过中间分枝可能找到原来够不到的面。
        if back == 15u && (skip == i + 1u || skip == count || count - i <= MOVER_NODES - k) {
            i = skip;
            continue;
        }
        let a = (bitcast<vec3<f32>>(lo.xyz) - ray.o) * ray.inv;
        let b = (bitcast<vec3<f32>>(hi.xyz) - ray.o) * ray.inv;
        let enter = min(a, b) - ray.slack;
        let leave = max(a, b) + ray.slack;
        let t = max(enter.x, max(enter.y, enter.z));
        let out = min(leave.x, min(leave.y, leave.z));
        if t > min(far, out) || out < low {
            i = skip;
            continue;
        }
        let held = (hi.w >> 12u) & 15u;
        let first = header.y + (hi.w & 0xfffu) * 3u;
        // 从低位开始，保持同距面原先的先后。未使用的叶子槽也标为背面。
        for (var front = (~back) & ((1u << held) - 1u); front != 0u; front &= front - 1u) {
            let q = firstTrailingBit(front);
            let one = meet_quad(first + q * 3u, ray.o, ray.d, low, far);
            if one.t >= 0. {
                best = one;
                far = one.t;
            }
        }
        // 先序排列：里层的节点紧跟在后面，叶子的下一个就是跳过它以后的那个。
        i += 1u;
    }
    return mover_body(best);
}

// `at`（相对相机）是不是在某个模型的面上。画面里的一点属于会动的模型时，画面只看得见它朝镜头的那一面，
// 倒影要的往往是另一面，不能拿来用。
fn on_mover(at: vec3<f32>) -> bool {
    let p = at + g.eye_time.xyz;
    let slack = 0.015 + length(at) * 0.002;
    let header = movers[0].xy;
    var i = 0u;
    for (var k = 0u; k < MOVER_NODES; k++) {
        if i >= header.x { break; }
        let lo = movers[1u + 2u * i];
        let hi = movers[2u + 2u * i];
        if any(p < bitcast<vec3<f32>>(lo.xyz) - slack) || any(p > bitcast<vec3<f32>>(hi.xyz) + slack) {
            i = lo.w & 0xffffu;
            continue;
        }
        let held = (hi.w >> 12u) & 15u;
        for (var q = 0u; q < 4u; q++) {
            if q >= held { break; }
            let first = header.y + ((hi.w & 0xfffu) + q) * 3u;
            let a = bitcast<vec3<f32>>(movers[first + 1u].xyz);
            let b = bitcast<vec3<f32>>(movers[first + 2u].xyz);
            let away = p - bitcast<vec3<f32>>(movers[first].xyz);
            let n = cross(a, b);
            let nn = dot(n, n);
            if !(abs(dot(away, n)) < slack * sqrt(nn)) { continue; }
            let x = dot(cross(away, b), n) / nn;
            let y = dot(cross(a, away), n) / nn;
            let edge = slack / vec2(length(a), length(b));
            if x > -edge.x && x < 1. + edge.x && y > -edge.y && y < 1. + edge.y {
                return true;
            }
        }
        i += 1u;
    }
    return false;
}

fn body_tile(b: Body) -> u32 { return b.look & 0xffffu; }

// 贴图取第几级。`away` 是倒影离镜头一共多远，`wide` 是每走一格模糊开多少格。
// `size` 是一张贴图边长多少像素。
fn body_level(b: Body, size: f32, away: f32, wide: f32) -> f32 {
    return log2(max(size * b.drawn * max(b.t * wide, away * 0.0007), 1.));
}

// 碰到的面有多亮，和主画面里直接看它时同一套光。`shown` 是贴图的颜色。
fn body_light(b: Body, start: vec3<f32>, dir: vec3<f32>, shown: vec3<f32>) -> vec3<f32> {
    let flags = (b.look >> 16u) & 255u;
    let ao = b.look >> 24u;
    let c = albedo(hurt_rgb(shown, hurt_level(flags, ao)));
    if (flags & EMISSIVE) != 0u && on(FX_LAMP) { return c * PLAIN_GLOW; }
    let lit = vec4(f32(b.light >> 24u), f32((b.light >> 16u) & 255u), 0., 0.) / 255.;
    let world = start + dir * b.t + g.eye_time.xyz;
    return c * received(world, b.n, lit, select(AO[ao & 3u], 1., is_hurt(flags)));
}

// 碰到的模型和那一点的颜色。
struct BodySeen { body: Body, shown: vec3<f32> }

// 打光通道里用：最先碰到的模型，贴图上的洞穿过去。
fn mover_ahead(start: vec3<f32>, dir: vec3<f32>, wide: f32, reach: f32) -> BodySeen {
    let header = movers[0].xy;
    if header.x == 0u { return BodySeen(NO_BODY, vec3(0.)); }
    let ray = mover_ray(start, dir);
    var low = MOVER_NEAR;
    for (var k = 0; k < MOVER_HOLES; k++) {
        let b = meet_mover(ray, header, low, reach);
        if b.t < 0. { break; }
        let size = f32(textureDimensions(grid_tiles).x);
        let tex = grid_tile(b.uv, body_tile(b), body_level(b, size, length(start) + b.t, wide));
        if tex.a >= 0.5 { return BodySeen(b, tex.rgb); }
        low = b.t;
    }
    return BodySeen(NO_BODY, vec3(0.));
}

// 玻璃和冰里自己的样子：rgb 是亮度，a 是走了多远，没有时小于 0。这一步读不到体素网格，不知道中间有没有墙，
// 只认镜头跟前的身体：看得见这块玻璃，它们之间就没有东西挡着。
const SELF_NEAR = 2.5;
fn self_in_glass(start: vec3<f32>, dir: vec3<f32>) -> vec4<f32> {
    let header = movers[0].xy;
    if header.x == 0u { return vec4(-1.); }
    let ray = mover_ray(start, dir);
    let away = length(start);
    var low = MOVER_NEAR;
    for (var k = 0; k < MOVER_HOLES; k++) {
        let b = meet_mover(ray, header, low, away + SELF_NEAR);
        if b.t < 0. || length(start + dir * b.t) > SELF_NEAR { break; }
        let tile = body_tile(b);
        let level = body_level(b, f32(textureDimensions(tiles).x), away + b.t, 0.002);
        var tex: vec4<f32>;
        if tile >= ATLAS { tex = textureSampleLevel(atlas, tile_sampler, atlas_uv(b.uv, tile), atlas_layer(tile), level); }
        else if tile >= PAGE * 2u { tex = textureSampleLevel(tiles_third, tile_sampler, b.uv, tile - PAGE * 2u, level); }
        else if tile >= PAGE { tex = textureSampleLevel(tiles_more, tile_sampler, b.uv, tile - PAGE, level); }
        else { tex = textureSampleLevel(tiles, tile_sampler, b.uv, tile, level); }
        if tex.a >= 0.5 { return vec4(body_light(b, start, dir, tex.rgb), b.t); }
        low = b.t;
    }
    return vec4(-1.);
}

// 把自己叠到玻璃的倒影上。`echo` 是画面里找到的东西，比自己近的留着。
fn with_self(mirrored: vec3<f32>, start: vec3<f32>, dir: vec3<f32>, echo: Echo) -> vec3<f32> {
    let me = self_in_glass(start, dir);
    if me.a < 0. { return mirrored; }
    let nearer = echo.seen * f32(length(echo.at - start) < me.a);
    return mix(me.rgb, mirrored, nearer);
}
