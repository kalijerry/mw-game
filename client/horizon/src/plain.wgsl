// 轻量画法下的远景：光色由渲染器给，受光、压亮、分级和水面与近处同一套公式，
// 见 mw-graphics 的 shaders/lite/。影子没有，山的背光面靠朝向分出来。

fn plain_tone(c: vec3<f32>) -> vec3<f32> {
    let v = sqrt(1.0 - exp(-c * 1.25));
    return mix(vec3<f32>(dot(v, vec3<f32>(0.30, 0.59, 0.11))), v, 1.16);
}

fn plain_grade(c: vec3<f32>) -> vec3<f32> {
    let grey = dot(c, vec3<f32>(0.30, 0.59, 0.11));
    let v = clamp(mix(vec3<f32>(grey), c, 1.08), vec3<f32>(0.0), vec3<f32>(1.0));
    return mix(v, v * v * (3.0 - 2.0 * v), 0.22);
}

fn shade_plain(hit: Ground) -> vec4<f32> {
    var c: vec3<f32>;
    if (hit.wet) {
        // 水色按最亮的一路归一，只留冷暖差别。
        let tint = textureLoad(colors, hit.cell, 0).rgb;
        let hue = mix(vec3<f32>(1.0), tint / max(max(tint.r, max(tint.g, tint.b)), 1e-3) * vec3<f32>(1.9, 1.25, 1.0), 0.35);
        let light = u.sky_up.rgb + u.main_light.rgb * max(u.sun.y, 0.0) * 0.6;
        let body = plain_tone(vec3<f32>(0.016, 0.085, 0.115) * hue * light);
        let down = clamp((u.eye.y - hit.at.y) / max(hit.distance, 1e-3), 0.0, 1.0);
        let back = mix(u.plain_low.rgb, u.plain_up.rgb, 1.0 - exp(-3.4 * down));
        c = mix(body, back, 0.03 + 0.92 * pow(1.0 - down, 4.5));
    } else {
        let sky = mix(u.sky_side.rgb, u.sky_up.rgb, clamp(hit.normal.y, 0.0, 1.0));
        let to = hit.albedo * (sky * hit.shade + u.main_light.rgb * max(dot(hit.normal, u.sun.xyz), 0.0));
        c = plain_tone(to);
    }
    var color = plain_grade(c);
    let reach = hit.distance / u.fog.y;
    let thin = u.plain_low.w * (1.0 - exp(-2.6 * reach * reach));
    let amount = veiled(hit, max(smoothstep(u.fog.x, u.fog.y, hit.distance), thin));
    if (u.fog.z > 1.5) {
        color = -log(1.0 - min(color * color, vec3<f32>(0.9975))) / 1.25;
    } else if (u.fog.z > 0.5) {
        color = pow(color, vec3<f32>(2.2));
    }
    return vec4<f32>(color, 1.0 - amount);
}
