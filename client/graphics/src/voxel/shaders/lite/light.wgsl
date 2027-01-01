// 轻量画法的受光、雾和颜色分级：一遍画完，不写几何贴图。
// 顶点算好天光、灯光和没被挡住的阳光，片元只查影子、合色、融雾。
// 影子由 shadow.wgsl 的 sunlit 给出，天空由 sky.wgsl 的 sky_glow 给出。

// 正在着色的这一点见得到多少天、在画面哪里。每个入口都先经过 sunlight_at。
var<private> lite_open: f32 = 1.;
var<private> lite_pixel: vec2<f32>;

// 照到面上的太阳光，没有算阴影。`facing` 是面朝太阳的程度，`sky` 是这里的天光 0..1。
fn direct_sun(facing: f32, sky: f32) -> vec3<f32> {
    // 太阳贴近地平线时逐渐收掉直射光，正好接上阴影图停用的角度。
    let height = smoothstep(0.05, 0.16, g.sun.y);
    let low = max(g.zenith.w, 1. - smoothstep(0.06, 0.36, g.sun.y));
    let colour = mix(vec3(0.74, 0.65, 0.51), vec3(1.25, 0.64, 0.20), low);
    return colour * facing * height * g.sun.w * sun_through() * smoothstep(0.35, 0.95, sky);
}

// 方块光 `block`（0..1）是什么颜色、多亮：近处偏黄，越远越红。
fn lamp_colour(block: f32) -> vec3<f32> {
    if !on(FX_LAMP) { return vec3(0.7, 0.60, 0.48) * block * block; }
    // 灯旁边亮，往外很快暗下去，屋里才有明暗。
    let b3 = block * block * block;
    let b = b3 * (0.35 + 0.65 * block * block);
    return vec3(1.75, 0.95, 0.40) * vec3(b, b * mix(1., block, 0.35), b * mix(1., block, 0.8));
}

// 天光与灯光。`side` 是面朝天空的程度，`block` 是方块光 0..1，`ao` 是遮蔽。
// 影子里只剩这部分，偏蓝，和暖色的阳光拉开。
fn ambient_light(side: f32, sky: f32, block: f32, ao: f32) -> vec3<f32> {
    let above = to_linear(mix(g.horizon.rgb, g.zenith.rgb, 0.6));
    let dusk = vec3(0.11, 0.075, 0.05);
    let day = mix(above * 0.6 + vec3(0.085, 0.083, 0.082), dusk, g.zenith.w * 0.55)
        + vec3(0.045, 0.042, 0.038) * g.shadow.w;
    // 晒亮的地面把一点暖光返到侧面和底面。
    let bounce = vec3(0.20, 0.165, 0.115) * (1. - side) * smoothstep(0.05, 0.4, g.sun.y) * sun_through();
    let night = vec3(0.028, 0.050, 0.112);
    let open = sky_reach(sky);
    let sky_light = ((day * side + bounce) * g.sun.w + night * side) * open;
    // 屋里和洞里墙角暗得干脆一些；露天的散光从四面来，草根和墙脚少压一点。灯光绕得过去，也少压。
    let shut = mix(ao * mix(ao, 1., 0.55), mix(ao, 1., 0.2), smoothstep(0.4, 0.9, sky));
    return (sky_light + vec3(0.006, 0.007, 0.010)) * shut + lamp_colour(block) * mix(shut, 1., 0.25);
}

// 水面碎光和漫反射共用同一点的影子。背光的水面也可能映出太阳。
fn sunlight_at(i: Out, reflects: bool) -> f32 {
    lite_open = i.sky;
    lite_pixel = i.clip.xy;
    if i.sun.r > 0. || (reflects && i.sky > 0.) { return sunlit(i.shadow, i.world); }
    return 0.;
}

fn shade(i: Out, tex: vec4<f32>) -> vec3<f32> {
    return lit_surface(i, tex, sunlight_at(i, false));
}

fn lit_surface(i: Out, tex: vec4<f32>, visibility: f32) -> vec3<f32> {
    var light = i.ambient + i.sun * visibility;
    let held = held_level(i.world);
    if held > 0. { light += lamp_colour(held); }
    // 岩浆、灯这类自己发光的方块比周围亮一截。
    let glow = select(1., 1.6, (i.flags & EMISSIVE) != 0u && on(FX_LAMP));
    return to_linear(tex.rgb) * light * glow;
}

// 颜色分级，在显示空间里做：暗部压一点、亮部抬一点，饱和不动。天空和地面都过这一步。
fn grade(c: vec3<f32>) -> vec3<f32> {
    let v = clamp(c, vec3(0.), vec3(1.));
    return mix(v, v * v * (3. - 2. * v), 0.10);
}

// 按距离融进天色。远处全部融掉；近处另有一层薄霭，清晨、傍晚和阴天更浓，洞里和屋里没有。
fn haze(c: vec3<f32>, to: vec3<f32>) -> vec3<f32> {
    let shown = grade(c);
    let d = length(to);
    let improved = on(FX_IMPROVED_FOG);
    let far = smoothstep(select(g.range.x, g.range.x * 0.72, improved), g.range.y, d);
    let heavy = 0.20 + 0.16 * g.zenith.w + 0.22 * g.shadow.w + select(0., 0.12, improved);
    let reach = d / max(g.range.y, 1e-3);
    let thin = heavy * (1. - exp(-2.6 * reach * reach)) * smoothstep(0.1, 0.7, lite_open);
    let amount = max(far, thin);
    if amount <= 0.002 { return shown; }
    let dir = to / max(d, 1e-3);
    // 往下看的雾取地平线的颜色，俯瞰时地面不会发黑。
    return mix(shown, sky_glow(normalize(vec3(dir.x, max(dir.y, 0.), dir.z) + vec3(0., 1e-4, 0.))), amount);
}

// 阴影图边缘淡出成全亮，不留一道线。
fn shadow_edge(s: vec3<f32>) -> f32 {
    // 沿光线方向也有尽头，超出的地方图里没有东西可比。
    return max(smoothstep(0.85, 1., max(abs(s.x - 0.5), abs(s.y - 0.5)) * 2.), smoothstep(0.95, 1., s.z));
}
