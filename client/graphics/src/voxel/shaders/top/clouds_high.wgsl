// 最高档高处的云：薄薄的鳞片云和丝状云，各当一张纸；还有各层云受光的公式和颜色。
// 低云和公用的函数在 clouds.wgsl。

// 晴朗的傍晚照到云上的暖金色，亮度约为 1。
const CLOUD_GOLD = vec3(1.84, 0.82, 0.24);

fn cloud_sun() -> vec3<f32> {
    // 雨天高太阳时，云洞里直接晒着的云边仍是暖白的，青灰的是云腹。
    let creamy = mix(vec3(1.), vec3(1.17, 1., 0.82), day.cloud.w * (1. - under_clouds()));
    let dimmed = (1. - 0.35 * day.cloud.w) * (1. - 0.75 * day.weather.x);
    if physical() {
        // 正午的云是白的：眼睛按日光校过白，只在太阳低时留下日光的颜色。
        let plain = vec3(dot(day.cloud.rgb, vec3(0.2126, 0.7152, 0.0722)));
        return through_grey(mix(day.cloud.rgb, plain * 1.3, 0.8 * clear_day())) * creamy * dimmed;
    }
    // 太阳低时云边烧成金色：色调曲线会冲淡很亮的颜色，再补浓一次。
    let low = (1. - smoothstep(0.12, 0.40, g.sun.y)) * smoothstep(0.6, 1., day.blush.g) * (1. - day.cloud.w);
    let pale = vec3(dot(day.cloud.rgb, vec3(0.2126, 0.7152, 0.0722)));
    // 天边已经发红时也往金色带一点，不然云是粉的。
    let warm = (1. - smoothstep(0.12, 0.40, g.sun.y)) * smoothstep(0., 0.05, g.sun.y) * day.sun_light.w;
    let rich = max(mix(pale, day.cloud.rgb, 1. + mix(0.55, 0.3, day.sun_light.w) * low), vec3(0.));
    // 只把日光拉浓，太阳高一点发柠檬黄，低一点又发粉；晴朗的傍晚一半换成固定的暖金色，整段时间都稳。
    let gold = mix(rich * mix(vec3(1.), vec3(1., 1.19, 0.48), warm), mix(rich, pale * CLOUD_GOLD, 0.5), low * day.sun_light.w);
    // 晴昼的受光云边接近白色，保留日光的亮度。
    let white = mix(gold, pale, 0.65 * clear_day());
    return through_grey(white) * creamy * (1. - 0.35 * day.cloud.w) * (1. - 0.75 * day.weather.x);
}

// 丝状云被揉弯多少格。
const HAIR_CURL = 300.;

// 高处的薄云离镜头太近时淡掉，穿过去的一刻不会闪一下。
fn sheet_near(height: f32, y: f32) -> f32 { return smoothstep(0., 80., abs(height - y)); }

// 高处的薄云。`above` 是天光。
fn high_clouds(at: vec3<f32>, dir: vec3<f32>, c: f32, above: vec3<f32>) -> vec4<f32> {
    // 薄云稍透些，云缝里的蓝天和低处的积云更容易分辨。
    let open = (1. - day.cloud.w) * mix(1., 0.90, clear_day());
    let steep = abs(dir.y);
    if steep < select(0.01, 0.0001, styled_clouds()) || open < 0.02 { return vec4(0.); }
    let sun = cloud_sun() * sheet_light();
    // 金色的傍晚薄一些，露出蓝天，积云才是主角。
    let veils = (day.weather.z - 0.5) * 0.36 - 0.07 * golden();
    // 丝状云：顺着风拉得很长，薄得透光。
    let up = max((1700. - at.y) / dir.y, 1.);
    if styled_clouds() && (up <= 1. || up >= cloud_grains.sampling.x) { return vec4(0.); }
    let w = at.xz + dir.xz * up;
    let bend = flat_grain(GRAIN_BEND, w, 0.55).r;
    // 高处的风一处一个方向：先把平面横着风向揉弯，丝才会打弯、分叉，不是一根根平行的直条。
    let r = w + vec2(-0.34, 0.94) * ((flat_grain(GRAIN_TWIST, w, 0.15).r - 0.5) * HAIR_CURL);
    let hair = cloud_grain(vec3(grain_at(GRAIN_HAIR, r) + vec2(0., bend * 0.5), 0.12));
    let thread = cloud_grain(vec3(grain_at(GRAIN_THREAD, r) + vec2(0., bend), 0.8));
    var wisp = smoothstep(0.38, 0.95, hair.r * 0.60 + thread.r * 0.32 + thread.g * 0.08 + veils * 0.6) * smoothstep(0.35, 0.65, bend);
    // 丝状云的浓淡也跟着天气分布。
    if layered_sky() && wisp > 0. { wisp *= mix(0.4, 1.3, weather_at(w).x * 0.5 + 0.5); }
    var far = exp(-up / 16000.) * smoothstep(0.01, 0.08, steep) * open * select(0., sheet_near(1700., at.y), up > 1.);
    if styled_clouds() { far = style_fade(up) * open * select(0., sheet_near(1700., at.y), up > 1.); }
    let thin = (1. - exp(-wisp * 0.8)) * far;
    var out = vec4((sun * cloud_glow(0.1, c) * 0.9 + above * 0.4) * thin, thin);
    cloud_pace = vec2(1., 3.) * thin / up;
    // 新云层打开时由有厚度的中云取代鳞片云。
    if layered_sky() { return out; }
    // 鳞片云：成片的小团，朝着日光的一侧亮。
    let mid = (950. - at.y) / dir.y;
    let q = at.xz + dir.xz * mid;
    let field = smoothstep(0.55, 0.70, flat_grain(GRAIN_FIELD, q, 0.4).r + veils);
    if field > 0. && mid > 0. {
        let here = scale_at(q, mid) * field;
        let toward = scale_at(q + g.sun.xz * 26., mid) * field;
        let cover = (1. - exp(-here * 2.2)) * exp(-mid / 11000.) * smoothstep(0.01, 0.07, steep) * open * sheet_near(950., at.y);
        let light = sun * cloud_glow(0.15 + toward * mix(1.7, 3., burning()), c) + above * 0.45;
        out = out * (1. - cover) + vec4(light, 1.) * cover;
        cloud_pace = mix(cloud_pace, vec2(1., 1.7) / mid, cover);
    }
    return out;
}

fn scale_at(q: vec2<f32>, away: f32) -> f32 {
    // 三层大小不同、各转一个角度的团叠起来，顺风的方向拉长。只轻轻扭一点，扭多了像指纹。
    let twist = flat_grain(GRAIN_TWIST, q, 0.9).rg - 0.5;
    let r = q + twist * 130.;
    let big = flat_grain(GRAIN_SCALE_BIG, r, 0.35).r;
    let body = flat_grain(GRAIN_SCALE_BODY, r, 0.2).r;
    let edge = flat_grain(GRAIN_SCALE_EDGE, r, 0.6).r;
    // 远处小团小于一个像素，抹成平均值，不闪。
    let fine = mix(edge, 0.5, smoothstep(2500., 7000., away + 1700. * clear_day()));
    return smoothstep(0.40, 0.78, big * 0.34 + body * 0.40 + fine * 0.26);
}

// 光偏离原方向多少；各向同性时为 1。
fn lobe(c: f32, forward: f32) -> f32 {
    let g2 = forward * forward;
    return (1. - g2) / pow(max(1. + g2 - 2. * forward * c, 1e-3), 1.5);
}

// 穿过 `depth` 光学厚度后还有多亮。每多散射一次，光更弱、更钝，也钻得更深。
fn cloud_glow(depth: f32, c: f32) -> f32 {
    var sum = 0.;
    var reach = 1.;
    var sharp = 1.;
    // 太阳低时光从侧面进来，要横穿整团云，散射几次也钻不透，背光那半边沉下去，云才有厚度。
    let side = (1. - smoothstep(0.10, 0.45, g.sun.y)) * (1. - day.cloud.w);
    let low = mix(0.33, 0.56, side);
    // 月光弱，眼睛分不出云里的深浅；照太阳的算法，云心会比夜空还黑，像贴上去的剪影。
    // 只散射一次的光只在薄薄的边上，加亮它就是给云描金边，云腹不变。
    var strength = 1. + 0.8 * side * day.sun_light.w;
    let fade = mix(low, 0.18, day.moon_light.w * (1. - day.cloud.w));
    if styled_clouds() { return style_glow(depth, c, strength, fade); }
    for (var k = 0; k < 4; k++) {
        // 向前的一瓣给出对着太阳的亮边，向后的一瓣让背着太阳的云不发黑。
        let phase = mix(lobe(c, -0.35 * sharp), min(lobe(c, 0.82 * sharp), 9.), 0.55);
        sum += strength * phase * exp(-depth * reach);
        strength = pow(0.6, f32(k + 1));
        reach *= fade;
        sharp *= 0.5;
    }
    return sum * 0.36;
}

// 厚云透下来的光偏什么颜色：白天青灰，太阳低时像隔着一层奶油。与 mw-scene 的 tint.rs 同一条公式。
fn overcast_tint() -> vec3<f32> {
    return mix(vec3(1.01, 1.02, 0.76), vec3(0.71, 1.02, 1.27), smoothstep(0.36, 0.64, g.sun.y));
}

// 厚云把日光的颜色搅匀，只留一点原来的。
fn through_grey(light: vec3<f32>) -> vec3<f32> {
    let grey = dot(light, vec3(0.2126, 0.7152, 0.0722)) * overcast_tint();
    return mix(light, grey, 0.85 * day.cloud.w);
}
