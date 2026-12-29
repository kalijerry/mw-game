//! 离线单精度模型中的 `mirrored` 与采样计数对照逻辑。
use super::model::{
    mix, mix3, smoothstep, Buffer, Config, Counts, Outcome, RayIn, BLUNT, BRUSHED, FAINT, MATTE,
    MIRROR_FRESH, SEEK_FAR, SEEK_ROUGH, SOAKED_SEEK,
};
use super::seek::seek;

fn sample_far(r: &RayIn, c: &mut Counts) -> [f32; 3] {
    c.mirror_map += 1;
    let mut far = [0.25, 0.45, 0.78];
    if r.rough < 0.16 && r.ray_y > 0.02 {
        c.cloud_steps += 10;
        let blend = 0.35 * (1.0 - smoothstep(0.1, 0.16, r.rough));
        far = mix3(far, [0.9, 0.85, 0.8], blend);
    }
    far
}

pub fn run_mirrored(buf: &Buffer, cfg: &Config, r: &RayIn, opt: bool) -> Outcome {
    let mut c = Counts::default();
    let around = [0.18, 0.20, 0.24];
    let mut brushed = false;
    let mut far = if opt { [0.0; 3] } else { sample_far(r, &mut c) };
    let rough_cap = SEEK_ROUGH + SOAKED_SEEK * cfg.soaked_ground;
    let mut sure = 1.0 - smoothstep(rough_cap * 0.6, rough_cap, r.rough);
    if cfg.tracing_steps > 0.0 {
        sure = mix(sure, smoothstep(MATTE, 1.0, sure), r.metal);
    }
    let mut hit = [0.0f32; 4];
    if sure > 0.0 {
        let finds_mover = cfg.tracing_steps > 0.0 && cfg.planar_z == 0.0;
        let mut limit = SEEK_FAR * 2.0;
        if finds_mover {
            c.mover_ahead += 1;
            if cfg.has_movers {
                if cfg.mover_brushed {
                    brushed = true;
                }
                if let Some(t) = cfg.mover_hit_t {
                    limit = t;
                }
            }
        }
        if !opt || cfg.seek_steps > 0 {
            if cfg.soaked_ground > 0.0 && r.rough > SEEK_ROUGH * 0.6 {
                for k in 0..cfg.soaked_rays {
                    c.scattered += 1;
                    let mut ray = *r;
                    ray.screen_du += k as f32 * 0.004;
                    let one = seek(buf, cfg, &ray, limit, opt, &mut c);
                    for i in 0..3 {
                        hit[i] += one[i] * one[3] / cfg.soaked_rays as f32;
                    }
                    hit[3] += one[3] / cfg.soaked_rays as f32;
                }
                let denom = hit[3].max(1e-4);
                hit = [hit[0] / denom, hit[1] / denom, hit[2] / denom, hit[3]];
            } else {
                hit = seek(buf, cfg, r, limit, opt, &mut c);
            }
        }
    }
    let hit_mix = hit[3] * sure;
    let mut trust = 1.0 - smoothstep(cfg.tracing_rough * 0.6, cfg.tracing_rough, r.rough);
    let check_trace =
        cfg.tracing_steps > 0.0 && trust > 0.0 && hit_mix < 0.99 && cfg.planar_z == 0.0;
    let mut gloss_top = -1.0f32;
    let gloss_val = 0.04 + 0.5 * r.metal + (1.0 - r.rough) * 0.1 * 0.8;
    if (check_trace || !opt) && r.thin > 0.0 {
        c.gloss += 1;
        gloss_top = gloss_val;
        trust *= smoothstep(FAINT, FAINT * 2.0, trust * gloss_top);
    }
    let (mut known, mut tr_light, mut tr_open) = (0.0, [0.0; 3], 0.0);
    if check_trace && trust > 0.0 {
        let alpha = r.rough * r.rough * BRUSHED * smoothstep(0.1, 0.25, r.rough);
        c.scattered += 1;
        if !opt || alpha > 0.0 {
            c.scattered += 1;
        }
        tr_light = cfg.trace_light;
        tr_open = cfg.trace_open;
        known = trust * (cfg.trace_found + tr_open);
    }
    let mut mirror_wary = 0.0;
    if brushed {
        if !opt || gloss_top < 0.0 {
            c.gloss += 1;
            gloss_top = gloss_val;
        }
        mirror_wary = MIRROR_FRESH * smoothstep(0.03, 0.12, gloss_top);
    }
    let blunt = BLUNT * r.metal * smoothstep(0.1, 0.25, r.rough);
    if opt && hit_mix >= 1.0 {
        return Outcome {
            color: mix3([hit[0], hit[1], hit[2]], around, blunt),
            mirror_wary,
            counts: c,
        };
    }
    let sky_weight = r.sky * r.sky * r.ao;
    if opt && ((sky_weight > 0.0 && known != 1.0) || (tr_open > 0.0 && trust > 0.0)) {
        far = sample_far(r, &mut c);
    }
    let base = mix3(around.map(|v| v * 0.5), far, sky_weight);
    let seen =
        [0, 1, 2].map(|i| base[i] * (1.0 - known) + (tr_light[i] + far[i] * tr_open) * trust);
    let color = mix3(mix3(seen, [hit[0], hit[1], hit[2]], hit_mix), around, blunt);
    Outcome {
        color,
        mirror_wary,
        counts: c,
    }
}
