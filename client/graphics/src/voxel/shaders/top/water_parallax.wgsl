// 低视角波峰求交。原波形图的 z 存以图宽为单位的高度，与 xy 坡度同相。
// 峰形为分段二次曲线，其解析导数也用于法线。斜率增益在两端封顶。
fn crest_height(h: f32, sharp: f32) -> f32 {
    let u = clamp(h * 1000., -1., 1.);
    return h + sharp * u * (h - 0.0005 * u);
}

fn wave_uv(p: vec2<f32>, k: i32) -> vec2<f32> {
    let f = wave_table.frames[k];
    return fract(vec2(f.x * p.x + f.y * p.y, f.x * p.y - f.y * p.x) * f.z + wave_table.starts[k].xy);
}

fn swell_height(p: vec2<f32>, power: vec2<f32>, band: WaveBand) -> f32 {
    let h0 = textureSampleLevel(wave_map, wave_sampler, wave_uv(p, 0), 0, band.levels.x).z;
    let h1 = textureSampleLevel(wave_map, wave_sampler, wave_uv(p, 1), 1, band.levels.y).z;
    return dot(power, vec2(crest_height(h0, band.sharp), crest_height(h1, band.sharp)));
}

// 每像素共用一次交点，离开近景、俯视或看不清波形时渐隐。
// 只改波形坐标，折射、深度和水岸轮廓仍锚在原面上。
fn crest_offset(p: vec2<f32>, v: vec3<f32>, far: f32, width: f32, calm: vec4<f32>, band: WaveBand) -> vec2<f32> {
    if wave_table.flags.z == 0u { return vec2(0.); }
    let fade = (1. - smoothstep(0.22, 0.7, v.y)) * (1. - smoothstep(24., 64., far))
        * (1. - smoothstep(0.12, 0.5, width));
    let gain = calm.xy * (1. - band.moving);
    let bound = min(0.2, dot(gain, vec2(0.085, 0.024)));
    if fade <= 0. || bound < 0.001 { return vec2(0.); }
    let power = gain * vec2(wave_table.frames[0].w, wave_table.frames[1].w);
    // 接近地平线时限制水平位移，避免近平面上出现无限延伸的长条。
    let ray = v.xz * min(0.75, bound / max(v.y, 0.06));
    // 固定分四段，遇到第一个交点就停，镜头倾斜时不切换采样格。
    let step_size = 0.5;
    var last = bound - clamp(swell_height(p + ray, power, band), -bound, bound);
    for (var n = 1; n <= 4; n++) {
        let t = 1. - f32(n) * step_size;
        let height = swell_height(p + ray * t, power, band);
        let gap = t * bound - clamp(height, -bound, bound);
        if gap <= 0. {
            let hit = t - step_size * gap / max(last - gap, 1e-6);
            return ray * clamp(hit, -1., 1.) * fade;
        }
        last = gap;
    }
    return vec2(0.);
}
