// 高清贴图的凹凸。画得细的贴图画的是连续的起伏，照像素一格格走，侧面会变成一道道台阶；
// 这里把高度连成斜面再找视线的落点。细到一个像素以下的起伏改看缩小后的那一级，远处也不断、不闪。

const SMOOTH_FROM = 128.;       // 一格方块画这么多像素起，算连续的起伏；原图这么细、缩小了用的也算
const SMOOTH_SUN_REACH = 0.6;   // 影子最多往太阳那边找这么远，单位格
const SMOOTH_GRAZE = 0.16;      // 视线贴着面时横移不再加长，免得拖出长条

fn is_smooth(tile: u32, side: f32) -> bool { return side >= SMOOTH_FROM || level_mark(tile) == FINE_LEVEL; }

// `p` 处凹下去多少格，四个像素之间连成斜面，小数级由采样器在相邻两级间平滑过渡。
fn hollow_smooth(p: vec2<f32>, tile: u32, level: f32) -> f32 {
    if tile >= PAGE * 2u { return (1. - textureSampleLevel(surfaces_third, smooth_sampler, p, tile - PAGE * 2u, level).a) * RELIEF_DEPTH; }
    if tile >= PAGE { return (1. - textureSampleLevel(surfaces_more, smooth_sampler, p, tile - PAGE, level).a) * RELIEF_DEPTH; }
    return (1. - textureSampleLevel(surfaces, smooth_sampler, p, tile, level).a) * RELIEF_DEPTH;
}

// 一个点有 `wide` 格宽时该看哪一级（保留小数以消除跨层跳变），不比画上去的那级 `finest` 更细。
fn level_for(wide: f32, finest: i32) -> f32 {
    let most = f32(textureNumLevels(surfaces) - 1u);
    return clamp(log2(max(wide * f32(textureDimensions(surfaces).x), 1.)), f32(finest), most);
}

// 同 `sink`，没有直立的侧壁。`wide` 是一个像素盖住几格方块。
fn sink_smooth(uv: vec2<f32>, d: vec3<f32>, tile: u32, shrink: f32, wide: f32) -> Relief {
    let go = d.xy / max(-d.z, SMOOTH_GRAZE); // 每深一格横移多少
    let most = RELIEF_DEPTH * shrink;
    let lean = length(go);
    let travel = lean * most;
    // 步数不够时看粗一级。整条视线用同一连续层级，步距和退量都随层级平滑变化。
    let boost = g.physical.w * smoothstep(0.5, 1., shrink) * smoothstep(0.5, 2., lean);
    let budget = SMOOTH_STEPS * (1. + boost);
    let level = level_for(max(wide, travel / budget), drawn_level(tile));
    var gap = hollow_smooth(uv, tile, level) * shrink; // 视线还高出表面多少
    // 正视时整条射线都在同一坐标，入口采样已给出落点深度。
    if all(go == vec2(0.)) { return Relief(uv, vec2(0.), gap, 0.); }
    let texel = exp2(level) / f32(textureDimensions(surfaces).x);
    // 只在末尾截短最后一步，视角稍变时前面的采样点就不会跟着取整而移动。
    let steps = clamp(travel / texel * (1. + 0.5 * boost), 6., budget);
    let pace = most / steps;
    var z = 0.;
    var previous = 0.;
    for (var k = 0.; k < steps && gap > 0.; k += 1.) {
        let next = min(z + pace, most);
        let left = hollow_smooth(uv + go * next, tile, level) * shrink - next;
        let drop = gap - left - (next - z); // 扣掉视线下降的距离，平底不算陡壁
        if left <= 0. {
            // 两步之间按直线估落点。落在陡壁上时往坑里退一点再取颜色，斜着看细缝才不会只剩对面的边。
            // 两端已夹住交点，gap > 0 且 left <= 0，分母必为正。
            let t = gap / (gap - left);
            z = mix(z, next, t);
            // 估计落点往前一步内的高差，让落点跨过采样点时退量连续。
            let rise = mix(previous, drop, t);
            // 草皮上的细坑不退。退回的距离最多到入射点，正对表面时没有横移。
            if rise > 0.7 * texel && !soaks_up(detail_load(vec2(0), tile, 0).z) {
                let back = min(z, 1.3 * texel / max(lean, 1e-6));
                return Relief(uv + go * (z - back * smoothstep(0.7, 2., rise / texel)), vec2(0.), z, 0.);
            }
            break;
        }
        previous = drop;
        z = next;
        gap = left;
    }
    return Relief(uv + go * z, vec2(0.), z, 0.);
}

// 同 `relief_sun`，影子边缘是软的。离得越远看得越粗，几步就够。
fn relief_sun_smooth(base: Relief, l: vec3<f32>, tile: u32, shrink: f32, wide: f32) -> f32 {
    if l.z <= 0.01 || base.deep <= 0. { return 1.; }
    let slope = l.xy / l.z;
    let lean = length(slope);
    // 步子只看太阳的方向，不看这一点有多深：同一小块的四个像素要取同一级贴图，软件渲染才不会取错。
    let rise = min(RELIEF_DEPTH * shrink, SMOOTH_SUN_REACH / max(lean, 1e-3));
    let budget = SMOOTH_SUN_STEPS * (1. + g.physical.w * smoothstep(0.5, 1., shrink) * smoothstep(0.3, 1.5, lean));
    let first = rise / (budget * budget);
    // 四档受光，smoothstep(0., 1., 0.25) = 5/32 不到半档。半影至少宽 0.012。
    if first + 0.003 >= base.deep { return 1.; }
    let finest = drawn_level(tile);
    var dark = 0.;
    for (var k = 1.; k <= budget; k += 1.) {
        let up = first * k * k;
        // 光线只会升高、半影只会变宽，最高的凸起也不能让影子再深时就停。
        let width = 0.012 + lean * up * 0.08;
        if base.deep - up <= max(dark, 0.25) * width { break; }
        // 两点间的实际距离。用终点的斜率会把第一步算成两倍，漏掉近处的细棱。
        let stride = lean * first * (2. * k - 1.);
        let ground = hollow_smooth(base.uv + slope * up, tile, level_for(max(wide, stride), finest)) * shrink;
        // 挡住太阳的那块比光线高出多少，离得越远半影越宽。
        dark = max(dark, (base.deep - up - ground) / width);
        if dark >= 1. { return 0.; }
    }
    return 1. - smoothstep(0., 1., dark);
}

// 高清的草叶和树叶边缘镂空得很细，走近后照像素取，斜着的叶尖会断成一串点。取四个像素连成斜边，
// 颜色只算画了东西的像素。贴图不跨过自己的边，免得草根的那一行接到草尖上。
fn soft_cut(uv: vec2<f32>, tile: u32, side: f32, x: vec2<f32>, y: vec2<f32>) -> vec4<f32> {
    let q = uv * side - 0.5;
    var low = floor(uv) * side;
    var high = low + side - 1.;
    // 装饰草一张图上下叠两条，见 `below_tip`，各占半张。
    if uv.x >= 1. && uv.x < 4. {
        low.y = floor(uv.y * 2.) * side * 0.5;
        high.y = low.y + side * 0.5 - 1.;
    }
    let c = floor(q);
    let t = q - c;
    var sum = vec4(0.);
    for (var k = 0; k < 4; k++) {
        let d = vec2(f32(k & 1), f32(k >> 1));
        let p = clamp(c + d, low, high);
        let s = tile_grad((p + 0.5) / side, tile, x, y);
        let w = mix(1. - t, t, d);
        sum += vec4(s.rgb * s.a, s.a) * w.x * w.y;
    }
    // 斜着相接的两个像素之间正好是一半，界线放低一点才连得住。
    return vec4(sum.rgb / max(sum.a, 1e-4), min(sum.a + 0.1, 1.));
}

// 视线进了凹凸以后落在哪，太阳照不照得到。`seen`、`l` 是贴图坐标里视线和太阳的方向。
struct Bumped { hit: Relief, sun: f32 }

fn bumped(uv: vec2<f32>, seen: vec3<f32>, l: vec3<f32>, tile: u32, shrink: f32, wide: f32, smooth_bumps: bool) -> Bumped {
    if smooth_bumps {
        let hit = sink_smooth(uv, seen, tile, shrink, wide);
        return Bumped(hit, relief_sun_smooth(hit, l, tile, shrink, wide));
    }
    let hit = sink(uv, seen, tile, shrink);
    return Bumped(hit, mix(1., relief_sun(hit, l, tile, shrink), smoothstep(0.004, 0.02, hit.deep)));
}
