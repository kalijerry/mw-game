//! 与 `puddles.wgsl::cloth_film` 对应的纯数值镜像及调用计数。

use crate::model::{
    dot3, facing_eye, glossiness, layered_rain, mix, smoothstep, Counts, Env, Skin, CLOTH,
    FILM_SHINE,
};

/// 固定的天空/地面外景代理值（单调、有限、与 `outside` 的地平线过渡一致）。
fn outside_proxy(dir: [f32; 3]) -> [f32; 3] {
    let t = smoothstep(-0.159, 0.159, dir[1]);
    [mix(0.08, 0.55, t), mix(0.07, 0.62, t), mix(0.05, 0.78, t)]
}

fn reflect(i: [f32; 3], n: [f32; 3]) -> [f32; 3] {
    let d = 2. * dot3(n, i);
    [i[0] - d * n[0], i[1] - d * n[1], i[2] - d * n[2]]
}

/// 改动前（f6c4e11b8）的 `cloth_film`。
pub fn cloth_film_prev(kind: u32, s: Skin, v: [f32; 3], wet: f32, env: Env) -> ([f32; 3], Counts) {
    let mut counts = Counts::default();
    if kind != CLOTH || wet <= 0. {
        return ([0.; 3], counts);
    }
    if layered_rain(env.fx) {
        let edge = 1. - mix(v[1], facing_eye(s, v), 0.25).clamp(0.02, 1.);
        let along = (-(v[0] * env.sun[0] + v[2] * env.sun[2])).max(0.);
        let facing = 0.25 + 0.75 * along * along * env.sun_share;
        let water = 0.02 + 0.98 * edge.powi(5);
        counts.gloss += 1;
        let extra = water * facing - glossiness(s, v)[0];
        if extra <= 0. {
            return ([0.; 3], counts);
        }
        counts.outside += 1;
        let scale = FILM_SHINE * extra * (wet / 0.3).min(1.);
        return (
            outside_proxy(reflect([-v[0], -v[1], -v[2]], s.n)).map(|c| c * scale),
            counts,
        );
    }
    let e = 1. - facing_eye(s, v);
    let len_v = (v[0] * v[0] + v[2] * v[2]).sqrt();
    let len_s = (env.sun[0] * env.sun[0] + env.sun[2] * env.sun[2]).sqrt();
    let flat = (len_v * len_s).max(1e-4);
    let sunward =
        0.25 + 0.75 * smoothstep(-0.2, 1., -(v[0] * env.sun[0] + v[2] * env.sun[2]) / flat);
    counts.outside += 1;
    let scale = FILM_SHINE * e * e * sunward * (wet / 0.3).min(1.);
    (
        outside_proxy(reflect([-v[0], -v[1], -v[2]], s.n)).map(|c| c * scale),
        counts,
    )
}

/// 本次改动后的 `cloth_film`。
pub fn cloth_film_now(kind: u32, s: Skin, v: [f32; 3], wet: f32, env: Env) -> ([f32; 3], Counts) {
    let mut counts = Counts::default();
    if kind != CLOTH || wet <= 0. {
        return ([0.; 3], counts);
    }
    let damp = (wet / 0.3).min(1.);
    if layered_rain(env.fx) {
        let film = smoothstep(0.2, 0.85, damp);
        if film <= 0. {
            return ([0.; 3], counts);
        }
        let edge = 1. - mix(v[1].max(0.), facing_eye(s, v), 0.25).clamp(0.02, 1.);
        let along = (-(v[0] * env.sun[0] + v[2] * env.sun[2])).max(0.);
        let facing = 0.25 + 0.75 * along * along * env.sun_share.clamp(0., 1.);
        let water = 0.02 + 0.98 * edge.powi(5);
        counts.gloss += 1;
        let extra = water * facing - glossiness(s, v)[0];
        if extra <= 0. {
            return ([0.; 3], counts);
        }
        counts.outside += 1;
        let scale = FILM_SHINE * extra * film;
        return (
            outside_proxy(reflect([-v[0], -v[1], -v[2]], s.n)).map(|c| c * scale),
            counts,
        );
    }
    let e = 1. - facing_eye(s, v);
    let len_v = (v[0] * v[0] + v[2] * v[2]).sqrt();
    let len_s = (env.sun[0] * env.sun[0] + env.sun[2] * env.sun[2]).sqrt();
    let flat = (len_v * len_s).max(1e-4);
    let sunward =
        0.25 + 0.75 * smoothstep(-0.2, 1., -(v[0] * env.sun[0] + v[2] * env.sun[2]) / flat);
    counts.outside += 1;
    let scale = FILM_SHINE * e * e * sunward * damp;
    (
        outside_proxy(reflect([-v[0], -v[1], -v[2]], s.n)).map(|c| c * scale),
        counts,
    )
}
