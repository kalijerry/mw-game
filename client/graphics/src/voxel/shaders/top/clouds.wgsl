// 最高档的云，写线性亮度。低处是有厚度的团块，沿用 ../clouds.wgsl 的雕刻办法，
// 哪里有云另算；高处的薄云和照到云上的日光颜色在 clouds_high.wgsl。光照用多次散射的近似。

// 低云的团块最高长到这里。
const MASS_TOP = 520.;

// 这条视线上的云每前进一帧在画面上挪多少，由两项算出，都按挡住了几成累加：
// x 是距离的倒数，y 再乘上飘的快慢（低云为 1）。没有云是 0，等于无穷远。
var<private> cloud_pace: vec2<f32>;

// 积云少的日子，云又低又长，像一条条带子；多的日子才一堆堆翻上去。
// 新云层打开时，当天的扁平和当地的类型取大的。
fn flatness() -> f32 {
    let all_day = (1. - smoothstep(0.30, 0.62, day.weather.y)) * (1. - day.cloud.w);
    if styled_clouds() { return mix(all_day, cloud_grains.shape.y, 0.85); }
    if layered_sky() { return max(all_day, (1. - smoothstep(0.1, 0.45, sky_weather.y)) * (1. - day.cloud.w)); }
    return all_day;
}

// 低云在平面上一点有多厚，0 没有。晴天是散开的团块；阴天连成片但留着薄处和缝，
// 日光从那里漏下来；雷雨时缝也合上。
fn mass_cover(p: vec2<f32>) -> f32 {
    let b = flat_grain(GRAIN_MASS_SMALL, p, 0.7).r;
    let sunny = clear_day();
    // 大的轮廓只取用得上的那种：阴雨天和积云多的日子没有长条，不多取一次。
    let banded = flatness();
    var two = 0.;
    if banded < 1. { two = (flat_grain(GRAIN_MASS_WIDE, p, 0.3).r * mix(0.44, 0.59, sunny) + b * mix(0.38, 0.23, sunny)) * (1. - banded); }
    // 又低又长的云顺着风连成一条条，越近地平线叠得越密。
    if banded > 0. { two += (flat_grain(GRAIN_MASS_BAND, p, 0.45).r * 0.74 + b * 0.10) * banded; }
    let most = mix(0.18, 0.16, banded);
    let grey = day.cloud.w;
    let storm = day.weather.x;
    // 晴天有多少积云天天不同。
    var more = (day.weather.y - 0.5) * 0.24 * (1. - grey) + 0.2 * storm;
    // 晴天有成群的云也有大片空地，云多的地方少加一些，不连成一整片；阴天只让厚薄稍有变化。
    if layered_sky() { more += sky_weather.x * mix(select(0.20, 0.07, sky_weather.x > 0.), 0.10, grey); }
    if styled_clouds() { more += (cloud_grains.shape.x - 0.5) * mix(0.48, 0.20, grey); }
    let none = mix(0.50, 0.16, grey) - more;
    let whole = mix(0.68, 0.72, grey) - more;
    // 细的一层最多添 `most`：添满也没有云，或者不添也已最厚，就不用取。
    if two + most <= none { return 0.; }
    if two >= whole { return 1.; }
    // 再揉一层细的，团块才不是圆的。
    return smoothstep(none, whole, two + flat_grain(GRAIN_MASS_EDGE, p, 0.1).r * most);
}

// 团块：底面平，顶上一簇簇翻起来。大团定轮廓，两层小团从外往里啃，越靠顶啃得越碎。
// `stride` 是取样一步多长，比步子还小的团看不准，抹平，不然云上会出一圈圈波纹。
fn heap(p: vec3<f32>, cover: f32, stride: f32) -> f32 {
    let h = (p.y - CLOUD_LOW) / (MASS_TOP - CLOUD_LOW);
    // 中间一大片一样高，只在边上矮下去，云顶才是一堆圆包而不是尖的。
    let sunny = clear_day();
    let slab = flatness();
    var top = mix(0.12, 1., smoothstep(0.05, 0.75, cover) * (0.55 + 0.45 * cover)) * mix(1., 0.24, slab) * mix(1., 0.85, sunny);
    // 云底中间平，边上收上去；一刀切平的话，头顶的云会露出笔直的硬边。
    var foot = 0.12 * (1. - cover) * (1. - day.cloud.w);
    if layered_sky() {
        top = weather_top(mix(0.12, 1., smoothstep(0.05, 0.75, cover) * (0.55 + 0.45 * cover)) * mix(1., 0.85, sunny), slab);
        // 高耸的云底更平。
        foot *= mix(1.3, 0.7, sky_weather.y);
    }
    let shape = sqrt(cover) * smoothstep(foot, foot + mix(0.05, 0.13, sunny), h) * (1. - smoothstep(top * 0.35, top, h));
    if shape <= 0.02 { return 0.; }
    // 又低又长的云由扁平的大块叠成，不是一个个圆球。
    var body = 0.;
    if slab < 1. { body = deep_grain(GRAIN_HEAP, p, 210.).r * (1. - slab); }
    if slab > 0. { body += deep_grain(GRAIN_VEIL, p, 120.).r * slab; }
    let solid = body - (1. - shape) * 0.9;
    if solid <= 0. { return 0.; }
    // 小团只会往里啃。啃得最狠也还是实心，或者先啃的一层已经啃光，剩下的就不用取。
    let hunger = mix(0.8, 1., clamp(h * 2., 0., 1.));
    var small = mix(mix(0.38, 0.16, day.cloud.w), 0.15, sunny) * hunger;
    var bite = mix(0.46, 0.34, day.cloud.w) * hunger;
    if layered_sky() {
        // 高耸的云顶啃得更碎，像菜花。
        let crisp = 1. + 0.4 * smoothstep(0.55, 1., sky_weather.y) * clamp(h * 2., 0., 1.);
        small *= crisp;
        bite *= crisp;
    }
    if styled_clouds() { small *= cloud_grains.shape.w; bite *= cloud_grains.shape.w; }
    let firm = 1. / mix(mix(11., 6., day.cloud.w), 7., sunny);
    if solid - bite - small >= firm { return 1.; }
    let left = solid - (1. - deep_grain(GRAIN_PUFF, p, mix(88., 60., slab)).g) * bite;
    if left <= 0. { return 0.; }
    let blur = mix(smoothstep(12., 30., stride), 1., sunny);
    var curl = 0.5;
    if blur < 1. { curl = mix(deep_grain(GRAIN_CURL, p, 43.).g, 0.5, blur); }
    // 晴天离大团远的零星碎片只剩几格噪声，看得出方块和横纹，让它淡成一缕。
    let shred = mix(smoothstep(mix(0.42, 0.36, sunny), 0.85, cover), 1., day.cloud.w);
    return clamp((left - (1. - curl) * small) / firm, 0., 1.) * shred;
}

fn mass_density(world: vec3<f32>, cover: f32, stride: f32) -> f32 {
    let p = world - vec3(0., cloud_lift(), 0.);
    let lump = heap(p, cover, stride);
    let grey = day.cloud.w;
    if grey <= 0. { return lump; }
    // 阴天在团块之间铺一层厚薄不匀的幕，薄的地方透亮。
    let h = (p.y - CLOUD_LOW) / (CLOUD_HIGH - CLOUD_LOW);
    let veil = smoothstep(0., 0.15, h) * (1. - smoothstep(0.25, 0.6, h)) * mix(0.10, 0.9, cover) * 0.38 * grey;
    // 幕最厚也盖不过团块时不用取。
    if veil <= lump { return lump; }
    return max(lump, veil * deep_grain(GRAIN_VEIL, p, 260.).r);
}

// 朝日月数云时每一步取在这一步的几成处。
var<private> sun_part: f32 = 0.5;

// 从 `at` 朝日月穿过多少云。低太阳时光斜着走很远，每一步都重看那里有没有云。
// 云图步数少的档位每步迈得更大，看到的距离和最高档一样远，不然阴天的云会变亮。
fn mass_depth_to_sun(at: vec3<f32>, steps: i32) -> f32 {
    var sum = 0.;
    var far = 0.;
    var stride = 14.;
    let ceiling = MASS_TOP + cloud_lift();
    let grow = select(2., CLOUD_SUN_GROW, steps == CLOUD_SUN_STEPS);
    for (var k = 0; k < steps; k++) {
        let p = at + g.sun.xyz * (far + stride * sun_part);
        if p.y > ceiling { break; }
        sum += mass_density(p, mass_cover(p.xz), stride) * stride;
        far += stride;
        stride *= grow;
    }
    return sum * CLOUD_THICK;
}

// 镜头在云底以下多少格起，按“看得见云的侧面和顶面”来画；再低就是站在地上的画法。
const CLOUD_RISE = 100.;

// 镜头升到云里或云上了吗，0..1。从地面飞上来时平滑过渡。
fn aloft(y: f32) -> f32 { return smoothstep(CLOUD_LOW - CLOUD_RISE, CLOUD_LOW, y); }

// 视线穿过云层的那一段：从多远到多远。云里和云上看得更远，云海才铺得到天边。
fn cloud_span(at: vec3<f32>, dir: vec3<f32>) -> vec2<f32> {
    let rise = select(-1., 1., dir.y >= 0.) * max(abs(dir.y), 1e-4);
    let y = at.y - cloud_lift();
    let a = (CLOUD_LOW - y) / rise;
    let b = (MASS_TOP - y) / rise;
    let near = max(min(a, b), 0.);
    if styled_clouds() { return vec2(near, style_span(near, max(a, b), cloud_reach(at.y))); }
    return vec2(near, min(max(a, b), near + cloud_reach(at.y)));
}

fn cloud_reach(y: f32) -> f32 { return mix(1100., 5000., cloud_aloft(y)); }

// rgb 是已乘覆盖率的线性亮度，a 是覆盖率。
fn lit_clouds(at: vec3<f32>, dir: vec3<f32>, steps: i32, sun_steps: i32, jitter: f32) -> vec4<f32> {
    cloud_pace = vec2(0.);
    let over = cloud_aloft(at.y);
    if over <= 0. && abs(dir.y) < select(0.004, 0.0001, styled_clouds()) { return vec4(0.); }
    let c = dot(dir, g.sun.xyz);
    let above = sky_on(vec3(0., 1., 0.));
    let high = upper_clouds(at, dir, c, above, steps, jitter);
    if layered_sky() { weather_restart(); }
    let span = cloud_span(at, dir);
    let near = span.x;
    let far = span.y;
    if far <= near || (near > 16000. && !styled_clouds()) { return high; }
    let sunny = clear_day();
    let base = CLOUD_LOW + cloud_lift();
    let sun_depth = mix(1., 0.84, sunny);
    let below = (sky_on(vec3(0., -1., 0.)) * 0.7 + above * 0.3) * mix(vec3(1.), 0.66 * mix(overcast_tint(), overcast_tint() * overcast_tint(), 0.8), day.cloud.w);
    // 阴天只有太阳附近的云透亮，离得远的沉下去。太阳低时光从侧面钻进云底，亮的一片更宽，
    // 贴近地平线时整片天都透亮。
    let wide = under_clouds();
    // 傍晚前的阴天明暗差得最多：天光弱下去，日光还没低到能从云底下照遍整片天。
    let eve = 4. * wide * (1. - wide);
    let sun = cloud_sun() * mix(1., 0.20 * (1. - wide) * (1. - wide) + 0.82 * wide * wide * wide + (mix(3.6, 5.2, wide) + 1.5 * eve) * pow(smoothstep(0.4 - 0.4 * wide + 0.3 * eve, 1., c), 2.6), day.cloud.w);
    // 朝下的云腹也能收到四周的天光和地面的反光，晴日把这份光抹匀一些。
    let fill = mix(below, below * 0.55 + above * 0.48 + sun * 0.08, sunny);
    let dusky = 1. - 0.6 * eve * day.cloud.w * (1. - smoothstep(0.5, 1., c));
    // 从云里往外看时，近处走得密、远处走得疏。
    let bend = over * exp(-near / 400.);
    let reach = cloud_reach(at.y);
    var light = vec3(0.);
    var clear = 1.;
    var nearness = 0.;
    var kept = 0.;
    // 朝太阳数云最费。阴天的云又厚又匀，隔一小段才数一次：两次之间的几步先记在 `owed`，
    // 数到下一次时按前后两次的平均算。`due` 是上次之后画面上又添了多少云，添够了就该再数。
    // 晴天的云边缘分明，每步都数；太阳低时、朝着太阳看时明暗变得快，数得密些。
    let ease = day.cloud.w * (1. - 0.6 * wide) * (1. - 0.6 * smoothstep(0.5, 0.95, c));
    var glow = 0.;
    var owed = vec3(0.);
    var due = 1.;
    var counted = 0.;
    for (var k = 0; k < steps; k++) {
        let part = (f32(k) + jitter) / f32(steps);
        let along = (far - near) * mix(part, part * part, bend);
        let stride = (far - near) / f32(steps) * mix(1., 2. * part, bend);
        let away = near + along;
        let p = at + dir * away;
        if layered_sky() { weather_along(at, dir, away); }
        let amount = mass_cover(p.xz);
        // 走到头时渐渐变薄，不会齐齐切断。
        let d = mass_density(p, amount, stride) * (1. - over * smoothstep(0.6, 1., along / reach));
        // 隔着空档的是另一团云，要重新数。
        if d <= 0. { due = 1.; continue; }
        let h = clamp((p.y - base) / (CLOUD_HIGH - CLOUD_LOW), 0., 1.);
        // 阴天厚的地方透不下多少日光，云腹沉成蓝灰，只有薄处亮。
        let lit = sun * mix(1., 1. - (0.75 - 0.35 * wide * wide) * smoothstep(0.15, 0.75, amount), day.cloud.w);
        let through = exp(-d * stride * CLOUD_THICK);
        let haze = mix(1., exp(-along / 7000.), over);
        let weight = clear * (1. - through) * haze;
        if cloud_grains.sparks[0].w > 0. {
            light += spark_cloud(p) * weight;
        }
        due += weight;
        if due > ease * 0.05 || along - counted > ease * 40. {
            let last = glow;
            glow = cloud_glow(mass_depth_to_sun(p, sun_steps) * sun_depth, c);
            light += owed * (last + glow) * 0.5 + weight * lit * glow;
            owed = vec3(0.);
            due = 0.;
            counted = along;
        } else { owed += weight * lit; }
        light += weight * mix(fill, above, h) * mix(0.85, mix(0.45, 0.72, sunny), d * (1. - h)) * dusky;
        kept += weight;
        nearness += clear * (1. - through) / max(away, 1.);
        clear *= through;
        if clear < 0.01 { clear = 0.; break; }
    }
    light += owed * glow;
    let cover = mix(1. - clear, kept, over);
    // 远处的云融进地平线的霭里。
    var seen = exp(-near / mix(7000., 5100., sunny)) * mix(smoothstep(0.004, mix(0.035, 0.056, sunny), abs(dir.y)), 1. - smoothstep(9000., 16000., near), over);
    if styled_clouds() { seen = style_fade(near); }
    let low = vec4(light, cover) * seen;
    // 往下看时高处的薄云挡在前面。
    if dir.y < 0. {
        cloud_pace += nearness * seen * (1. - high.a);
        return high + low * (1. - high.a);
    }
    cloud_pace = nearness * seen + cloud_pace * (1. - low.a);
    return low + high * (1. - low.a);
}

struct CloudSheet {
    @location(0) color: vec4<f32>,
    @location(1) pace: vec2<f32>, // 见 cloud_pace，运动信息通道读它
}

// 云图的这一格会不会被取用：在地上只有天空和融进天空的远处才取，见 `into_sky`。
// 一格会被周围 6×6 个像素取到。
// `middle` 是这一格中心在画面上的位置，0..1。云图的边长是画面的一半向上取整，宽高是单数时
// 一格不正好盖两个像素，不能拿格子编号去乘。
fn clouds_wanted(middle: vec2<f32>, dir: vec3<f32>) -> bool {
    // 站在云底以下往下看，没有云。
    if g.eye_time.y < CLOUD_LOW + cloud_lift() && dir.y < -0.004 { return false; }
    // 镜头升高以后云会挡在地面前面，每一格都用得上，见 air_clouds.wgsl 的 cloud_between。
    if cloud_aloft(g.eye_time.y) > 0. { return true; }
    let size = vec2<f32>(textureDimensions(depth_map));
    // 雾的起点按直线距离算，深度按沿视线方向算，换算后再近一点，宁可多画。
    let ahead = 0.95 * g.range.x / length(lens.corner.xyz + lens.right.xyz * middle.x + lens.down.xyz * middle.y);
    let near = lens.planes.x;
    let far = lens.planes.y;
    let depth = min((far - near * far / max(ahead, near)) / (far - near), 1.);
    for (var k = 0; k < 9; k++) {
        let at = middle + (vec2(f32(k % 3), f32(k / 3)) - 1.) * 2. / size;
        if any(textureGatherCompare(depth_map, shadow_cmp, at, depth) > vec4(0.)) { return true; }
    }
    return false;
}

@fragment fn lit_clouds_fs(s: Sky) -> CloudSheet {
    let far = g.inv_eye_proj * vec4(s.ndc, 1., 1.);
    let dir = normalize(far.xyz / far.w);
    if !clouds_wanted(s.ndc * vec2(0.5, -0.5) + 0.5, dir) { return CloudSheet(vec4(0.), vec2(0.)); }
    let cell = vec2<i32>(s.clip.xy) & vec2(1);
    // 两个附件保留同一种颜色。先测可见性，遮挡物后面不残留旧的速度。
    if i32(cloud_grains.sampling.w) == 1 + (cell.x ^ cell.y) { discard; }
    // 画面逐帧累积时，每帧再错开一点，几十帧合起来等于密得多的步子，近处的厚云才没有一道道细纹。
    // 步数少的档位一错就是一大截，站着不动也看得见云在跳，所以不错，见 CLOUD_DRIFT。
    let nudge = select(0.5, fract(f32(g.origin.w) * 0.618034), g.origin.w != 0 && CLOUD_DRIFT > 0.);
    // 晴昼错开相邻射线的相位，避免固定的两格一组出现在薄云边缘。
    let sunny = clear_day();
    let quad = f32(cell.x) * 0.5 + f32(cell.y) * 0.25 + 0.25 * nudge;
    let seed = fract(52.9829189 * fract(dot(floor(s.clip.xy), vec2(0.06711056, 0.00583715))));
    let jitter = mix(quad, 0.2 + 0.6 * fract(seed + 0.25 * nudge), sunny);
    sun_part = 0.5 + mix(0.7, 0.20, sunny) * (fract(jitter * 2.618 + nudge * 5.236) - 0.5) * select(0., 1., g.origin.w != 0);
    let color = lit_clouds(g.eye_time.xyz, dir, CLOUD_STEPS, CLOUD_SUN_STEPS, jitter);
    return CloudSheet(color, cloud_pace);
}

fn reflected_clouds(at: vec3<f32>, dir: vec3<f32>, back: vec3<f32>) -> vec3<f32> {
    if !on(FX_CLOUDS) { return back; }
    let s = lit_clouds(at, dir, 10, 2, 0.5);
    return back * (1. - s.a) + s.rgb;
}
