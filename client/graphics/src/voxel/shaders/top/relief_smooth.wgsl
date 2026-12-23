// 高清贴图的凹凸。画得细的贴图画的是连续的起伏，照像素一格格走，侧面会变成一道道台阶；
// 这里把高度连成斜面再找视线的落点。细到一个像素以下的起伏改看缩小后的那一级，远处也不断、不闪。

const SMOOTH_FROM = 128.;       // 一格方块画这么多像素起，算连续的起伏；原图这么细、缩小了用的也算
const SMOOTH_STEPS = 72.;     // 多数视线几步就停；步子大过一个像素，细缝就断成虚线
const SMOOTH_SUN_STEPS = 12.;
const SMOOTH_SUN_REACH = 0.6;   // 影子最多往太阳那边找这么远，单位格
const SMOOTH_GRAZE = 0.16;      // 视线贴着面时横移不再加长，免得拖出长条

fn is_smooth(tile: u32, side: f32) -> bool { return side >= SMOOTH_FROM || level_mark(tile) == FINE_LEVEL; }

// `p` 处凹下去多少格，四个像素之间连成斜面。
fn hollow_smooth(p: vec2<f32>, tile: u32, level: i32) -> f32 {
    if tile >= PAGE { return (1. - textureSampleLevel(surfaces_more, smooth_sampler, p, tile - PAGE, f32(level)).a) * RELIEF_DEPTH; }
    return (1. - textureSampleLevel(surfaces, smooth_sampler, p, tile, f32(level)).a) * RELIEF_DEPTH;
}

// 一个点有 `wide` 格宽时该看哪一级，不比画上去的那级 `finest` 更细。
fn level_for(wide: f32, finest: i32) -> i32 {
    let most = i32(textureNumLevels(surfaces)) - 1;
    return clamp(i32(round(log2(max(wide * f32(textureDimensions(surfaces).x), 1.)))), finest, most);
}

// 同 `sink`，没有直立的侧壁。`wide` 是一个像素盖住几格方块。
fn sink_smooth(uv: vec2<f32>, d: vec3<f32>, tile: u32, shrink: f32, wide: f32) -> Relief {
    let go = d.xy / max(-d.z, SMOOTH_GRAZE); // 每深一格横移多少
    let most = RELIEF_DEPTH * shrink;
    let level = level_for(wide, drawn_level(tile));
    let texel = 1. / f32(textureDimensions(surfaces, level).x);
    let steps = clamp(ceil(length(go) * most / texel), 6., SMOOTH_STEPS);
    let pace = most / steps;
    var z = 0.;
    var gap = hollow_smooth(uv, tile, level) * shrink; // 视线还高出表面多少
    var over = 0.; // 刚走过的那几步，坑底离视线多远
    for (var k = 0.; k < steps && gap > 0.; k += 1.) {
        let next = z + pace;
        let left = hollow_smooth(uv + go * next, tile, level) * shrink - next;
        if left <= 0. {
            // 两步之间按直线估落点。落在陡壁上时往坑里退一点再取颜色，斜着看细缝才不会只剩对面的边。
            let drop = max(gap, over);
            z += pace * gap / max(gap - left, 1e-6);
            // 草皮到处是细坑，全往坑里取会整片变暗，照落点取就好。
            let steep = select(smoothstep(0.7, 2., drop / texel), 0., soaks_up(detail_load(vec2(0), tile, 0).z));
            return Relief(uv + go * z - normalize(go + vec2(1e-6, 0.)) * texel * 1.3 * steep, vec2(0.), z, 0.);
        }
        z = next;
        over = max(gap, over * 0.6);
        gap = left;
    }
    return Relief(uv + go * z, vec2(0.), z, 0.);
}

// 同 `relief_sun`，影子边缘是软的。离得越远看得越粗，几步就够。
fn relief_sun_smooth(base: Relief, l: vec3<f32>, tile: u32, shrink: f32, wide: f32) -> f32 {
    if l.z <= 0.01 || base.deep <= 0. { return 1.; }
    let slope = l.xy / l.z;
    let lean = length(slope);
    let finest = drawn_level(tile);
    // 步子只看太阳的方向，不看这一点有多深：同一小块的四个像素要取同一级贴图，软件渲染才不会取错。
    let rise = min(RELIEF_DEPTH * shrink, SMOOTH_SUN_REACH / max(lean, 1e-3));
    var dark = 0.;
    for (var k = 1.; k <= SMOOTH_SUN_STEPS; k += 1.) {
        let t = k / SMOOTH_SUN_STEPS;
        let up = rise * t * t;
        // 升到表面以上就不会再被挡住。
        if up >= base.deep { break; }
        let stride = lean * rise * 2. * t / SMOOTH_SUN_STEPS;
        let ground = hollow_smooth(base.uv + slope * up, tile, level_for(max(wide, stride), finest)) * shrink;
        // 挡住太阳的那块比光线高出多少，离得越远半影越宽。
        dark = max(dark, (base.deep - up - ground) / (0.012 + lean * up * 0.08));
    }
    // 几何贴图里这一项只有四档。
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
