// 每个水域的两组倍率，布局见 WaveFrame。风浪从长到短四个频段共用原有的波谱图。
struct WaterProfile {
    shape: vec4<f32>, // 波高、风速占比、浪尖、主波波长
    body: vec4<f32>,  // 涟漪、白沫、吸收、散射
}

fn channel_cell(c: vec2<i32>) -> f32 {
    let q = clamp(c, vec2(0), vec2(SEA_MAP - 1));
    let k = q.y * SEA_MAP + q.x;
    let word = planar.seas.rivers[k / 16][(k / 4) % 4];
    return unpack4x8unorm(word)[k % 4];
}

// 与水色图在相同列中心插值。静水按水道形状分，流动的支流随流速平滑转入河流参数。
fn river_at(place: vec3<f32>, flow: vec2<f32>) -> f32 {
    let p = place.xz / 16. - 0.5 - planar.seas.corner.xy;
    let c = vec2<i32>(floor(p));
    let f = fract(p);
    let still = mix(mix(channel_cell(c), channel_cell(c + vec2(1, 0)), f.x),
        mix(channel_cell(c + vec2(0, 1)), channel_cell(c + vec2(1, 1)), f.x), f.y);
    return mix(still, 1., smoothstep(0.03, 0.4, length(flow)));
}

fn profile_at(place: vec3<f32>, sea: f32, flow: vec2<f32>) -> WaterProfile {
    if wave_table.flags.y == 0u { return WaterProfile(vec4(1.), vec4(1.)); }
    let river = river_at(place, flow);
    let share = vec3(sea, (1. - sea) * (1. - river), (1. - sea) * river);
    let ocean = wave_table.profiles[0];
    let lake = wave_table.profiles[1];
    let stream = wave_table.profiles[2];
    let shape = share.x * vec4(1.2, 1., 1., 1.12) * ocean.shape
        + share.y * vec4(0.9, 0.8, 0.6, 0.93) * lake.shape
        + share.z * vec4(0.8, 0.6, 0.75, 0.76) * stream.shape;
    let body = share.x * ocean.body
        + share.y * vec4(0.9, 0.2, 0.78, 0.8) * lake.body
        + share.z * vec4(1.15, 1., 1.08, 1.25) * stream.body;
    return WaterProfile(shape, body);
}

// 调波长时在原有波段间移动能量，避免缩放世界坐标造成水域交界和渲染原点切换时跳相位。
fn wind_waves(ordinary: vec4<f32>, profile: WaterProfile, top: bool) -> vec4<f32> {
    if wave_table.flags.y == 0u || !top { return ordinary; }
    let p = profile.shape;
    let wind = mix(vec4(0.25, 0.35, 0.65, 0.8), vec4(1.), p.y);
    let long = p.w;
    let band = vec4(long, 0.5 + 0.5 * long, 0.5 + 0.5 / long, 1. / long);
    let fine = vec4(1., 1., profile.body.x, profile.body.x);
    return min(ordinary * wind * p.x * band * fine, vec4(3., 3., 4., 4.));
}

// 复用取坡度时读到的长波高度。远处滤掉无法分辨的碎沫，改用平均覆盖。
fn broken_crests(profile: WaterProfile, height: f32, width: f32, rush: f32, lean: vec2<f32>) -> f32 {
    let ridges = smoothstep(0.045, 0.115, height) * smoothstep(0.045, 0.18, length(lean));
    let flecks = mix(ridges, 0.016 * smoothstep(0.5, 1.5, profile.shape.x), smoothstep(0.25, 1.5, width));
    return min(0.8, profile.body.y * (rush + 0.62 * flecks));
}

// 反射、折射与水下积分共用同一对消光和散射系数，水色仍来自当地气候。
struct WaterMedium {
    extinct: vec3<f32>,
    scatter: vec3<f32>,
}

fn water_medium(w: vec4<f32>, profile: WaterProfile) -> WaterMedium {
    let tone = tone_of(w.yzw);
    if wave_table.flags.y == 0u {
        return WaterMedium(extinct_in(w.x, tone), scatter_in(w.x, tone));
    }
    let absorb = mix(ABSORB_INLAND, ABSORB, w.x) * profile.body.z / tone;
    let scatter = mix(SCATTER_INLAND, SCATTER, w.x) * profile.body.w;
    return WaterMedium(absorb + scatter, scatter * tone);
}

// 一段水自己的亮度为深水亮度乘 filled_in，阴影只需查一次。
fn water_glow(i: Water, medium: WaterMedium) -> vec3<f32> {
    let lit = received(i.world, vec3(0., 1., 0.), vec4(i.light, 0., 0.), 1.);
    return medium.scatter * lit / (medium.extinct * 1.7);
}
