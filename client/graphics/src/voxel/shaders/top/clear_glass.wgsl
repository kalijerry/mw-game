// 玻璃透亮的部分：不散光的整方块，只留反光、一点折射和按厚度染上的颜色。
// 边框是实心的，和墙一样先画进几何贴图（glass_frame.wgsl），这里跳过；背面不画，厚度算在正面上。
const INTO_GLASS = 0.6667; // 1 / 1.5
const GLASS_MIRROR = 0.04;
const GLASS_DEEP = 2.5;    // 一长排玻璃也只染这么深，不会黑成一片
const GLASS_LEAST = 1.;   // 靠近棱的地方很薄，也按这么厚上色，一整块颜色才均匀
const GLASS_STEPS = 48;
const BEND_STEPS = 16;
const GLASS_REACH = 400.;
const GLASS_BEND = 0.5;    // 真玻璃块挪得更多，看东西会费劲，收一半

// 照到透明体上的光。
struct Lit {
    around: vec3<f32>, // 四周的天光和灯光
    sun: vec3<f32>,    // 太阳或月亮直射，还没乘朝向
}

fn lit_clear(i: Thick, world: vec3<f32>) -> Lit {
    let lit = vec4(i.light.xy, 0., 0.);
    let around = 0.5 * (surrounding(i.normal, lit, i.light.z) + surrounding(vec3(0., 1., 0.), lit, i.light.z));
    var sun = day.main_light.rgb * smoothstep(0.35, 0.95, i.light.x);
    if sun.r + sun.b > 1e-5 { sun *= sunlit(shadow_place(world, i.normal), world) * ground_shade(world); }
    return Lit(around, sun);
}

// 透过玻璃看到的后面。光出来后和进去前平行，只平移了一点，越远的东西看着挪得越少。
// 沿着出来的光在画面上找第一个碰到的东西，近处细细的框和远处的墙才各挪各的。`along` 是深一格走多少。
fn through_glass(i: Thick, leave: vec3<f32>, along: vec3<f32>, leave_at: f32) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(behind_depth));
    let own = i.clip.xy / size;
    let a = g.eye_proj * vec4(leave, 1.);
    let b = g.eye_proj * vec4(leave + along * GLASS_REACH, 1.);
    if a.w <= 0. || b.w <= 0. { return textureLoad(behind_color, vec2<i32>(i.clip.xy), 0).rgb; }
    let near = vec2(a.x, -a.y) / a.w * 0.5 + 0.5;
    let far = vec2(b.x, -b.y) / b.w * 0.5 + 0.5;
    var before = 0.;
    var hit = 1.;
    for (var k = 1; k <= BEND_STEPS; k++) {
        let s = f32(k) / f32(BEND_STEPS);
        let there = glass_floor(mix(near, far, s), size);
        // 比玻璃还近的东西挡在前面，不算。
        if there > leave_at * 0.98 && there <= 1. / mix(1. / a.w, 1. / b.w, s) { hit = s; break; }
        before = s;
    }
    for (var m = 0; m < 3 && hit < 1.; m++) {
        let s = 0.5 * (before + hit);
        let there = glass_floor(mix(near, far, s), size);
        if there > leave_at * 0.98 && there <= 1. / mix(1. / a.w, 1. / b.w, s) { hit = s; } else { before = s; }
    }
    var uv = mix(near, far, hit);
    if any(uv < vec2(0.)) || any(uv >= vec2(1.)) || glass_floor(uv, size) < leave_at * 0.98 { uv = own; }
    return textureLoad(behind_color, vec2<i32>(uv * size), 0).rgb;
}

fn glass_floor(uv: vec2<f32>, size: vec2<f32>) -> f32 {
    return ahead_of(textureLoad(behind_depth, clamp(vec2<i32>(uv * size), vec2(0), vec2<i32>(size) - 1), 0));
}

// `nearest`：最靠近眼睛的那块。后面的玻璃只染色和映天，不折射，免得每一层都把画面挪一次。
fn glass_body(i: Thick, soak: vec3<f32>, first_exit: f32, nearest: bool) -> Slab {
    let far = length(i.near);
    let dir = i.near / far;
    let n = i.normal;
    let ahead = ahead_of(i.clip.z);
    let stretch = far / ahead;
    let c = max(-dot(dir, n), 0.03);
    let light = lit_clear(i, i.near + g.eye_time.xyz);

    let floor_at = ahead_of(textureLoad(behind_depth, vec2<i32>(i.clip.xy), 0));
    let leave_at = min(select(ahead + 1., first_exit, first_exit > ahead + 0.003 * ahead), floor_at);
    let straight = max(leave_at - ahead, 0.) * stretch;
    let bent = refract(dir, n, INTO_GLASS);
    let path = straight * c / max(-dot(bent, n), 0.1);
    let tinted = exp(-soak * GLASS_DEEP * (1. - exp(-max(path, GLASS_LEAST) / GLASS_DEEP)));

    let m = 1. - c;
    let shine = GLASS_MIRROR + (1. - GLASS_MIRROR) * m * m * m * m * m;
    let r = reflect(dir, n);
    let open = smoothstep(0.1, 0.8, i.light.x);
    var mirrored = mix(light.around * 0.4, sky_mirror(r, 0.02), open * open);
    if nearest && far < 160. && shine > 0.06 {
        let echo = echo_in(i.near + n * 0.02, r, 1., GLASS_STEPS);
        mirrored = mix(mirrored, echo.color, echo.seen * smoothstep(0.12, 0.3, c));
    }

    var left = tinted * (1. - shine);
    var add = mirrored * shine;
    if nearest {
        let leave = i.near + mix(dir * straight, bent * path, GLASS_BEND * smoothstep(0.05, 0.4, c));
        let moved = through_glass(i, leave, dir * stretch, leave_at);
        let old = textureLoad(behind_color, vec2<i32>(i.clip.xy), 0).rgb;
        add += left * max(moved - old, vec3(0.));
        left *= min(moved / max(old, vec3(1e-4)), vec3(1.));
    }
    // 高光是一格格的反光，跟着天色走，叠在后面的东西上，不挡住它。远得一个像素盖住几格时淡掉。
    let px = max(length(dpdx(i.uv)), length(dpdy(i.uv))) * 16.;
    let glint = glass_texel(i.uv, i.tile) * (1. - smoothstep(0.8, 2.5, px));
    add += albedo(glint.rgb) * light.around * 0.35 * glint.a;
    add += min(light.sun * 3.14159 * ice_glint(n, -dir, g.sun.xyz), vec3(20.));
    return Slab(add, left);
}
