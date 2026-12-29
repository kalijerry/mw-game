//! 与 `light.wgsl::{dewy, filmed}`、`puddles.wgsl::{turf_pool, lie_of}` 对应的确定性镜像。

use super::model::{layered_rain, mix, smoothstep, Counts, Env};

pub const TURF: u32 = 2;
pub const TURF_POOL: f32 = 0.95;
pub const DEW_SHINE: f32 = 2.2;
pub const GRID_SHAPED: u32 = 3 << 24;
pub const GRID_SPRIG: u32 = 1 << 27;

pub fn dewy_prev(v: [f32; 3], env: Env) -> f32 {
    let facing = (-(v[0] * env.sun[0] + v[2] * env.sun[2])).max(0.);
    DEW_SHINE * facing * facing * (1. - smoothstep(0.3, 0.5, env.sun[1]))
}

pub fn dewy_now(v: [f32; 3], env: Env) -> f32 {
    let sun_share = if layered_rain(env.fx) {
        env.sun_share.clamp(0., 1.)
    } else {
        1.
    };
    if sun_share <= 0. {
        return 0.;
    }
    let facing = (-(v[0] * env.sun[0] + v[2] * env.sun[2])).max(0.);
    DEW_SHINE * facing * facing * (1. - smoothstep(0.3, 0.5, env.sun[1])) * sun_share
}

fn cell_hash(cx: i64, cz: i64) -> f32 {
    let mut h =
        (cx as i32 as u32).wrapping_mul(0x8da6_b343) ^ (cz as i32 as u32).wrapping_mul(0xd816_3841);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) >> 8) as f32 / 16_777_216.
}

fn puff(base: [i64; 3], local: [f32; 3], up: i64, down: i64, counts: &mut Counts) -> f32 {
    counts.noise += 1;
    let k = base.map(|v| v * up);
    let rest = k.map(|v| ((v % down) + down) % down);
    let q = [0, 1, 2].map(|i| (rest[i] as f32 + local[i] * up as f32) / down as f32);
    let c = [0, 1, 2].map(|i| (k[i] - rest[i]) / down + q[i].floor() as i64);
    let t = q.map(|v| v - v.floor());
    let s = t.map(|v| v * v * (3. - 2. * v));
    let mut level = [0.; 2];
    for (j, slot) in level.iter_mut().enumerate() {
        let px = c[0] + (c[1] + j as i64) * 37;
        let pz = c[2] + (c[1] + j as i64) * 101;
        let a = mix(cell_hash(px, pz), cell_hash(px + 1, pz), s[0]);
        let b = mix(cell_hash(px, pz + 1), cell_hash(px + 1, pz + 1), s[0]);
        *slot = mix(a, b, s[2]);
    }
    mix(level[0], level[1], s[1])
}

pub fn filmed_prev(at: [f32; 3], env: Env) -> (f32, Counts) {
    let mut counts = Counts::default();
    if env.sun[1] >= 0.5 {
        return (1., counts);
    }
    let low = puff([0, 64, 0], at, 1, 2, &mut counts) * 0.6
        + puff([0, 64, 0], at, 5, 4, &mut counts) * 0.4;
    (mix(0.12, 1.6, smoothstep(0.42, 0.58, low)), counts)
}

pub fn filmed_now(at: [f32; 3], env: Env) -> (f32, Counts) {
    let mut counts = Counts::default();
    if env.sun[1] >= 0.5 {
        return (1., counts);
    }
    let sun_share = if layered_rain(env.fx) {
        env.sun_share.clamp(0., 1.)
    } else {
        1.
    };
    if sun_share <= 0. {
        return (0., counts);
    }
    let low = puff([0, 64, 0], at, 1, 2, &mut counts) * 0.6
        + puff([0, 64, 0], at, 5, 4, &mut counts) * 0.4;
    (
        mix(0.12, 1.6, smoothstep(0.42, 0.58, low)) * sun_share,
        counts,
    )
}

fn holds(cell: u32) -> bool {
    (cell & 0xffff) != 0 || (cell & (1 << 26)) != 0
}

pub fn lie_of(
    within: [f32; 2],
    grid: impl Fn(i64, i64, i64) -> u32,
    early_out: bool,
) -> ([f32; 2], Counts) {
    let mut counts = Counts::default();
    let mut read = |x: i64, y: i64, z: i64| {
        counts.grid += 1;
        grid(x, y, z)
    };
    if !holds(read(0, 0, 0)) {
        return ([0., 0.], counts);
    }
    for up in 1..=2 {
        if (read(0, up, 0) & GRID_SHAPED) == GRID_SHAPED {
            return ([0., 0.], counts);
        }
    }
    let mut drop2 = 9_f32;
    let mut stems2 = 1_f32;
    let mut reeds = 0_f32;
    for z in -2..=2_i64 {
        for x in -2..=2_i64 {
            let gx = (x as f32 - within[0])
                .max(within[0] - x as f32 - 1.)
                .max(0.);
            let gz = (z as f32 - within[1])
                .max(within[1] - z as f32 - 1.)
                .max(0.);
            let d2 = gx * gx + gz * gz;
            if !holds(read(x, 0, z)) {
                if early_out && d2 <= 1.3 * 1.3 {
                    return ([0., 0.], counts);
                }
                drop2 = drop2.min(d2);
            }
            let above = read(x, 1, z);
            if (above & 0xffff) == 0 && (above & GRID_SPRIG) != 0 {
                stems2 = stems2.min(d2);
                reeds += 1. / 25.;
            }
        }
    }
    let hold =
        smoothstep(1.3, 2.4, drop2.sqrt()) * (1. - 0.75 * smoothstep(0., 1., 1. - stems2.sqrt()));
    ([hold, reeds], counts)
}

pub fn turf_depth(kind: u32, sky: f32, rain_wet: f32, shallow: f32, lie_x: f32) -> (f32, bool) {
    let wet = rain_wet.clamp(0., 1.) * smoothstep(0.93, 0.99, sky);
    if kind != TURF || wet <= 0. {
        return (0., false);
    }
    let depth = wet * shallow * TURF_POOL * lie_x;
    (depth, depth > 0.1)
}
