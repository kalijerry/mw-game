//! 与 `material.wgsl`、`puddles.wgsl`、`solid.wgsl` 对应的纯数值镜像及调用计数。

pub const FX_WATER: u32 = 16;
pub const FX_RAIN: u32 = 512;
pub const FX_BOTH: u32 = FX_WATER | FX_RAIN;

pub const CLOTH: u32 = 1;
pub const LEAST_ROUGH: f32 = 0.09;
pub const FILM_SHINE: f32 = 0.35;

#[derive(Clone, Copy, Debug)]
pub struct Skin {
    pub albedo: [f32; 3],
    pub n: [f32; 3],
    pub rough: f32,
    pub metal: f32,
    pub thin: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Env {
    pub fx: u32,
    pub sun: [f32; 3],
    pub sun_share: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub noise: u32,
    pub grid: u32,
    pub gloss: u32,
    pub outside: u32,
}

pub fn layered_rain(fx: u32) -> bool {
    (fx & FX_RAIN) != 0 && (fx & FX_WATER) != 0
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len = dot3(v, v).sqrt().max(1e-12);
    [v[0] / len, v[1] / len, v[2] / len]
}

pub fn skin_f0(s: Skin) -> [f32; 3] {
    [0, 1, 2].map(|i| mix(0.04, (s.albedo[i] * 1.7).min(1.), s.metal))
}

pub fn reflectance(rough: f32, nv: f32) -> [f32; 2] {
    let r = rough;
    let r2 = r * r;
    let total = 0.984 - 0.179 * r - 0.095 * r2
        + 0.238 * r2 * r
        + nv * r * (0.805 - 2.268 * r)
        + nv * nv * r * (-0.152 + 0.978 * r);
    let e = 1. - nv;
    let e4 = e * e * e * e;
    let edge = e4 * (-0.198 / (1. + 2. * r) - 2.631 * r + 1.529 * r2 + 1.239)
        + e * r * (0.071 - 0.074 * r);
    let b = edge.clamp(0., 1.);
    [(total - b).clamp(0., 1.), b]
}

pub fn rebounds(f0: [f32; 3], seen: [f32; 2]) -> [f32; 3] {
    let inv = 1. / (seen[0] + seen[1]).max(0.25) - 1.;
    f0.map(|c| 1. + c * inv)
}

pub fn unblocked(s: Skin) -> f32 {
    mix(
        1.,
        1. - 0.75 * smoothstep(0.45, 0.95, s.rough),
        1. - s.metal,
    )
}

pub fn facing_eye(s: Skin, v: [f32; 3]) -> f32 {
    dot3(s.n, v).abs().max(if s.thin > 0. { 0.4 } else { 0.02 })
}

pub fn glossiness(s: Skin, v: [f32; 3]) -> [f32; 3] {
    let f0 = skin_f0(s);
    let seen = reflectance(s.rough.max(LEAST_ROUGH), facing_eye(s, v));
    let reb = rebounds(f0, seen);
    let scale = unblocked(s) * if s.thin > 0. { 0.4 } else { 1. };
    [0, 1, 2].map(|i| (f0[i] * seen[0] + seen[1]) * reb[i] * scale)
}

pub fn film_rough(rough: f32, limit: f32, damp: f32, pool: f32, layered: bool) -> f32 {
    let grain = if layered {
        (rough - 0.6).max(0.) * 0.5 * (1. - smoothstep(0., 0.3, pool))
    } else {
        0.
    };
    let floor_rough = limit + grain;
    mix(
        rough,
        rough.min(floor_rough),
        smoothstep(0.6, 1., damp) * 0.85,
    )
}

/// 改动前（f6c4e11b8）的 `wet_rough`。
pub fn wet_rough_prev(rough: f32, wet: f32, fx: u32) -> f32 {
    if wet <= 0.3 {
        return rough;
    }
    film_rough(rough, 0.3, wet * 2., wet * 2. - 1., layered_rain(fx))
}

/// 本次改动后的 `wet_rough`。
pub fn wet_rough_now(rough: f32, wet: f32, fx: u32) -> f32 {
    if wet <= 0.3 {
        return rough;
    }
    let layered = layered_rain(fx);
    let pool = (wet * 2. - 1.).clamp(0., 1.);
    let film = film_rough(rough, 0.3, (wet * 2.).clamp(0., 1.), pool, layered);
    if layered {
        mix(film, 0.06, pool)
    } else {
        film
    }
}

/// 改动前（f6c4e11b8）的 `soaked`。
pub fn soaked_prev(s: Skin, wet: f32, pool: f32, fx: u32) -> Skin {
    let mut o = s;
    let porous = smoothstep(0.35, 0.95, s.rough) * (1. - s.metal);
    let damp = wet.max(pool);
    let layered = layered_rain(fx) && s.thin <= 0.;
    if porous > 0. {
        let absorbed = damp
            + if layered {
                0.5 * damp * (1. - damp)
            } else {
                0.
            };
        o.albedo = s
            .albedo
            .map(|c| mix(c, c.powf(1.35) * 0.62, absorbed * porous));
    }
    let limit = if s.thin > 0. {
        if s.rough > 0.95 {
            1.
        } else {
            0.55
        }
    } else {
        0.3
    };
    o.rough = film_rough(s.rough, limit, damp, pool, layered);
    o.rough = mix(o.rough, 0.06, pool);
    o.metal = s.metal * (1. - pool);
    o
}

/// 本次改动后的 `soaked`。
pub fn soaked_now(s: Skin, wet: f32, pool: f32, fx: u32) -> Skin {
    let mut o = s;
    let porous = smoothstep(0.35, 0.95, s.rough) * (1. - s.metal);
    let p = pool.clamp(0., 1.);
    let damp = wet.max(p).clamp(0., 1.);
    let layered = layered_rain(fx) && s.thin <= 0.;
    if porous > 0. {
        let absorbed = damp
            + if layered {
                0.5 * damp * (1. - damp)
            } else {
                0.
            };
        o.albedo = s.albedo.map(|c| {
            let deep = if c <= 0. { 0. } else { c.max(1e-6).powf(1.35) };
            mix(c, deep * 0.62, absorbed * porous)
        });
    }
    let limit = if s.thin > 0. {
        if s.rough > 0.95 {
            1.
        } else {
            0.55
        }
    } else {
        0.3
    };
    o.rough = film_rough(s.rough, limit, damp, p, layered);
    o.rough = mix(o.rough, 0.06, p);
    o.metal = s.metal * (1. - p);
    o
}

/// 对应 `solid.wgsl::dampness` 的室内/室外干湿入口。
pub fn dampness_open_sky(rain_wet: f32, sky: f32, soaks: bool) -> f32 {
    let wet = rain_wet.clamp(0., 1.) * smoothstep(0.93, 0.99, sky);
    if wet <= 0. {
        return 0.;
    }
    if soaks {
        0.3 * wet
    } else {
        0.5 * wet
    }
}
