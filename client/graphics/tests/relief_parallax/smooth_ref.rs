//! 与 `top/relief_smooth.wgsl` 同式的连续高度步进与软阴影参考实现。
use crate::common::{smoothstep, wgsl_const, HeightMips, Hit, RELIEF_WGSL, SMOOTH_WGSL};

pub fn sink_smooth_ref(
    mips: &HeightMips,
    uv: [f32; 2],
    d: [f32; 3],
    shrink: f32,
    wide: f32,
    cap: f32,
    soaks: bool,
) -> Hit {
    let depth = wgsl_const(RELIEF_WGSL, "RELIEF_DEPTH");
    let graze = wgsl_const(SMOOTH_WGSL, "SMOOTH_GRAZE");
    let denom = (-d[2]).max(graze);
    let go = [d[0] / denom, d[1] / denom];
    let most = depth * shrink;
    let lean = go[0].hypot(go[1]);
    let travel = lean * most;
    let level = mips.level_for(wide.max(travel / cap), 0);
    let texel = level.exp2() / mips.0[0].0 as f32;
    let steps = (travel / texel).clamp(6., cap);
    let pace = most / steps;
    let (mut z, mut prev, mut reads) = (0., 0., 1);
    let mut gap = mips.smooth_depth(uv[0], uv[1], level, depth) * shrink;
    let mut k = 0.;
    while k < steps && gap > 0. {
        let next = (z + pace).min(most);
        let at = [uv[0] + go[0] * next, uv[1] + go[1] * next];
        let left = mips.smooth_depth(at[0], at[1], level, depth) * shrink - next;
        reads += 1;
        let drop = gap - left - (next - z);
        if left <= 0. {
            let t = gap / (gap - left).max(1e-6);
            z += (next - z) * t;
            let rise = prev + (drop - prev) * t;
            if rise > 0.7 * texel && !soaks {
                let back = z.min(1.3 * texel / lean.max(1e-6));
                let eff = z - back * smoothstep(0.7, 2., rise / texel);
                return Hit {
                    uv: [uv[0] + go[0] * eff, uv[1] + go[1] * eff],
                    wall: [0., 0.],
                    deep: z,
                    reads,
                };
            }
            break;
        }
        prev = drop;
        z = next;
        gap = left;
        k += 1.;
    }
    Hit {
        uv: [uv[0] + go[0] * z, uv[1] + go[1] * z],
        wall: [0., 0.],
        deep: z,
        reads,
    }
}

pub fn sun_smooth_ref(
    mips: &HeightMips,
    base: &Hit,
    l: [f32; 3],
    shrink: f32,
    wide: f32,
    cap: f32,
) -> (f32, usize) {
    if l[2] <= 0.01 || base.deep <= 0. {
        return (1., 0);
    }
    let depth = wgsl_const(RELIEF_WGSL, "RELIEF_DEPTH");
    let reach = wgsl_const(SMOOTH_WGSL, "SMOOTH_SUN_REACH");
    let slope = [l[0] / l[2], l[1] / l[2]];
    let lean = slope[0].hypot(slope[1]);
    let rise = (depth * shrink).min(reach / lean.max(1e-3));
    let first = rise / (cap * cap);
    if first + 0.003 >= base.deep {
        return (1., 0);
    }
    let (mut dark, mut reads, mut k) = (0f32, 0usize, 1.);
    while k <= cap {
        let up = first * k * k;
        let width = 0.012 + lean * up * 0.08;
        if base.deep - up <= dark.max(0.25) * width {
            break;
        }
        let stride = lean * first * (2. * k - 1.);
        let at = [base.uv[0] + slope[0] * up, base.uv[1] + slope[1] * up];
        let ground =
            mips.smooth_depth(at[0], at[1], mips.level_for(wide.max(stride), 0), depth) * shrink;
        reads += 1;
        dark = dark.max((base.deep - up - ground) / width);
        if dark >= 1. {
            return (0., reads);
        }
        k += 1.;
    }
    (1. - smoothstep(0., 1., dark), reads)
}
