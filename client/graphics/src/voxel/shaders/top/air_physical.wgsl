// 物理大气下的雾。到处都有的那层是分子和尘，按通道挡光；贴地的雾和霾是水滴，灰色。
// 常量与 panorama_physical.wgsl 相同。阴天按 day.cloud.w 过渡回 air.wgsl 原来的算法。
const AIR_RAYLEIGH = vec3(5.802e-3, 13.558e-3, 33.1e-3);
const AIR_DUST = vec3(12.5e-3, 29e-3, 41e-3);
const AIR_DUST_ALBEDO = vec3(0.97, 0.75, 0.68);
const AIR_LOBES = vec2(0.76, 0.30);
const AIR_NARROW = 0.6;
const DROP_PEAK = 1.2; // 雾滴朝着光最多有照着它的光的几倍亮。
const AIR_SKY = 0.6; // 晴朗的白天，远处的空气有几成是背后天空的颜色。
const MOON_BEAM = 0.3; // 月光照到雾里只留这么多，夜里天边不泛白。

fn dust_lobe(c: f32, g: f32) -> f32 {
    return (1. - g * g) / (12.5663706 * pow(max(1. + g * g - 2. * g * c, 1e-4), 1.5));
}

fn dust_phase(c: f32) -> f32 {
    return AIR_NARROW * dust_lobe(c, AIR_LOBES.x) + (1. - AIR_NARROW) * dust_lobe(c, AIR_LOBES.y);
}

fn air_beta() -> vec3<f32> { return AIR_RAYLEIGH + AIR_DUST / AIR_DUST_ALBEDO * day.air.z; }
fn air_luma(c: vec3<f32>) -> f32 { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

// 到处都有的那层每格按通道挡掉多少；亮度平均仍是 `even`。阴天是灰的。
fn even_loss(even: f32) -> vec3<f32> {
    let beta = air_beta();
    return even * mix(beta / air_luma(beta), vec3(1.), day.cloud.w);
}

// 两层贴地的雾和霾在这条视线上平均每格按通道挡掉多少：雾是水滴，灰的；尘多的日子霾就是尘，挡蓝光多。
fn layers_loss(ray: Ray, low: f32) -> vec3<f32> {
    let rise = ray.dir.y * ray.reach;
    let dusty = mix(vec3(1.), AIR_DUST / air_luma(AIR_DUST), day.haze.z * (1. - day.cloud.w));
    return day.mist.y * layer_share(low, rise, day.mist.w) + day.haze.x * layer_share(low, rise, day.haze.y) * dusty;
}

// 同上，不分通道。
fn layers_along(ray: Ray, low: f32) -> f32 {
    let rise = ray.dir.y * ray.reach;
    return day.mist.y * layer_share(low, rise, day.mist.w) + day.haze.x * layer_share(low, rise, day.haze.y);
}

fn air_clear_rgb(ray: Ray, low: f32) -> vec3<f32> {
    return exp(-(even_loss(ray.even) + layers_loss(ray, low) * ray.thin) * ray.reach);
}

// 挡掉的光里空气那层占几成，其余是雾滴。
fn gas_part(ray: Ray, low: f32) -> vec3<f32> {
    let held = even_loss(ray.even);
    return held / max(held + layers_loss(ray, low) * ray.thin, vec3(1e-9));
}

// 四面照来的光把这团空气照得多亮；融进天空时过渡到地平线的天色。
fn air_around(dir: vec3<f32>, sky: f32, open: f32, share: vec3<f32>) -> vec3<f32> {
    let drops = sky_on(vec3(0., 1., 0.)) * 0.65 + sky_on(vec3(0., -1., 0.)) * 0.35;
    let y = select(0.03, dir.y, dir.y < -0.03 && aloft(g.eye_time.y) > 0.);
    let ahead = sky_behind(vec3(dir.x, y, dir.z));
    // 白天远处的空气大半映着它背后的天，山一层比一层淡、一层比一层蓝，不会糊成一片灰褐。
    let gas = mix(day.air_many.rgb, ahead, AIR_SKY * blue_day());
    return mix(mix(drops, gas, share), ahead, open) * sky;
}

// `old` 是 air_glow 的结果，阴天用它。亮度单位是白面。
fn scatter_glow(old: AirGlow, dir: vec3<f32>, sky: f32, open: f32, share: vec3<f32>) -> AirGlow {
    let c = dot(dir, g.sun.xyz);
    let gas = AIR_RAYLEIGH * (3. / 50.2654825 * (1. + c * c)) + AIR_DUST * (day.air.z * dust_phase(c));
    let drops = vec3(min(dust_phase(c), DROP_PEAK / 3.14159265));
    var beam = day.main_light.rgb * (3.14159265 * mix(MOON_BEAM, 1., day.haze.w)) * mix(drops, gas / air_beta(), share);
    beam = soft_glow(beam);
    let around = air_around(dir, sky, open, share);
    let w = day.cloud.w;
    return AirGlow(mix(around, old.around, w), mix(around, old.shaded, w), mix(beam, old.beam, w));
}

// 盖到画面上的雾：rgb 是加上的颜色，a 是背后的东西剩几成。
// 混合只有一个剩余比例，装不下三个通道：这里取亮度平均，差额按“背后大约和四周那项一样亮”折进颜色里，是近似。
fn physical_cover(ray: Ray, low: f32, glow: vec3<f32>) -> vec4<f32> {
    let clear = air_clear_rgb(ray, low);
    let left = air_luma(clear);
    let behind = air_around(ray.dir, 1., ray.open, gas_part(ray, low));
    return vec4(max(glow * (1. - clear) + behind * (clear - left), vec3(0.)), left);
}

// 清晨近处那层薄雾只在原来的画法里有。
fn near_veil(here: f32, depth: f32) -> f32 {
    if physical() { return 0.; }
    let dewy = smoothstep(0., 0.005, day.haze.x) * (1. - day.cloud.w) * (1. - max(burning(), golden()));
    return select(NEAR_MIST.x, 0., depth >= 1.) * dewy * (1. - exp(-here / NEAR_MIST.y));
}

// 傍晚尘霾对近处的压制只留给阴天。
fn near_dusk(dusk: f32) -> f32 {
    if physical() { return dusk * day.cloud.w; }
    return dusk;
}
