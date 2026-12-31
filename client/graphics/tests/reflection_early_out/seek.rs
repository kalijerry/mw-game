//! 离线单精度模型中的屏幕空间步进 `seek` 与像素缓存对照。
use super::model::{
    clamp_px, lit_at, project, smoothstep, Buffer, Config, Counts, RayIn, GRAZE, SEEK_FAR,
};

#[derive(Clone, Copy)]
struct Tap {
    p: [i32; 2],
    d: f32,
}

#[derive(Clone, Copy)]
struct Cached {
    p: [i32; 2],
    lit: [f32; 4],
    shape: [f32; 4],
    is_mover: bool,
}

fn read_pixel(buf: &Buffer, p: [i32; 2], c: &mut Counts) -> Cached {
    let px = buf.at(p);
    c.light += 1;
    let shape = if px.lit[3] <= 0.0 {
        c.shape += 1;
        px.shape
    } else {
        [0.0; 4]
    };
    Cached {
        p,
        lit: px.lit,
        shape,
        is_mover: px.is_mover,
    }
}

pub(super) fn seek(
    buf: &Buffer,
    cfg: &Config,
    r: &RayIn,
    limit: f32,
    opt: bool,
    c: &mut Counts,
) -> [f32; 4] {
    if cfg.seek_steps == 0 {
        return [0.0; 4];
    }
    let mut low = 0.0f32;
    let mut in_front = true;
    let mut hiding = 1e6f32;
    let mut prev = Tap {
        p: [-1, -1],
        d: 0.0,
    };
    let mut grazed = [0.0f32; 4];
    let mut grazed_px: Option<Cached> = None;
    let mut k = 0;
    while k < cfg.seek_steps {
        if cfg.hiz && super::hiz::can_skip(buf, cfg, r, k, limit) {
            c.skipped += 3;
            k += 3;
        }
        let part = (k as f32 + 0.7) / cfg.seek_steps as f32;
        let high = (0.06 + SEEK_FAR * part * part).min(limit);
        let s = project(r, high);
        if s[2] < 0.05 || s[0] <= 0.0 || s[0] >= 1.0 || s[1] <= 0.0 || s[1] >= 1.0 {
            break;
        }
        let ps = clamp_px(buf, [s[0], s[1]]);
        let tap = if opt && ps == prev.p {
            prev
        } else {
            c.depth += 1;
            Tap {
                p: ps,
                d: buf.at(ps).depth,
            }
        };
        let behind = s[2] > tap.d;
        if behind && in_front {
            let (mut near, mut far) = (low, high);
            let (mut near_t, mut far_t) = (prev, tap);
            let mut hit = [s[0], s[1], s[2], tap.d];
            for _ in 0..6 {
                let half = (near + far) * 0.5;
                let q = project(r, half);
                let pq = clamp_px(buf, [q[0], q[1]]);
                let qt = if opt && pq == near_t.p {
                    near_t
                } else if opt && pq == far_t.p {
                    far_t
                } else {
                    c.depth += 1;
                    Tap {
                        p: pq,
                        d: buf.at(pq).depth,
                    }
                };
                if q[2] > qt.d {
                    far = half;
                    far_t = qt;
                    hit = [q[0], q[1], q[2], qt.d];
                } else {
                    near = half;
                    near_t = qt;
                }
            }
            if hit[0] <= 0.0 || hit[0] >= 1.0 || hit[1] <= 0.0 || hit[1] >= 1.0 {
                break;
            }
            let past = hit[2] - far_t.d;
            let thick = 0.12 + (far - near) * 2.0 + hit[2] * 0.006;
            let edge = hit[0].min(1.0 - hit[0]).min(hit[1].min(1.0 - hit[1]));
            let sure = smoothstep(0.0, 0.08, edge) * (1.0 - smoothstep(0.7, 1.0, far / SEEK_FAR));
            let spread = (high - low - 0.6).max(0.0) * GRAZE + 1e-4;
            let close = sure * (1.0 - smoothstep(0.0, spread, past - thick));
            let is_hit = past < thick;
            let overwritten = opt
                && !is_hit
                && cfg.soaked_ground > 0.0
                && high < limit
                && tap.d > hiding + 1.0
                && close <= 0.9;
            if (is_hit || close > grazed[2]) && !overwritten {
                let px = read_pixel(buf, far_t.p, c);
                let facing = px.lit[3] > 0.0 || px.shape[2] <= 0.2;
                let blocked = if facing && cfg.has_movers {
                    c.on_mover += 1;
                    px.is_mover
                } else {
                    false
                };
                if facing && !blocked {
                    if is_hit {
                        let col = lit_at(buf, px.p, px.lit, px.shape, opt, c);
                        return [col[0], col[1], col[2], sure];
                    }
                    grazed = [hit[0], hit[1], close, hit[3]];
                    grazed_px = Some(px);
                }
            }
        }
        if high >= limit {
            break;
        }
        if cfg.soaked_ground > 0.0 && behind && (tap.d > hiding + 1.0 || grazed[2] <= 0.0) {
            grazed = [s[0], s[1], grazed[2].max(0.9), tap.d];
            grazed_px = None;
        }
        hiding = tap.d;
        prev = tap;
        in_front = !behind;
        low = high;
        k += 1;
    }
    if grazed[2] <= 0.0 {
        return [0.0; 4];
    }
    let px = match (opt, grazed_px) {
        (true, Some(cached)) => cached,
        _ => read_pixel(buf, clamp_px(buf, [grazed[0], grazed[1]]), c),
    };
    let col = lit_at(buf, px.p, px.lit, px.shape, opt, c);
    [col[0], col[1], col[2], grazed[2]]
}
