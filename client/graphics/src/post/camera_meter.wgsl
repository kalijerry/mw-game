// 物理相机 6 种测光、32 桶对数直方图截尾测光与 M/P/A/S 曝光三角求解（从 post.wgsl 拆出）。
const CAMERA_REF_EV = 10.;
const TARGET_MID_LUMA = 0.18;
const HIST_LOG_MIN = -10.;
const HIST_LOG_MAX = 6.;

fn cam_weight(mode: u32, uv: vec2<f32>, log_l: f32) -> f32 {
    let d = uv - 0.5;
    let d2 = dot(d, d);
    let r = sqrt(d2);
    if mode == 1u { return 1.; }
    if mode == 2u { return 0.2 + 0.8 * exp(-d2 / 0.12); }
    if mode == 3u { return select(0., 1., r <= 0.18); }
    if mode == 4u { return select(0., 1., r <= 0.06); }
    if mode == 5u { return 0.08 + 0.92 * smoothstep(-2., 2., log_l); }
    let zone = 0.65 + 0.55 * exp(-d2 / 0.16);
    let hi = 1. - 0.45 * smoothstep(2., 5., log_l);
    let lo = 1. - 0.35 * smoothstep(-6., -9., log_l);
    return max(zone * hi * lo, 0.05);
}

fn meter_average(mode: u32, use_hist: bool) -> f32 {
    var bins: array<f32, 32>;
    for (var i = 0; i < 32; i++) { bins[i] = 0.; }
    var level = 0.;
    var weight = 0.;
    var floor_sum = 0.;
    let span = HIST_LOG_MAX - HIST_LOG_MIN;
    for (var y = 0; y < 16; y++) {
        for (var x = 0; x < 16; x++) {
            let uv = (vec2(f32(x), f32(y)) + 0.5) / 16.;
            let log_l = textureSampleLevel(image, smooth_sampler, uv, 0.).a;
            let w = cam_weight(mode, uv, log_l);
            if w <= 0. { continue; }
            level += log_l * w;
            weight += w;
            if use_hist {
                let pos = clamp((log_l - HIST_LOG_MIN) / span, 0., 0.9999);
                let idx = u32(pos * 32.);
                bins[idx] += w;
                if idx < 4u { floor_sum += w; }
            }
        }
    }
    if weight <= 1e-6 { return TARGET_MID_LUMA; }
    if !use_hist { return exp2(level / weight); }
    var total = weight;
    let non_floor = total - floor_sum;
    if non_floor >= 0.15 * total && floor_sum > non_floor * (0.10 / 0.90) {
        let keep_floor = non_floor * (0.10 / 0.90);
        let scale = keep_floor / floor_sum;
        for (var i = 0u; i < 4u; i++) { bins[i] *= scale; }
        total = non_floor + keep_floor;
    }
    let lo_cut = total * 0.15;
    let hi_cut = total * 0.92;
    var acc = 0.;
    var wsum = 0.;
    var lsum = 0.;
    let bin_w = span / 32.;
    for (var i = 0u; i < 32u; i++) {
        let bw = bins[i];
        let keep = max(min(acc + bw, hi_cut) - max(acc, lo_cut), 0.);
        acc += bw;
        if keep > 0. {
            lsum += (HIST_LOG_MIN + (f32(i) + 0.5) * bin_w) * keep;
            wsum += keep;
        }
    }
    return select(TARGET_MID_LUMA, exp2(lsum / wsum), wsum > 1e-6);
}

fn solve_camera(avg: f32, cam_mode: u32, auto_iso: bool) -> f32 {
    let ev_scene = CAMERA_REF_EV + log2(max(avg, 1e-5) / TARGET_MID_LUMA) - look.ev_comp;
    let ev_pow = exp2(ev_scene - look.nd_cpl_stops);
    var n = look.aperture;
    var t = look.shutter;
    var iso = look.iso;
    if cam_mode == 2u {
        n = clamp(exp2((ev_scene - look.nd_cpl_stops - 6.) * 0.25), 1.4, 16.);
        iso = clamp(100., 25., look.auto_iso_max);
        t = (n * n * 100.) / max(iso * ev_pow, 1e-9);
        if t > look.min_shutter {
            t = look.min_shutter;
            iso = clamp((n * n * 100.) / max(t * ev_pow, 1e-9), 25., look.auto_iso_max);
        } else { t = clamp(t, 1. / 8000., 30.); }
    } else if cam_mode == 3u {
        iso = select(look.iso, min(100., look.auto_iso_max), auto_iso);
        t = (n * n * 100.) / max(iso * ev_pow, 1e-9);
        if auto_iso && t > look.min_shutter {
            t = look.min_shutter;
            iso = clamp((n * n * 100.) / max(t * ev_pow, 1e-9), 25., look.auto_iso_max);
        } else { t = clamp(t, 1. / 8000., 30.); }
    } else if cam_mode == 4u {
        iso = select(look.iso, min(100., look.auto_iso_max), auto_iso);
        let n_raw = sqrt(max(ev_pow * t * iso / 100., 1e-6));
        n = clamp(n_raw, 1., 32.);
        if auto_iso && (n_raw < 1. || n_raw > 32.) {
            iso = clamp((n * n * 100.) / max(t * ev_pow, 1e-9), 25., look.auto_iso_max);
        }
    } else if auto_iso {
        iso = clamp((n * n * 100.) / max(t * ev_pow, 1e-9), 25., look.auto_iso_max);
    }
    let ev_cam = log2((n * n * 100.) / max(t * iso, 1e-9));
    let fixed = cam_mode == 1u && !auto_iso;
    return exp2(CAMERA_REF_EV - ev_cam - select(look.nd_cpl_stops, 0., fixed));
}
