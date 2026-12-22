// 有厚度的透明体（冰）：表面反光，里面按厚度吸光、散光，折射看后面的东西。
const INTO_ICE = 0.7634; // 1 / 1.31
const ICE_MIRROR = 0.018;
const ICE_ROUGH = 0.075; // 冰面反出的太阳有多散，α

// 透过后剩下的，和自己发出的，都是线性亮度。
struct Slab {
    add: vec3<f32>,
    left: vec3<f32>,
}

// 冰面不会绝对平：融化又冻上，留下缓缓的起伏。`a`、`b` 是沿面的两个方向。
fn ice_waves(p: vec3<f32>, n: vec3<f32>, away: f32) -> vec3<f32> {
    let a = normalize(select(vec3(1., 0., 0.) - n * n.x, vec3(n.z, 0., -n.x), abs(n.y) < 0.5));
    let b = cross(a, n);
    let q = vec2(dot(p, a), dot(p, b));
    let e = 0.06;
    var lean = vec2(0.);
    for (var k = 0; k < 2; k++) {
        let f = select(4.3, 1.1, k == 0);
        let high = select(0.0035, 0.02, k == 0) * (1. - smoothstep(12., 60., away));
        let here = smooth_noise(q * f);
        lean += (vec2(smooth_noise((q + vec2(e, 0.)) * f), smooth_noise((q + vec2(0., e)) * f)) - here) / e * high;
    }
    return normalize(n - a * lean.x - b * lean.y);
}

// 太阳或月亮在冰面上的亮斑。
fn ice_glint(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> f32 {
    let nl = dot(n, l);
    if nl <= 0. { return 0.; }
    let h = normalize(v + l);
    let a2 = ICE_ROUGH * ICE_ROUGH;
    let nh = max(dot(n, h), 0.);
    let q = nh * nh * (a2 - 1.) + 1.;
    let m = 1. - max(dot(v, h), 0.);
    return (ICE_MIRROR + (1. - ICE_MIRROR) * m * m * m * m * m) * a2 / (q * q) * 0.25 / max(max(nl, dot(n, v)), 0.1);
}

// 透过冰看到的后面。`out` 是光从冰里出来的地方，`on` 是离开冰以后沿原方向还有多远。
fn through_ice(i: Thick, leave: vec3<f32>, on_far: f32, dir: vec3<f32>, blur: f32) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(behind_depth));
    let own = i.clip.xy / size;
    let moved = g.eye_proj * vec4(leave + dir * on_far, 1.);
    var uv = own;
    if moved.w > 0. {
        // 越靠近画面边缘挪得越少，不去取画面外的东西。
        let shift = vec2(moved.x, -moved.y) / moved.w * 0.5 + 0.5 - own;
        let room = select(own, 1. - own, shift > vec2(0.));
        uv = clamp(own + shift * room / (room + abs(shift)), vec2(0.), vec2(0.9999));
    }
    // 挪到挡在冰前面的东西上就作废。
    if ahead_of(textureLoad(behind_depth, vec2<i32>(uv * size), 0)) < ahead_of(i.clip.z) { uv = own; }
    var sum = behind_at(uv);
    let turn = grain(i.clip.xy) * 6.2831853;
    let wide = blur * vec2(1., size.x / size.y);
    if blur * size.x > 0.7 {
        for (var k = 0; k < 6; k++) {
            let a = turn + f32(k) * 2.3999632;
            let q = uv + vec2(cos(a), sin(a)) * sqrt((f32(k) + 0.5) / 6.) * wide;
            let q_in = clamp(q, vec2(0.), vec2(0.9999));
            let ok = ahead_of(textureLoad(behind_depth, vec2<i32>(q_in * size), 0)) >= ahead_of(i.clip.z);
            sum += select(behind_at(uv), behind_at(q_in), ok);
        }
        sum /= 7.;
    }
    return sum;
}

fn ice_body(i: Thick, shown: vec4<f32>, medium: vec4<f32>, first_exit: f32, width: f32) -> Slab {
    let far = length(i.near);
    let dir = i.near / far;
    let world = i.near + g.eye_time.xyz;
    let ahead = ahead_of(i.clip.z);
    let stretch = far / ahead;
    let c = max(-dot(dir, i.normal), 0.03);
    let n = ice_waves(world, i.normal, far);

    // 厚度：到最近的冰背面，或者冻在冰里、贴在冰后面的东西。后面那块冰没有记下背面，按一格算。
    let floor_at = ahead_of(textureLoad(behind_depth, vec2<i32>(i.clip.xy), 0));
    let leave_at = min(select(ahead + 1., first_exit, first_exit > ahead + 0.003 * ahead), floor_at);
    let straight = max(leave_at - ahead, 0.) * stretch;
    // 光进了冰走得更陡，斜着看时路程比直线短。
    let bent = refract(dir, n, INTO_ICE);
    let path = straight * c / max(-dot(bent, i.normal), 0.1);

    let soak = medium.rgb;
    let cloud = medium.a;
    let lost = soak + cloud;
    let mean_lost = dot(lost, vec3(0.3333));
    let clear_left = exp(-lost * path);

    // 照进冰里的光：四周的天光和灯光，太阳直射，迎着光看时顺着视线散过来的那部分。
    let lit = vec4(i.light.xy, 0., 0.);
    let around = 0.5 * (surrounding(i.normal, lit, i.light.z) + surrounding(vec3(0., 1., 0.), lit, i.light.z));
    var sun = day.main_light.rgb * smoothstep(0.35, 0.95, i.light.x);
    if sun.r + sun.b > 1e-5 { sun *= sunlit(shadow_place(world, i.normal), world) * ground_shade(world); }
    let facing = max(dot(i.normal, g.sun.xyz), 0.);
    let toward = dot(dir, g.sun.xyz);
    let spread = 1.44 - 1.2 * toward;
    let ahead_glow = 0.36 * 0.64 / (spread * sqrt(spread));
    let inside = around + sun * (0.3 + 0.7 * facing + ahead_glow);

    // 无限厚时回来多少，蓝光被吸得少，来回散射的次数多，所以深处发蓝。
    let share = sqrt(1. - cloud / max(lost, vec3(1e-4)));
    let deep = (1. - share) / (1. + share);
    var glow = deep * (1. - exp(-(lost + soak) * path)) * inside;

    let inner = inner_of(world, bent, path, mean_lost, width / c, far, grain(i.clip.xy));
    glow = glow * mix(1., inner.left, 0.5) + inner.white * inside * mix(vec3(1.), exp(-soak), 0.6);

    // 贴图里不透明的地方是表面的霜，盖在上面。
    let rime = smoothstep(0.7, 0.98, shown.a) * 0.3;
    let skin = albedo(shown.rgb) * (around + sun * facing);

    // 反光：先在画面里找，找不到看天空；洞里没有天，按四周的光算。
    let v = -dir;
    let m = 1. - max(dot(n, v), 0.);
    let shine = (ICE_MIRROR + (1. - ICE_MIRROR) * m * m * m * m * m) * (1. - 0.6 * rime);
    var r = reflect(dir, n);
    r = normalize(r + i.normal * max(0.02 - dot(r, i.normal), 0.));
    let open = smoothstep(0.1, 0.8, i.light.x);
    var mirrored_light = mix(around * 0.4, sky_mirror(r, 0.05), open * open);
    if shine > 0.03 && far < 160. {
        let echo = screen_echo(i.near + i.normal * 0.02, r, grain(i.clip.xy));
        mirrored_light = mix(mirrored_light, echo.color, echo.seen);
    }

    // 折射：拿挪过位置的后面换掉原来的后面。画面里原来的已经在那里，只能乘和加。
    var left = clear_left * inner.left * (1. - rime) * (1. - shine);
    let beyond = max(floor_at - leave_at, 0.) * stretch;
    let blur = min(cloud * path, 1.5) * 0.12 * min(path + beyond, 6.) / max(ahead, 0.5);
    let moved = through_ice(i, i.near + bent * path, min(beyond, 400.), dir, blur);
    let old = textureLoad(behind_color, vec2<i32>(i.clip.xy), 0).rgb;
    var add = left * max(moved - old, vec3(0.));
    left *= min(moved / max(old, vec3(1e-4)), vec3(1.));

    add += (glow * (1. - rime) + skin * rime) * (1. - shine) + mirrored_light * shine;
    add += min(sun * 3.14159 * ice_glint(n, v, g.sun.xyz), vec3(40.)) * (1. - 0.8 * rime);
    return Slab(add, left);
}
