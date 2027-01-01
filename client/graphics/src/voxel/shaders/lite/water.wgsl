// 轻量画法的水面：几层波、按视角的反光、天空与云的倒影、日月碎光。
// 标准档另把水下的画面和深度交来（seen_color、seen_depth），用来算水有多深、在画面里找岸边的倒影。
// 没交来时这两张各是一个纹素，LITE_ECHO_STEPS 为 0，一步也不走。
@group(3) @binding(10) var seen_color: texture_2d<f32>;
@group(3) @binding(11) var seen_depth: texture_depth_2d;

const TURN = 6.2831853 / 4096.;
// 每层波：xy 是 4096 格里几个整周期，换渲染原点时不跳；z 多快，w 坡度。先大浪后细纹。
const WAVE_TABLE = array<vec4<f32>, 6>(
    vec4(1108., 391., 1.0, 0.020), vec4(-587., 717., 0.8, 0.018),
    vec4(261., -847., 1.2, 0.016), vec4(1741., 1303., 1.7, 0.026),
    vec4(-2713., 1187., 2.3, 0.026), vec4(1489., -3109., 2.6, 0.024));

fn wave_normal(w: vec2<f32>, far: f32) -> vec3<f32> {
    var slope = vec2(0.);
    for (var k = 0; k < LITE_WAVES; k++) {
        let v = WAVE_TABLE[k];
        // 细纹先收掉，远处像镜子，也不会闪。
        let keep = 1. / (1. + far * length(v.xy) * 0.000022);
        slope += normalize(v.xy) * cos(dot(w, v.xy * TURN) + g.eye_time.w * v.z) * v.w * keep;
    }
    return normalize(vec3(-slope.x, 1., -slope.y));
}

// 深度换成到镜头平面的距离。
fn film_depth(d: f32) -> f32 { return 1. / (g.inv_eye_proj[2].w * d + g.inv_eye_proj[3].w); }

fn seen_at(uv: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(seen_depth));
    return textureLoad(seen_depth, vec2<i32>(clamp(uv * size, vec2(0.), size - 1.)), 0);
}

// 场景颜色换回显示空间，与 encode 互逆。
fn decode(c: vec3<f32>) -> vec3<f32> {
    if linear_output() { return sqrt(max(1. - exp(-c * 1.25), vec3(0.))); }
    return select(c, pow(max(c, vec3(0.)), vec3(1. / 2.2)), g.range.z > 0.5);
}

// 从水面 `start`（以视点为原点）沿 `r` 在画面里找挡着的东西。a 是可信程度，0 没找到。
fn echo(start: vec3<f32>, r: vec3<f32>, jitter: f32) -> vec4<f32> {
    var t = 0.;
    var stride = 0.45;
    for (var k = 0; k < LITE_ECHO_STEPS; k++) {
        let last = t;
        t += stride * select(1., 0.5 + jitter, k == 0);
        let c = g.eye_proj * vec4(start + r * t, 1.);
        let uv = vec2(c.x, -c.y) / c.w * 0.5 + 0.5;
        if c.w <= 0. || any(uv < vec2(0.)) || any(uv > vec2(1.)) { return vec4(0.); }
        let d = seen_at(uv);
        let gap = c.w - film_depth(d);
        if d < 1. && gap > 0. {
            // 穿过得太深的是从后面绕过去的，接着找。
            if gap < stride * 1.5 + 0.6 { return settle(start, r, last, t); }
        }
        stride *= 1.42;
    }
    return vec4(0.);
}

// 在最后一步里对半找准，取颜色，画面边缘淡掉。
fn settle(start: vec3<f32>, r: vec3<f32>, near: f32, far: f32) -> vec4<f32> {
    var a = near;
    var b = far;
    var uv = vec2(0.5);
    for (var k = 0; k < 4; k++) {
        let m = (a + b) * 0.5;
        let c = g.eye_proj * vec4(start + r * m, 1.);
        uv = vec2(c.x, -c.y) / c.w * 0.5 + 0.5;
        if c.w > film_depth(seen_at(uv)) { b = m; } else { a = m; }
    }
    let edge = max(abs(uv.x - 0.5), abs(uv.y - 0.5)) * 2.;
    let c = textureSampleLevel(seen_color, cloud_clamp, uv, 0.).rgb;
    return vec4(decode(c), smoothstep(1., 0.82, edge));
}

// `c` 是水自身照亮后的显示颜色，`to` 从相机指向这一点。返回不含雾的颜色和不透明度。
fn water(i: Out, c: vec3<f32>, alpha: f32, to: vec3<f32>, visibility: f32) -> vec4<f32> {
    let far = length(to);
    let v = to / max(far, 1e-3);
    let below = v.y > 0.;
    // 水自己的颜色随光照走，贴图只留一点花纹。
    let light = i.ambient + i.sun * visibility * 0.6;
    let deep = tone(vec3(0.016, 0.085, 0.115) * i.water * light);
    let body = mix(deep, c * vec3(0.55, 0.80, 0.92), 0.14);
    if below { return vec4(body, 0.55); }

    var cover = 0.80;
    if LITE_ECHO_STEPS > 0 {
        let uv = i.clip.xy / vec2<f32>(textureDimensions(seen_depth));
        // 视线在水里走多远：浅处见底，深处只剩水色。
        let through = max(film_depth(seen_at(uv)) - i.clip.w, 0.) * far / max(i.clip.w, 1e-3);
        cover = 0.18 + 0.78 * (1. - exp(-0.30 * through));
    }
    // 洞内没有天光，天空不映进来。
    let open = i.sky * i.sky;
    let n = wave_normal(i.world.xz, far);
    var r = reflect(v, n);
    r.y = abs(r.y);
    let graze = 1. - abs(dot(v, n));
    let cpl = cpl_reflect(abs(dot(v, n)));
    let mirror = (0.03 + 0.92 * pow(graze, 4.5)) * cpl;
    var back = vec3(0.);
    if open > 0. {
        back = sky_glow(r);
        // 俯看时反光很弱，云的倒影看不出来，省掉。
        if mirror > 0.06 { back = mirrored_clouds(i.world, r, back); }
        back *= open;
    }
    if LITE_ECHO_STEPS > 0 && mirror > 0.045 {
        let p = i.clip.xy + 5.588238 * f32(g.origin.w);
        let jitter = fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715))));
        let e = echo(to, r, jitter);
        back = mix(back, e.rgb, e.a);
    }
    let day = smoothstep(0.02, 0.1, g.sun.y);
    let glint = pow(max(dot(r, g.sun.xyz), 0.), 1100.) * visibility * day * sun_through() * 1.4;
    let night = 1. - smoothstep(-0.1, 0.05, g.sun.y);
    let moon = pow(max(-dot(r, g.sun.xyz), 0.), 900.) * night * max(1. - g.shadow.w * 1.2, 0.) * 0.6;
    let sparkle = (vec3(1., 0.86, 0.62) * glint + vec3(0.62, 0.76, 1.) * moon) * open * cpl;
    // 反光盖在水上，水盖在水底上。
    let whole = 1. - (1. - cover) * (1. - mirror);
    let colour = (body * cover * (1. - mirror) + back * mirror) / whole;
    let bright = max(max(sparkle.r, sparkle.g), sparkle.b);
    return vec4(colour + sparkle, max(whole, min(bright, 1.)));
}
