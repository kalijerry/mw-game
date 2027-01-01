// 玻璃透亮的部分：不散光的整方块，只留反光和按厚度染上的颜色。
// 边框是实心的，和墙一样先画进几何贴图（glass_frame.wgsl），这里跳过；背面不画，厚度算在正面上。
const INTO_GLASS = 0.6667; // 1 / 1.5
const GLASS_MIRROR = 0.04;
const GLASS_DEEP = 2.5;    // 一长排玻璃也只染这么深，不会黑成一片
const GLASS_LEAST = 1.;   // 靠近棱的地方很薄，也按这么厚上色，一整块颜色才均匀
const GLINT_LEAST = 0.001; // 太阳高光比这还暗就看不见，不去查阴影
const GLASS_VEIL = 0.45;  // 贴着面看过去也只盖住这么多，不然薄薄一片会变成实心白板

// 照到透明体上的光。
struct Lit {
    around: vec3<f32>, // 四周的天光和灯光
    sun: vec3<f32>,    // 太阳或月亮直射，还没乘朝向
}

// `needed`：直射光最后会乘上多大的倍数。乘完也看不见时，不查阴影，直接当没有。
fn lit_clear(i: Thick, world: vec3<f32>, needed: f32) -> Lit {
    let lit = vec4(i.light.xy, 0., 0.);
    let around = 0.5 * (surrounding(i.normal, lit, i.light.z) + surrounding(vec3(0., 1., 0.), lit, i.light.z));
    var sun = day.main_light.rgb * smoothstep(0.35, 0.95, i.light.x);
    if max(sun.r, max(sun.g, sun.b)) * needed < GLINT_LEAST {
        sun = vec3(0.);
    } else {
        sun *= sunlit(shadow_place(world, i.normal), world) * ground_shade(world);
    }
    return Lit(around, sun);
}

// 远层只吸收。侧面校正只在有可靠背面时用，简化模式走平板解。
// `nearest`：最靠近眼睛的那块，只有它在画面里找倒影，后面的只映天。
fn glass_body(i: Thick, soak: vec3<f32>, first_exit: f32, nearest: bool, uv_x: vec2<f32>, uv_y: vec2<f32>) -> Slab {
    let far = length(i.near);
    let dir = i.near / far;
    let n = i.normal;
    let ahead = ahead_of(i.clip.z);
    let stretch = far / ahead;
    let c = max(-dot(dir, n), 0.03);
    let glare = 3.14159 * ice_glint(n, -dir, g.sun.xyz);
    let light = lit_clear(i, i.near + g.eye_time.xyz, glare);

    let floor_at = ahead_of(textureLoad(behind_depth, vec2<i32>(i.clip.xy), 0));
    let leave_at = min(select(ahead + 1., first_exit, first_exit > ahead + 0.003 * ahead), floor_at);
    let straight = max(leave_at - ahead, 0.) * stretch;
    let bent = refract(dir, n, INTO_GLASS);
    let optics = media.items[0];
    let full = nearest && optics.x > 1.5 && far < 80.;
    var exit_ray = ExitRay(straight * c / max(-dot(bent, n), 0.1), dir);
    if full && first_exit > ahead + 0.003 * ahead && first_exit <= floor_at {
        exit_ray = solid_exit(i, dir, bent, straight, exit_ray.path, INTO_GLASS);
    }
    let path = exit_ray.path;
    let tinted = exp(-soak * GLASS_DEEP * (1. - exp(-max(path, GLASS_LEAST) / GLASS_DEEP)));

    let m = 1. - c;
    var shine = min(GLASS_MIRROR + (1. - GLASS_MIRROR) * m * m * m * m * m, GLASS_VEIL);
    if optics.x > 0. {
        shine = optics.y + (1. - optics.y) * min(m * m * m * m * m, GLASS_VEIL);
    }
    let r = reflect(dir, n);
    let open = smoothstep(0.1, 0.8, i.light.x);
    var echo = Echo(vec3(0.), 0., 0., vec3(0.));
    var mirrored = mix(light.around * 0.4, sky_mirror(r, 0.02), open * open);
    if nearest && far < 160. && shine > 0.06 {
        echo = clear_echo(i.near + n * 0.02, r, GLASS_STEPS);
        mirrored = mix(mirrored, echo.color, echo.seen * smoothstep(0.12, 0.3, c));
    }
    // 正对着玻璃时反光最弱，也正是照得见自己的时候，不按反光强弱省掉。
    if nearest { mirrored = with_self(mirrored, i.near + n * 0.02, r, echo); }

    var left = tinted * (1. - shine);
    var add = mirrored * shine;
    // 只挪动透射背景，表面高光仍按当前像素叠加。
    if nearest && optics.x > 0.5 && far < 80. && shine < 0.995 && path >= 0.001 {
        let leave = i.near + bent * path;
        let keep = smoothstep(0.05, 0.4, c) * (1. - smoothstep(45., 80., far));
        var moved: vec3<f32>;
        if full {
            moved = solid_view(i, leave, exit_ray.dir, floor_at, 0., keep);
        } else {
            let beyond = clamp((floor_at - leave_at) * stretch, 0., 400.);
            moved = through_ice(i, leave, beyond, dir, 0., keep);
        }
        let corrected = shifted_slab(i, Slab(add, left), moved);
        add = corrected.add;
        left = corrected.left;
    }
    // 高光是一格格的反光，跟着天色走，叠在后面的东西上，不挡住它。远得一个像素盖住几格时淡掉。
    let px = max(length(uv_x), length(uv_y)) * 16.;
    let glint = tile_grad(i.uv, i.tile, uv_x, uv_y) * (1. - smoothstep(0.8, 2.5, px));
    // 染色玻璃贴图上淡淡的底色是给低档用的，这里的颜色按厚度算。
    add += albedo(glint.rgb) * light.around * 0.35 * smoothstep(0.5, 0.9, glint.a);
    add += min(light.sun * glare, vec3(20.));
    return Slab(add, left);
}
