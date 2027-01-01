// 分层画法的顶点受光：直射光、灯光颜色、天光。轻量画法用 lite/light.wgsl 里自己的一套。

// 照到面上的太阳光，没有算阴影。`facing` 是面朝太阳的程度，`sky` 是这里的天光 0..1。
fn direct_sun(facing: f32, sky: f32) -> vec3<f32> {
    // 太阳贴近地平线时逐渐收掉直射光，正好接上阴影图停用的角度。
    let height = smoothstep(0.05, 0.16, g.sun.y);
    let sun_colour = mix(vec3(1.54, 1.47, 1.30), vec3(2.7, 1.2, 0.48), g.zenith.w);
    return sun_colour * facing * height * g.sun.w * sun_through() * smoothstep(0.35, 0.95, sky);
}

// 方块光 `block`（0..1）是什么颜色、多亮。
fn lamp_colour(block: f32) -> vec3<f32> {
    if on(FX_LAMP) {
        // 离灯越远越红，近处偏黄白。
        let b2 = block * block;
        return vec3(1.55, 0.95, 0.42) * vec3(b2, b2 * mix(1., block, 0.65), b2 * block);
    }
    return vec3(1.0, 0.86, 0.68) * block * block;
}

// 天光与灯光。`side` 是面朝天空的程度，`block` 是方块光 0..1，`ao` 是遮蔽。
fn ambient_light(side: f32, sky: f32, block: f32, ao: f32) -> vec3<f32> {
    let sky_colour = mix(mix(g.horizon.rgb, g.zenith.rgb, 0.45), vec3(0.62, 0.48, 0.66), g.zenith.w * 0.6);
    let day_sky = to_linear(sky_colour) * 1.35 + vec3(0.23, 0.25, 0.28) * g.sun.w
        // 阴天没有直射光，散射光补上一些，地面发灰而不是发黑。
        + vec3(0.24, 0.26, 0.29) * g.shadow.w;
    let night = vec3(0.042, 0.058, 0.105);
    let sky_light = (day_sky * g.sun.w + night) * sky_reach(sky) * side;
    return (sky_light + lamp_colour(block) + vec3(0.006, 0.007, 0.010)) * ao;
}
