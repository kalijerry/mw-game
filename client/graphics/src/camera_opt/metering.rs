//! 6 种测光区域权重、直方图截尾测光以及圆偏振镜 Fresnel 衰减参考函数。

use super::exposure::MeterMode;

const HIST_BINS: usize = 32;
const HIST_LOG_MIN: f32 = -10.0;
const HIST_LOG_MAX: f32 = 6.0;
const HIST_FLOOR_BINS: usize = 4;
const WATER_IOR: f32 = 1.333;

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 按测光模式、归一化画面坐标 `uv` 和对数亮度 `log2(luma)` 计算采样权重。
pub fn meter_weight(mode: MeterMode, uv: [f32; 2], log_luma: f32) -> f32 {
    let dx = uv[0] - 0.5;
    let dy = uv[1] - 0.5;
    let d2 = dx * dx + dy * dy;
    let r = d2.sqrt();
    match mode {
        MeterMode::Evaluative => {
            let zone = 0.65 + 0.55 * (-d2 / 0.16).exp();
            let high = 1.0 - 0.45 * smoothstep(2.0, 5.0, log_luma);
            let dark = 1.0 - 0.35 * smoothstep(-6.0, -9.0, log_luma);
            (zone * high * dark).max(0.05)
        }
        MeterMode::Average => 1.0,
        MeterMode::CenterWeighted => 0.2 + 0.8 * (-d2 / 0.12).exp(),
        MeterMode::Partial => {
            if r <= 0.18 {
                1.0
            } else {
                0.0
            }
        }
        MeterMode::Spot => {
            if r <= 0.06 {
                1.0
            } else {
                0.0
            }
        }
        MeterMode::HighlightWeighted => 0.08 + 0.92 * smoothstep(-2.0, 2.0, log_luma),
    }
}

/// 对 `(log2_luma, weight)` 样本执行 32 桶对数直方图截尾测光，抵抗极端太阳与大面积黑墙。
pub fn histogram_luma(samples: &[(f32, f32)]) -> f32 {
    let mut bins = [0.0f32; HIST_BINS];
    let span = HIST_LOG_MAX - HIST_LOG_MIN;
    let mut total = 0.0f32;
    let mut floor_sum = 0.0f32;
    for &(log_l, w) in samples {
        if w <= 0.0 {
            continue;
        }
        let pos = ((log_l - HIST_LOG_MIN) / span).clamp(0.0, 0.9999);
        let idx = (pos * HIST_BINS as f32) as usize;
        bins[idx] += w;
        total += w;
        if idx < HIST_FLOOR_BINS {
            floor_sum += w;
        }
    }
    if total <= 1e-6 {
        return 0.18;
    }
    let non_floor = total - floor_sum;
    // 若画面存在至少 15% 的有效中亮/暗部区域，将大片极黑墙（< -8 EV）权重限制在总量的 10%。
    if non_floor >= 0.15 * total && floor_sum > non_floor * (0.10 / 0.90) {
        let scale = (non_floor * (0.10 / 0.90)) / floor_sum;
        for b in &mut bins[..HIST_FLOOR_BINS] {
            *b *= scale;
        }
        total = non_floor + non_floor * (0.10 / 0.90);
    }
    let lo_cut = total * 0.15;
    let hi_cut = total * 0.92;
    let mut acc = 0.0f32;
    let mut wsum = 0.0f32;
    let mut lsum = 0.0f32;
    let bin_w = span / HIST_BINS as f32;
    for (i, &bw) in bins.iter().enumerate() {
        let start = acc;
        let end = acc + bw;
        acc = end;
        let keep_lo = start.max(lo_cut);
        let keep_hi = end.min(hi_cut);
        let keep = (keep_hi - keep_lo).max(0.0);
        if keep > 0.0 {
            let center = HIST_LOG_MIN + (i as f32 + 0.5) * bin_w;
            lsum += center * keep;
            wsum += keep;
        }
    }
    if wsum <= 1e-6 {
        0.18
    } else {
        (lsum / wsum).exp2()
    }
}

/// 圆偏振镜（C-PL）按入射余弦与旋转角度衰减水面/湿地偏振反光的倍率。
///
/// 关闭时返回 `1.0`；在布鲁斯特角附近、旋转至 `90°` 时最多抑制 92% 的 s 偏振反光。
pub fn cpl_reflect_factor(cos_theta: f32, cpl_enabled: bool, cpl_angle_deg: f32) -> f32 {
    if !cpl_enabled {
        return 1.0;
    }
    let c = cos_theta.clamp(0.0, 1.0);
    let sin_t2 = (1.0 - c * c) / (WATER_IOR * WATER_IOR);
    let cos_t = (1.0 - sin_t2).max(0.0).sqrt();
    let rs = (c - WATER_IOR * cos_t) / (c + WATER_IOR * cos_t).max(1e-4);
    let rp = (cos_t - WATER_IOR * c) / (cos_t + WATER_IOR * c).max(1e-4);
    let rs2 = rs * rs;
    let rp2 = rp * rp;
    let pol = ((rs2 - rp2) / (rs2 + rp2).max(1e-5)).clamp(0.0, 1.0);
    let s = cpl_angle_deg.clamp(0.0, 180.0).to_radians().sin();
    1.0 - 0.92 * (s * s) * pol
}
