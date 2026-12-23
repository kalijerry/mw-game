//! 纯整数、区块顺序无关的露天树冠/树干清理包络。
//!
//! 在 `SiteStage` 写入站点结构原语前（且早于 `bmax[1] >= oy` 早退判定），
//! 仅将包络内符合 `ctx.palette.is_tree(b)` 的自然原木与树叶替换为空气，
//! 确保露天庭院、奇观石环、高塔前庭与矿井入口不被 `TreeStage` 生成的树木遮挡，
//! 同时完整保留自然地形以及后续 `Pass::Shell`/`Pass::Fixtures` 写入的构筑物原木梁柱。
//!
//! 所有水平包络严格裁剪在 `site.bounds` XZ 范围内，以保证每个与 [`ClearCanopy`]
//! 相交的区块均必然命中 `site.overlaps_chunk_xz(ox, oz)`，从而严格维持区块顺序无关性。

use crate::dungeons::DungeonArchetype;
use crate::huts::HutArchetype;
use crate::plan::Tier;
use crate::sieve::PlannedSite;
use crate::wonders::WonderArchetype;
use mw_worldgen::access::SIZE;
use mw_worldgen::{ChunkAccess, GenCtx};

/// 露天清树包络的水平几何形状（世界整数坐标，含边界）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanopyShape {
    /// 闭区间轴对齐矩形 `[min_x..=max_x] × [min_z..=max_z]`。
    Rect {
        /// 最小世界 X 坐标（含）。
        min_x: i64,
        /// 最大世界 X 坐标（含）。
        max_x: i64,
        /// 最小世界 Z 坐标（含）。
        min_z: i64,
        /// 最大世界 Z 坐标（含）。
        max_z: i64,
    },
    /// 整数欧氏圆盘 `(x - cx)² + (z - cz)² <= radius²`。
    Disc {
        /// 圆心世界 X 坐标。
        cx: i64,
        /// 圆心世界 Z 坐标。
        cz: i64,
        /// 圆盘半径（非负格数）。
        radius: i64,
    },
}

impl CanopyShape {
    /// 判定给定水平世界坐标 `(x, z)` 是否落在形状内（含边界）。
    pub const fn contains_xz(self, x: i64, z: i64) -> bool {
        match self {
            Self::Rect {
                min_x,
                max_x,
                min_z,
                max_z,
            } => x >= min_x && x <= max_x && z >= min_z && z <= max_z,
            Self::Disc { cx, cz, radius } => {
                if radius < 0 {
                    return false;
                }
                let dx = (x as i128) - (cx as i128);
                let dz = (z as i128) - (cz as i128);
                let r = radius as i128;
                dx * dx + dz * dz <= r * r
            }
        }
    }

    /// 返回形状的外接水平闭区间 `(min_x, max_x, min_z, max_z)`。
    pub const fn bbox_xz(self) -> (i64, i64, i64, i64) {
        match self {
            Self::Rect {
                min_x,
                max_x,
                min_z,
                max_z,
            } => (min_x, max_x, min_z, max_z),
            Self::Disc { cx, cz, radius } => (
                cx.saturating_sub(radius),
                cx.saturating_add(radius),
                cz.saturating_sub(radius),
                cz.saturating_add(radius),
            ),
        }
    }
}

/// 单个站点的三维露天清树包络（含边界）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClearCanopy {
    /// 水平形状（严格包含于 `site.bounds` XZ）。
    pub shape: CanopyShape,
    /// 最低清理世界 Y 坐标（含，不低于 `1`）。
    pub min_y: i64,
    /// 最高清理世界 Y 坐标（含，不高于 `254`）。
    pub max_y: i64,
}

fn clamped_rect(
    min_x: i64,
    max_x: i64,
    min_z: i64,
    max_z: i64,
    bmin: [i64; 3],
    bmax: [i64; 3],
) -> CanopyShape {
    CanopyShape::Rect {
        min_x: min_x.max(bmin[0]),
        max_x: max_x.min(bmax[0]),
        min_z: min_z.max(bmin[2]),
        max_z: max_z.min(bmax[2]),
    }
}

fn clamped_disc(cx: i64, cz: i64, radius: i64, bmin: [i64; 3], bmax: [i64; 3]) -> CanopyShape {
    let max_r = (cx - bmin[0])
        .min(bmax[0] - cx)
        .min(cz - bmin[2])
        .min(bmax[2] - cz)
        .max(0);
    CanopyShape::Disc {
        cx,
        cz,
        radius: radius.min(max_r).max(0),
    }
}

/// 计算指定规划站点的露天清树包络；地下站点与宿主树屋返回 `None`。
///
/// 返回的水平包络始终严格裁剪至 `site.bounds` XZ 范围内。
pub fn clear_canopy_for_site(site: &PlannedSite) -> Option<ClearCanopy> {
    let [bmin, bmax] = site.bounds;
    let [ax, ay, az] = site.anchor;
    let full_rect = CanopyShape::Rect {
        min_x: bmin[0],
        max_x: bmax[0],
        min_z: bmin[2],
        max_z: bmax[2],
    };
    match site.tier {
        Tier::Village => Some(ClearCanopy {
            shape: full_rect,
            min_y: bmin[1].max(1),
            max_y: (bmax[1] + 24).min(254),
        }),
        Tier::Wonder => match WonderArchetype::from_u16(site.archetype)? {
            WonderArchetype::ResonanceRing => Some(ClearCanopy {
                shape: clamped_disc(ax, az, 18, bmin, bmax),
                min_y: (ay - 4).max(1),
                max_y: (bmax[1] + 24).min(254),
            }),
            WonderArchetype::WindcarvedArch => Some(ClearCanopy {
                shape: full_rect,
                min_y: (ay - 4).max(1),
                max_y: (bmax[1] + 24).min(254),
            }),
            WonderArchetype::RiftObelisk => Some(ClearCanopy {
                shape: clamped_disc(ax, az, 10, bmin, bmax),
                min_y: (ay - 4).max(1),
                max_y: (bmax[1] + 24).min(254),
            }),
            WonderArchetype::CavernCitadel => None,
        },
        Tier::Tower => Some(ClearCanopy {
            shape: full_rect,
            min_y: (ay - 4).max(1),
            max_y: (bmax[1] + 24).min(254),
        }),
        Tier::Outpost => match HutArchetype::from_u16(site.archetype)? {
            HutArchetype::CanopyWatch => None,
            _ => Some(ClearCanopy {
                shape: full_rect,
                min_y: bmin[1].max(1),
                max_y: (bmax[1] + 16).min(254),
            }),
        },
        Tier::Dungeon => match DungeonArchetype::from_u16(site.archetype)? {
            DungeonArchetype::ShaftMine => Some(ClearCanopy {
                shape: clamped_rect(ax - 5, ax + 5, az - 5, az + 7, bmin, bmax),
                min_y: (ay - 2).max(1),
                max_y: (ay + 22).min(254),
            }),
            _ => None,
        },
    }
}

/// 在单个区块内执行露天清树，仅将满足 `ctx.palette.is_tree(b)` 的自然树木替换为空气。
///
/// 不相交时以 `O(1)` 立即返回；绝不改动地形、水体或任何非树木方块。
pub fn clear_canopy_in_chunk(ctx: &GenCtx<'_>, clear: &ClearCanopy, chunk: &mut dyn ChunkAccess) {
    let (ox, oy, oz) = chunk.origin();
    let cy0 = oy.max(clear.min_y);
    let cy1 = (oy + SIZE - 1).min(clear.max_y);
    if cy0 > cy1 {
        return;
    }
    let (bx0, bx1, bz0, bz1) = clear.shape.bbox_xz();
    if matches!(clear.shape, CanopyShape::Disc { radius, .. } if radius < 0) {
        return;
    }
    let x0 = ox.max(bx0);
    let x1 = (ox + SIZE - 1).min(bx1);
    let z0 = oz.max(bz0);
    let z1 = (oz + SIZE - 1).min(bz1);
    if x0 > x1 || z0 > z1 {
        return;
    }
    let air = ctx.palette.air;
    for z in z0..=z1 {
        for x in x0..=x1 {
            if !clear.shape.contains_xz(x, z) {
                continue;
            }
            for y in cy0..=cy1 {
                if let Some(b) = chunk.get(x, y, z) {
                    if ctx.palette.is_tree(b) {
                        chunk.set(x, y, z, air);
                    }
                }
            }
        }
    }
}
