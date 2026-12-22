// 流水：水面斜着的地方，波纹顺着坡往下走，沿流向拉成一缕一缕。
// 一张波形整个跟着流会越扯越乱，所以两份轮流走一小段、错开半程淡入淡出。

// 与 client/src/voxel/vertex.rs 的 `STEEPEST` 相同。
const STEEPEST = 0.5;
// 流水的一个取样要算六次坡度（最宽的那张图不用，共十八次查图），所以少取几段。
const TAPS_RUN = 3;
// 每份走多少秒。
const RUN_TIME = 1.7;
// 坡度为 1 时每秒走多少格。
const RUN_SPEED = 1.9;
// 沿流向在这么长（格）的一段里取平均，拉成条纹。
const STREAK = 0.34;
// 横向坡度小于这么多的地方算白沫的细丝。
const FROTH_LINE = 0.02;

// 顶点里带符号的一个字节换回每格低多少。
fn fall_of(packed: vec2<u32>, wet: u32) -> vec2<f32> {
    if wet != 1u { return vec2(0.); }
    return vec2<f32>(vec2<i32>(packed << vec2(24u)) >> vec2(24u)) / 127. * STEEPEST;
}

// 流水那一处的坡度，用法同 `slope_at`；`fall` 为零就是静水。
fn running(p: vec2<f32>, width: f32, calm: vec4<f32>, fall: vec2<f32>) -> Slope {
    let steep = length(fall);
    let moving = smoothstep(0.004, 0.05, steep);
    var still = Slope(vec2(0.), 0.);
    if moving < 1. { still = slope_at(p, width, calm); }
    if moving <= 0. { return still; }
    let dir = fall / steep;
    let step_long = dir * RUN_SPEED * sqrt(steep) * RUN_TIME;
    // 水浅流急，大浪起不来，细波多。
    let rough = mix(calm, vec4(0., 0.7, 1.7, 1.5), moving);
    let t = g.eye_time.w / RUN_TIME;
    var s = Slope(vec2(0.), 0.);
    var power = 0.;
    for (var k = 0; k < 2; k++) {
        let a = fract(t + 0.5 * f32(k));
        let w = 1. - abs(2. * a - 1.);
        let q = p - step_long * (a - 0.5) + vec2(3.7, 1.9) * f32(k);
        for (var m = -1; m <= 1; m++) {
            let one = slope_at(q + dir * STREAK * 0.5 * f32(m), width, rough);
            s.at += one.at * w / 3.;
            s.rest += one.rest * w / 3.;
        }
        power += w * w;
    }
    // 平均之后起伏变小，补回来；两份叠着时也不忽强忽弱。
    s.at = mix(still.at, s.at * 1.5 / sqrt(power), moving);
    s.rest = mix(still.rest, s.rest, moving);
    // 水面自己是斜的。
    s.at -= fall;
    return s;
}

// 流水面上的白沫占几成：顺着流向的细丝，陡处多，缓处只有零星几缕。
// `lean` 是这个像素的平均坡度；横着流向的起伏过零的地方连成细丝，不用再查一次图。
fn froth(lean: vec2<f32>, width: f32, fall: vec2<f32>) -> f32 {
    let steep = length(fall);
    if steep < 0.02 { return 0.; }
    let dir = fall / steep;
    let bump = lean + fall;
    let line = 1. - smoothstep(0.25, 1., abs(dot(bump, vec2(-dir.y, dir.x))) / FROTH_LINE);
    let clump = smoothstep(-0.01, 0.05, dot(bump, dir));
    // 远处看不出一根根的丝，换成平均的一层。
    let share = mix(line * clump, 0.12, smoothstep(0.05, 0.25, width));
    return share * mix(0.18, 0.85, smoothstep(0.08, 0.4, steep)) * smoothstep(0.02, 0.08, steep);
}
