// 局部聚光投进空气的光。只读主视图深度和已选出的灯，不写深度或世界光照。
// 射线相对灯心为 o + t * dir。先裁到灯的球形范围、可见表面和锥尖前方，
// 再解 dot(axis, o + t * dir)² >= cos² * |o + t * dir|²，避免窄束落在两次取样之间。
fn beam_span(lamp: LocalLamp, o: vec3<f32>, dir: vec3<f32>, reach: f32) -> vec2<f32> {
    let offset = dot(o, dir);
    let d2 = dot(o, o);
    let span = offset * offset - d2 + lamp.at.w * lamp.at.w;
    if span <= 0. { return vec2(0.); }
    let radius = sqrt(span);
    var start = max(0.1, -offset - radius);
    var end = min(reach, -offset + radius);
    let along = dot(dir, lamp.axis.xyz);
    let tip = dot(o, lamp.axis.xyz);
    if along > 0. { start = max(start, -tip / along); }
    else if along < 0. { end = min(end, -tip / along); }
    else if tip < 0. { return vec2(0.); }
    if end <= start { return vec2(0.); }

    let cos2 = lamp.axis.w * lamp.axis.w;
    let a = along * along - cos2;
    let b = along * tip - cos2 * offset;
    let c = tip * tip - cos2 * d2;
    let disc = b * b - a * c;
    if abs(a) < 1e-6 {
        if b > 0. { start = max(start, -0.5 * c / b); }
        else if b < 0. { end = min(end, -0.5 * c / b); }
        else if c < 0. { return vec2(0.); }
    } else if disc <= 0. {
        if a < 0. { return vec2(0.); }
    } else {
        let root = sqrt(disc);
        if a < 0. {
            start = max(start, (-b + root) / a);
            end = min(end, (-b - root) / a);
        } else if along > 0. {
            start = max(start, (-b + root) / a);
        } else {
            end = min(end, (-b - root) / a);
        }
    }
    return vec2(start, end);
}

fn beam_hit(cell: vec3<i32>, o: vec3<f32>, start: vec3<f32>, require_ready: bool) -> Met {
    let aim = -o - start;
    let d = length(aim);
    return walk_grid_checked(start, aim / max(d, 1e-5), 0., d, cell, require_ready);
}

// x 管近半段，y 管远半段。任一条射线遇到网格缺口或走完步数，整段沿用原来的中点判断。
fn beam_visibility(lamp: LocalLamp, o: vec3<f32>, dir: vec3<f32>, span: vec2<f32>) -> vec2<bool> {
    let cell = vec3<i32>(floor(lamp.at.xyz));
    let centre = (span.x + span.y) * 0.5;
    if on(FX_SPLIT_BEAM) {
        var lit = vec2(true);
        for (var k = 0; k < 2; k++) {
            let t = (span[k] + centre) * 0.5;
            let hit = beam_hit(cell, o, t * dir, true);
            if hit.unsure || hit.end == MET_LIMIT { break; }
            lit[k] = hit.end == MET_NOTHING;
            if k == 1 { return lit; }
        }
    }
    let hit = beam_hit(cell, o, centre * dir, false);
    return vec2(hit.end == MET_NOTHING);
}

// 烟粒子是朝向眼睛的面片。直接求视线穿过烟团的位置，细小的烟团无需增加沿程取样数。
fn beam_smoke(lamp: LocalLamp, dir: vec3<f32>, span: vec2<f32>, lit: vec2<bool>) -> f32 {
    var haze = 0.;
    for (var k = 0; k < 8; k++) {
        let puff = near.smoke[k];
        if puff.w <= 0. { break; }
        let t = dot(dir, puff.xyz);
        if t < span.x || t > span.y { continue; }
        if !select(lit.x, lit.y, t >= (span.x + span.y) * 0.5) { continue; }
        let delta = puff.xyz - t * dir;
        let r = max(0., 1. - dot(delta, delta) / (puff.w * puff.w));
        if r <= 0. { continue; }
        let w = local_weight(lamp, g.eye_time.xyz + t * dir, vec3(0.), 1.);
        haze += w * r * r * puff.w;
    }
    return 0.065 * haze;
}

fn beam_density(y: f32) -> f32 {
    // 近处除了谷底的雾，雨滴和尘霾也会散射。限制浓雾增益以保留瞄准处的明暗。
    let fog = min(day.mist.x + layers_at(y), 0.012);
    return 0.00025 + 0.10 * fog + 0.0026 * day.cloud.w + 0.0009 * day.weather.x;
}

fn beam_glow(lamp: LocalLamp, dir: vec3<f32>, reach: f32) -> f32 {
    let o = g.eye_time.xyz - lamp.at.xyz;
    if dot(o, o) < 1e-8 {
        // 手持灯与眼睛重合，整条视线的锥角相同。直接积分 1 / (1 + LAMP_FALL * t²)，
        // 省去逐点取样。末端的柔和淡出折算到其半亮处，眼前一小截留空。
        let cosine = dot(dir, lamp.axis.xyz);
        if cosine <= lamp.axis.w { return 0.; }
        let end = min(reach, lamp.at.w * 0.88);
        if end <= 0.35 { return 0.; }
        let scale = sqrt(LAMP_FALL);
        let integral = (atan(end * scale) - atan(0.35 * scale)) / scale;
        let weight = smoothstep(lamp.axis.w, lamp.power.w, cosine);
        return integral * weight * beam_density(g.eye_time.y) +
            beam_smoke(lamp, dir, vec2(0.35, min(reach, lamp.at.w)), vec2(true));
    }

    let span = beam_span(lamp, o, dir, reach);
    if span.y <= span.x { return 0.; }
    let centre = (span.x + span.y) * 0.5;
    // 侧看时，镜头到光束的距离和灯到光束的距离不同。网格可用时再查一次侧向遮挡。
    var lit = vec2(true);
    if BEAM_TRACE > 0 && tracing.steps > 0. && tracing.lamps > 0. && on(FX_SHADOW) {
        lit = beam_visibility(lamp, o, dir, span);
        if !any(lit) { return 0.; }
    }
    let step = (span.y - span.x) / f32(BEAM_STEPS);
    var sum = 0.;
    for (var k = 0; k < BEAM_STEPS; k++) {
        if !select(lit.x, lit.y, 2 * k >= BEAM_STEPS) { continue; }
        let t = span.x + (f32(k) + 0.5) * step;
        sum += local_weight(lamp, g.eye_time.xyz + t * dir, vec3(0.), 1.);
    }
    let density = beam_density(g.eye_time.y + centre * dir.y);
    // 横看时视线只穿过很短一段光束，按夹角正弦的平方补亮，沿轴瞄准时保持原亮度。
    let cosine = dot(dir, lamp.axis.xyz);
    let side = 1. + 17. * (1. - cosine * cosine);
    let light = sum * step * density * side + beam_smoke(lamp, dir, span, lit);
    return light * (1. - smoothstep(48., 56., centre));
}

@fragment fn air_beams_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let depth = textureLoad(depth_map, vec2<i32>(at.xy), 0);
    let to = from_eye(at.xy / vec2<f32>(textureDimensions(depth_map)), depth);
    let reach = length(to);
    let dir = to / reach;
    var light = vec3(0.);
    var compression = 0.;
    for (var k = 0; k < 4; k++) {
        let id = near.beams[k];
        if id == 0u { break; }
        let lamp = near.moving[id - 1u];
        let beam = lamp.power.rgb * beam_glow(lamp, dir, reach);
        let limit = 0.11 - 0.05 * abs(dot(dir, lamp.axis.xyz));
        compression += max(beam.x, max(beam.y, beam.z)) / limit;
        light += beam;
    }
    // 多束交叠也不遮住目标。按最亮分量限幅，保持灯色。
    return vec4(light / (1. + compression), 1.);
}
