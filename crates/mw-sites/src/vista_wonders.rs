//! Tier 0 四座奇观的远景粗粒度 `CoarseBox` 剪影代理构建。
//!
//! 每座奇观输出 `6..=12` 个非退化 [`CoarseBox`]，全部严格裁剪到 `site.bounds` 内，
//! 零区块加载供单机 `mw-landmark` 地平线剪影使用。

use crate::sieve::PlannedSite;
use crate::vista::CoarseBox;
use crate::wonders::{WonderArchetype, WonderParams};

/// 为单座 Tier 0 奇观构建 `6..=12` 个远景剪影包围盒。
pub(crate) fn wonder_silhouette(
    site: &PlannedSite,
    clamp_box: impl Fn([i64; 3], [i64; 3], u8) -> CoarseBox,
) -> Vec<CoarseBox> {
    let [ax, ay, az] = site.anchor;
    match WonderArchetype::from_u16(site.archetype) {
        Some(WonderArchetype::CavernCitadel) => vec![
            clamp_box([ax - 9, 22, az - 9], [ax + 9, 36, az + 9], 0),
            clamp_box([ax - 6, 37, az - 6], [ax + 6, 40, az + 6], 3),
            clamp_box([ax - 28, 22, az - 28], [ax - 22, 28, az + 28], 1),
            clamp_box([ax + 22, 22, az - 28], [ax + 28, 28, az + 28], 1),
            clamp_box([ax - 22, 22, az - 28], [ax + 22, 28, az - 22], 1),
            clamp_box([ax - 22, 22, az + 22], [ax + 22, 28, az + 28], 1),
            clamp_box([ax + 9, 21, az - 2], [ax + 22, 23, az + 2], 4),
            clamp_box([ax - 22, 21, az - 2], [ax - 9, 23, az + 2], 4),
        ],
        Some(WonderArchetype::WindcarvedArch) => {
            let p = WonderParams::from_site_id(site.id, WonderArchetype::WindcarvedArch);
            let bx = |u0: i64, y0: i64, v0: i64, u1: i64, y1: i64, v1: i64, sh: u8| {
                if p.along_z {
                    clamp_box([ax + v0, ay + y0, az + u0], [ax + v1, ay + y1, az + u1], sh)
                } else {
                    clamp_box([ax + u0, ay + y0, az + v0], [ax + u1, ay + y1, az + v1], sh)
                }
            };
            vec![
                bx(-21, -4, -5, -13, 22, 5, 0),
                bx(13, -4, -5, 21, 22, 5, 0),
                bx(-14, 21, -4, 14, 30, 4, 0),
                bx(-12, 9, -2, 12, 11, 2, 2),
                bx(-12, 16, -2, 12, 18, 2, 2),
                bx(-8, 12, 3, -7, 19, 4, 6),
                bx(7, 12, 3, 8, 19, 4, 6),
            ]
        }
        Some(WonderArchetype::ResonanceRing) => vec![
            clamp_box([ax - 11, ay - 2, az - 11], [ax + 11, ay, az + 11], 0),
            clamp_box([ax - 6, ay - 10, az - 6], [ax + 6, ay - 4, az + 6], 7),
            clamp_box([ax + 12, ay - 1, az - 1], [ax + 14, ay + 12, az + 1], 1),
            clamp_box([ax - 14, ay - 1, az - 1], [ax - 12, ay + 12, az + 1], 1),
            clamp_box([ax - 1, ay - 1, az + 12], [ax + 1, ay + 12, az + 14], 1),
            clamp_box([ax - 1, ay - 1, az - 14], [ax + 1, ay + 12, az - 12], 1),
            clamp_box([ax + 15, ay - 1, az - 1], [ax + 17, ay + 2, az + 1], 4),
            clamp_box([ax - 17, ay - 1, az - 1], [ax - 15, ay + 2, az + 1], 4),
        ],
        Some(WonderArchetype::RiftObelisk) => vec![
            clamp_box([ax - 8, ay - 3, az - 8], [ax + 8, ay, az + 8], 7),
            clamp_box([ax - 6, ay + 1, az - 6], [ax + 6, ay + 2, az + 6], 0),
            clamp_box([ax - 4, ay + 2, az - 4], [ax + 4, ay + 3, az + 4], 7),
            clamp_box([ax - 7, ay + 1, az - 7], [ax - 5, ay + 10, az - 5], 0),
            clamp_box([ax + 5, ay + 1, az - 7], [ax + 7, ay + 10, az - 5], 0),
            clamp_box([ax - 7, ay + 1, az + 5], [ax - 5, ay + 10, az + 7], 0),
            clamp_box([ax + 5, ay + 1, az + 5], [ax + 7, ay + 10, az + 7], 0),
            clamp_box([ax - 2, ay + 4, az - 2], [ax + 2, ay + 13, az + 2], 7),
            clamp_box([ax - 1, ay + 14, az - 1], [ax + 1, ay + 18, az + 1], 5),
            clamp_box([ax - 1, ay + 19, az - 1], [ax + 1, ay + 31, az + 1], 7),
        ],
        None => vec![
            clamp_box([ax - 6, ay - 2, az - 6], [ax + 6, ay, az + 6], 0),
            clamp_box([ax - 5, ay + 1, az - 5], [ax + 5, ay + 6, az + 5], 1),
            clamp_box([ax - 4, ay + 7, az - 4], [ax + 4, ay + 12, az + 4], 2),
            clamp_box([ax - 3, ay + 13, az - 3], [ax + 3, ay + 16, az + 3], 3),
            clamp_box([ax - 2, ay + 17, az - 2], [ax + 2, ay + 20, az + 2], 4),
            clamp_box([ax - 1, ay + 21, az - 1], [ax + 1, ay + 24, az + 1], 5),
        ],
    }
}
