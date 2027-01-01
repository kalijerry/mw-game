// 最高档的受光：直射光、天光和灯光落在一个面上有多亮，不含材质。
fn albedo(shown: vec3<f32>) -> vec3<f32> { return pow(shown, vec3(2.2)); }

// 离灯一格处的亮度是贴着灯的 1 / (1 + LAMP_FALL)，再远按距离平方变暗。
const LAMP_FALL = 0.6;

// 灯光。方块光每格降一级，换算回离灯几格，再按距离平方变暗。
fn lamp_light(block: f32) -> vec3<f32> {
    let away = (1. - block) * 15.;
    let near = smoothstep(0., 0.2, block) / (1. + LAMP_FALL * away * away);
    if !on(FX_LAMP) { return vec3(0.9, 0.8, 0.65) * block * block * 0.5; }
    // 越远越红，近处偏黄。
    return vec3(0.72, 0.38, 0.155) * vec3(near, near * mix(0.75, 1., near), near * mix(0.5, 1., near));
}

// 太阳以外的光：天光、灯光和一点底光。
fn surrounding(n: vec3<f32>, lit: vec4<f32>, ao: f32) -> vec3<f32> {
    return (sky_on(n) * sky_reach(lit.x) + lamp_light(lit.y) + vec3(0.0011, 0.0014, 0.0020)) * ao;
}

// 几何贴图里存的发光换回亮度。
fn shining(stored: f32) -> f32 { return select(0., stored * stored * 64., on(FX_LAMP)); }

// 手里的光源比这里原有的灯光亮出的部分；背着它的面暗一些。
fn held_light(world: vec3<f32>, n: vec3<f32>, baked: f32) -> vec3<f32> {
    let held = held_level(world);
    if held <= baked { return vec3(0.); }
    let facing = 0.45 + 0.55 * max(dot(n, normalize(g.held.xyz - world)), 0.);
    return (lamp_light(held) - lamp_light(baked)) * facing;
}

// 晴朗白天露天处的遮蔽压到几成：顶点、接触和光追各压过一次，叠起来草根和墙脚就全黑了。
const AIRY_SHARE = 0.3;
fn airy(ao: f32, sky: f32) -> f32 {
    return mix(ao, 1., AIRY_SHARE * smoothstep(0.4, 0.9, sky) * blue_day());
}

// `lit` 是天光、方块光、发光、透光，`ao` 是遮蔽。
fn received(world: vec3<f32>, n: vec3<f32>, lit: vec4<f32>, ao: f32) -> vec3<f32> {
    var facing = max(dot(n, g.sun.xyz), 0.);
    if on(FX_LEAVES) { facing = mix(facing, 0.75, 0.5 * lit.w); }
    // 天光传不到的地方太阳也照不到，阴影图之外靠它挡住漏光。
    let sun = day.main_light.rgb * facing * smoothstep(0.35, 0.95, lit.x) * mix(1., ao, 0.35);
    var light = surrounding(n, lit, ao) + held_light(world, n, lit.y) * ao;
    if sun.r + sun.b > 1e-5 { light += sun * sunlit(shadow_place(world, n), world) * ground_shade(world); }
    return light;
}

// 只在有足够太阳和露天天光时修正晴天画面。
fn daylight_open(sky: f32) -> f32 {
    if sky <= 0.48 || g.sun.y <= 0.38 || day.haze.w <= 0.45 || day.cloud.w >= 0.55 { return 0.; }
    let sun = smoothstep(0.38, 0.68, g.sun.y) * smoothstep(0.45, 0.85, day.haze.w);
    let clears = 1. - smoothstep(0.05, 0.55, day.cloud.w);
    return sun * clears * smoothstep(0.48, 0.86, sky);
}

// 背光的深色墙面多托起几成：色调曲线把最暗的一段压得很低，泥土、树皮和深色石头在影子里会失掉本色。
const DEEP_LIFT = 0.8;

// 竖直糙面仍能看到上半球，也会收到地表散回来的暖光。
fn daylight_side(ambient: vec3<f32>, s: Skin, up: f32, facing: f32, sky: f32, open: f32) -> vec3<f32> {
    if open <= 0. || s.thin > 0. || abs(up) >= 0.65 || facing >= 0.22 || s.rough <= 0.40 || s.metal >= 1. { return ambient; }
    let wall = 1. - smoothstep(0.15, 0.65, abs(up));
    let back = 1. - smoothstep(-0.20, 0.22, facing);
    let matte = smoothstep(0.40, 0.74, s.rough) * (1. - s.metal);
    let amount = open * wall * back * matte;
    // 只补当前天空与间接光的缺额。后续仍乘接触遮蔽与顶点遮蔽。
    let diffuse = sky_on(vec3(0., 1., 0.)) * 0.48 * sky_reach(sky);
    let ground = day.main_light.rgb * EARTH * (0.36 * g.sun.y * sky_reach(sky));
    let expected = diffuse + ground;
    let lum = bright_of(expected);
    let missing = max(lum - bright_of(ambient), 0.);
    let filled = ambient + expected * (amount * missing / max(lum, 1e-4));
    return filled * (1. + DEEP_LIFT * amount * (1. - smoothstep(0.03, 0.22, bright_of(s.albedo))));
}

// 压低晴天草皮、草叶和树冠的过强绿色，按线性亮度保留贴图的明暗。
fn daylight_grass(s: Skin, turf: f32, kind: u32, up: f32, open: f32) -> vec3<f32> {
    let c = s.albedo;
    if open <= 0. { return c; }
    let lawn = max(turf, select(0., 1., kind == TURF)) * smoothstep(0.40, 0.85, up);
    let blade = smoothstep(0.05, 0.35, s.thin) * (1. - smoothstep(0.93, 0.99, s.rough));
    // 树冠的叶子透光，绿得最艳，多收一些。
    let crown = smoothstep(0.05, 0.35, s.thin) * smoothstep(0.93, 0.99, s.rough);
    let cover = max(max(lawn * 0.27, blade * 0.18), crown * 0.42);
    if cover <= 0. { return c; }
    let green = smoothstep(0.12, 0.55, 1. - max(c.r, c.b) / max(c.g, 1e-4));
    return mix(c, vec3(bright_of(c)), open * green * cover);
}
