// 每穿过一格玻璃只染一次。中性透过率取亮度，饱和度不能给任意通道凭空加光。
fn lamp_glass(tex: vec4<f32>) -> vec3<f32> {
    // 采样已转换成线性颜色。留空的透明纹素直接通过，彩色薄膜随覆盖率增强。
    let linear = mix(vec3(1.), tex.rgb, min(1., tex.a * 3.));
    return clamp(mix(vec3(bright_of(linear)), linear, near.control.y), vec3(0.), vec3(1.));
}

// 两种不整比的慢波与每格独立相位。只改变绘制亮度，不触发阴影重绘。
fn flame_gain(cell: vec3<i32>) -> f32 {
    let phase = f32((cell.x * 17 + cell.y * 23 + cell.z * 37) & 255) * 0.11;
    let t = g.eye_time.w;
    return 1. + near.control.z * (0.085 * sin(8.1 * t + phase) + 0.045 * sin(17.3 * t - phase));
}

// 靠近烟花的云团才收光，沿用步进位置、密度和到眼睛的透过率。
fn spark_cloud(p: vec3<f32>) -> vec3<f32> {
    var light = vec3(0.);
    for (var i = 0; i < 4; i += 2) {
        let at = cloud_grains.sparks[i];
        if at.w == 0. { break; }
        let delta = p - at.xyz;
        let d2 = dot(delta, delta);
        if d2 < 4096. {
            let weight = (1. - smoothstep(576., 4096., d2)) / (1. + d2 * 0.023);
            light += cloud_grains.sparks[i + 1].rgb * weight;
        }
    }
    return light;
}

// 水和玻璃共用现成的六面深度。比较点偏向光源并沿几何法线抬高，波面法线只影响高光。
fn clear_lamp_highlights(to: vec3<f32>, face: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    if (u32(wet_lamps.control.x) & 4u) == 0u || !on(FX_LAMP) || !on(FX_SHADOW) { return vec3(0.); }
    var light = vec3(0.);
    let v = -to / max(length(to), 1e-4);
    for (var k = 0; k < LAMP_COUNT; k++) {
        let lamp = wet_lamps.lamps[k];
        if lamp.color.w <= 0. { continue; }
        let center = lamp.at.xyz - g.eye_time.xyz - to;
        let d2 = dot(center, center);
        let reach = lamp.at.w + 1.;
        if d2 >= reach * reach || d2 < 0.01 || dot(face, center) <= 0. { continue; }
        let d = sqrt(d2);
        let dir = center / d;
        let apart = face * 0.035 - center;
        let layer = lamp_face(apart);
        let c = wet_lamps.faces[layer] * vec4(apart * (1. - 0.025 / d), 1.);
        let p = c.xyz / c.w;
        let uv = p.xy * vec2(0.5, -0.5) + 0.5;
        let seen = textureSampleCompareLevel(wet_maps, shadow_cmp, uv, k * 6 + i32(layer), p.z);
        var gain = lamp_bright(lamp, d) * seen;
        if (u32(wet_lamps.control.x) & 2u) != 0u && any(lamp.side.xyz != vec3(0.)) {
            gain *= smoothstep(0., 0.45, -dot(dir, lamp.side.xyz));
        }
        let reflected = max(0., dot(reflect(-dir, n), v));
        let sheen = 0.065 * max(dot(n, dir), 0.) + 0.45 * pow(reflected, 32.);
        light += lamp.color.rgb * (gain * sheen);
    }
    return light;
}
