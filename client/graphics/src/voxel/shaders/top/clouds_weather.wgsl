// 新云层的开关和天气分布。开关只在最高档打开；关着时别的文件不进这些分支，也不多取贴图。
fn layered_sky() -> bool { return day.air.y > 0.5 || styled_clouds(); }

// 当前这一处的天气：x 云量偏移 -1..1；y 类型，0 层状扁平，0.5 普通积云，1 高耸。
var<private> sky_weather: vec2<f32> = vec2(0., 0.5);

// 几公里一变的两层噪声，拉开对比。雷雨时往高耸推。
fn weather_at(p: vec2<f32>) -> vec2<f32> {
    let amount = smoothstep(0.36, 0.66, flat_grain(GRAIN_WEATHER_AMOUNT, p, 0.15).r) * 2. - 1.;
    let kind = smoothstep(0.34, 0.68, flat_grain(GRAIN_WEATHER_KIND, p, 0.55).r);
    if styled_clouds() { return style_weather(amount, mix(kind, 1., 0.6 * day.weather.x)); }
    return vec2(amount, mix(kind, 1., 0.6 * day.weather.x));
}

fn weather_over(p: vec2<f32>) {
    if layered_sky() { sky_weather = weather_at(p); }
}

// 一条视线上天气每隔这么远取一次，中间按直线过渡，看不出分段。
const WEATHER_LEG = 300.;
var<private> weather_leg: i32;
var<private> weather_ends: vec4<f32>;

// 换一条视线。
fn weather_restart() { weather_leg = -2; }

fn weather_along(at: vec3<f32>, dir: vec3<f32>, away: f32) {
    let leg = i32(floor(away / WEATHER_LEG));
    if leg != weather_leg {
        var first = weather_ends.zw;
        if leg != weather_leg + 1 { first = weather_at(at.xz + dir.xz * (f32(leg) * WEATHER_LEG)); }
        weather_ends = vec4(first, weather_at(at.xz + dir.xz * (f32(leg + 1) * WEATHER_LEG)));
        weather_leg = leg;
    }
    sky_weather = mix(weather_ends.xy, weather_ends.zw, away / WEATHER_LEG - f32(leg));
}

// 当地的云顶高度系数：扁的地方压到三成五，高耸的地方再长一成五。当天已经又低又长时取更扁的。
fn weather_top(base: f32, slab: f32) -> f32 {
    let kind = mix(0.35, 1., smoothstep(0., 0.5, sky_weather.y)) * mix(1., 1.15, smoothstep(0.5, 1., sky_weather.y));
    if styled_clouds() { return min(base * cloud_grains.shape.z * min(mix(1., 0.24, slab), min(kind, 1.)) * max(kind, 1.), 1.); }
    return min(base * min(mix(1., 0.24, slab), min(kind, 1.)) * max(kind, 1.), 1.);
}
