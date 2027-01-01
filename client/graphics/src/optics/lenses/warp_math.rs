//! 畸变曲线（桶形/枕形/波浪）、等距/正射鱼眼投影及 Halton 低差异抖动参考函数。
//!
//! 与 `client/graphics/src/post/warp/warp.wgsl` 保持逐项一致。

use super::{FisheyeCrop, FisheyeKind, ResolvedLens};

/// 径向畸变反向采样倍率：`k1 < 0`（桶形）放大采样半径，`k1 > 0`（枕形）缩小采样半径。
pub fn radial_factor(r2: f32, k1: f32, k2: f32, k3: f32) -> f32 {
    let r4 = r2 * r2;
    let r6 = r4 * r2;
    (1.0 - k1 * r2 - k2 * r4 - k3 * r6).max(0.2)
}

/// 保持桶形畸变画面四角不采样出界的缩放系数；枕形保持 `1.0`。
pub fn radial_fit_scale(aspect: f32, k1: f32, k2: f32, k3: f32) -> f32 {
    let edge_x = radial_factor(aspect * aspect, k1, k2, k3);
    let edge_y = radial_factor(1.0, k1, k2, k3);
    let corner = radial_factor(aspect * aspect + 1.0, k1, k2, k3);
    let most = edge_x.max(edge_y).max(corner).max(1.0);
    1.0 / most
}

/// 把目标画面 UV 映射到源直线投影 UV；越界（如匹配横宽正射鱼眼四角）返回 `None`。
pub fn warp_uv(
    uv: [f32; 2],
    aspect: f32,
    tan_half_fovy: f32,
    lens: &ResolvedLens,
    crop: FisheyeCrop,
    channel_ca_sign: f32,
) -> Option<[f32; 2]> {
    let aspect = aspect.max(1e-3);
    let tan_half = tan_half_fovy.max(1e-3);
    let px = (uv[0] - 0.5) * 2.0 * aspect;
    let py = (uv[1] - 0.5) * 2.0;
    let r2 = px * px + py * py;
    let r = r2.sqrt();
    let ca = 1.0 + lens.lateral_ca * channel_ca_sign * r2.min(4.0);
    let (qx, qy) = match lens.fisheye {
        FisheyeKind::None => {
            let fit = radial_fit_scale(aspect, lens.k1, lens.k2, lens.k3);
            let f = radial_factor(r2, lens.k1, lens.k2, lens.k3) * fit * ca;
            (px * f, py * f)
        }
        kind => {
            let r_ref = match crop {
                FisheyeCrop::FillCorners => (aspect * aspect + 1.0).sqrt(),
                FisheyeCrop::MatchWidth => aspect,
            };
            let s = r / r_ref.max(1e-4);
            let theta_max = (r_ref * tan_half).atan().min(1.48);
            let tan_max = theta_max.tan().max(1e-4);
            let theta = match kind {
                FisheyeKind::Equidistant => s * theta_max,
                FisheyeKind::Orthographic => {
                    if s > 1.0 {
                        return None;
                    }
                    s.asin() * (theta_max / std::f32::consts::FRAC_PI_2)
                }
                FisheyeKind::None => unreachable!(),
            };
            if theta >= 1.50 {
                return None;
            }
            let r_src = (theta.tan() / tan_max) * r_ref * ca;
            let scale = if r > 1e-6 { r_src / r } else { 1.0 };
            (px * scale, py * scale)
        }
    };
    let su = qx / (2.0 * aspect) + 0.5;
    let sv = qy / 2.0 + 0.5;
    if (0.0..=1.0).contains(&su) && (0.0..=1.0).contains(&sv) {
        Some([su, sv])
    } else {
        None
    }
}

fn halton_seq(mut index: u32, base: u32) -> f32 {
    let mut f = 1.0f32;
    let mut r = 0.0f32;
    let inv = 1.0 / base as f32;
    while index > 0 {
        f *= inv;
        r += f * (index % base) as f32;
        index /= base;
    }
    r
}

/// 生成 `[-0.5, 0.5]` 区间内的二维 Halton `(2, 3)` 亚像素抖动向量。
pub fn halton_jitter(frame: u32) -> [f32; 2] {
    let idx = (frame % 16) + 1;
    [halton_seq(idx, 2) - 0.5, halton_seq(idx, 3) - 0.5]
}
