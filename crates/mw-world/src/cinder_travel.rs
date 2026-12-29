//! 炽隙维度跨维传送、重生锚与磁石绑定的纯底座规则。
//!
//! 本模块不依赖图形、线程或墙钟时间；所有世界格坐标统一使用 64 位 [`Coord`]，
//! 水平缩放与距离比较使用检查算术和 `i128`/`u128`，避免负坐标与极端坐标溢出。

mod anchor;

pub use anchor::{
    AnchorChargeOutcome, AnchorUseOutcome, CompassReading, LodestoneBinding, RespawnAnchorState,
    RESPAWN_ANCHOR_EXPLOSION_POWER, RESPAWN_ANCHOR_MAX_CHARGE,
};

use crate::coords::{BlockPos, Coord, HORIZONTAL_LIMIT};

/// 主世界与炽隙之间的水平坐标比例。
pub const CINDER_HORIZONTAL_SCALE: Coord = 8;
/// 目标为主世界时，传送门水平检索半径（格）。
pub const PORTAL_SEARCH_RADIUS_OVERWORLD: Coord = 128;
/// 目标为炽隙时，传送门水平检索半径（格）。
pub const PORTAL_SEARCH_RADIUS_CINDER: Coord = 16;

/// 维度标识（用于跨维传送门配对、重生锚规则与磁石绑定）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TravelDimension {
    /// 主世界。
    Overworld,
    /// 炽隙维度。
    CinderRift,
    /// 其他维度。
    Other(u16),
}

/// 跨维传送门坐标换算错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PortalCoordError {
    /// 乘以缩放系数后超出 64 位坐标范围。
    Overflow,
    /// 涉及不支持 1:8 换算的维度。
    UnsupportedDimension,
}

/// 将水平坐标 `(x, z)` 按主世界 <-> 炽隙 1:8 规则换算。
///
/// 负坐标使用 `div_euclid` 向下取整；放大时使用 `checked_mul` 显式报告溢出。
pub fn scale_portal_horizontal(
    from: TravelDimension,
    to: TravelDimension,
    x: Coord,
    z: Coord,
) -> Result<(Coord, Coord), PortalCoordError> {
    if from == to {
        return Ok((x, z));
    }
    match (from, to) {
        (TravelDimension::Overworld, TravelDimension::CinderRift) => Ok((
            x.div_euclid(CINDER_HORIZONTAL_SCALE),
            z.div_euclid(CINDER_HORIZONTAL_SCALE),
        )),
        (TravelDimension::CinderRift, TravelDimension::Overworld) => Ok((
            x.checked_mul(CINDER_HORIZONTAL_SCALE)
                .ok_or(PortalCoordError::Overflow)?,
            z.checked_mul(CINDER_HORIZONTAL_SCALE)
                .ok_or(PortalCoordError::Overflow)?,
        )),
        _ => Err(PortalCoordError::UnsupportedDimension),
    }
}

/// 将方块坐标的水平分量按 1:8 规则换算并饱和钳制至 [`HORIZONTAL_LIMIT`]。
pub fn scale_portal_pos_saturating(
    from: TravelDimension,
    to: TravelDimension,
    pos: BlockPos,
) -> Option<BlockPos> {
    if from == to {
        return Some(pos);
    }
    let (x, z) = match (from, to) {
        (TravelDimension::Overworld, TravelDimension::CinderRift) => (
            pos.x.div_euclid(CINDER_HORIZONTAL_SCALE),
            pos.z.div_euclid(CINDER_HORIZONTAL_SCALE),
        ),
        (TravelDimension::CinderRift, TravelDimension::Overworld) => (
            pos.x
                .saturating_mul(CINDER_HORIZONTAL_SCALE)
                .clamp(-HORIZONTAL_LIMIT, HORIZONTAL_LIMIT),
            pos.z
                .saturating_mul(CINDER_HORIZONTAL_SCALE)
                .clamp(-HORIZONTAL_LIMIT, HORIZONTAL_LIMIT),
        ),
        _ => return None,
    };
    Some(BlockPos::new(x, pos.y, z))
}

/// 返回目标维度对应的默认传送门水平检索半径（格）。
pub const fn portal_search_radius(dest: TravelDimension) -> Coord {
    match dest {
        TravelDimension::CinderRift => PORTAL_SEARCH_RADIUS_CINDER,
        TravelDimension::Overworld | TravelDimension::Other(_) => PORTAL_SEARCH_RADIUS_OVERWORLD,
    }
}

/// 在水平检索半径内用 `i128` 差值与 `u128` 平方距离选出距离 `target` 最近的候选传送门。
///
/// 距离相同时按 `(x, y, z)` 字典序取最小者以保证确定性。
pub fn find_nearest_portal(
    target: BlockPos,
    candidates: &[BlockPos],
    horizontal_radius: Coord,
) -> Option<BlockPos> {
    if horizontal_radius < 0 {
        return None;
    }
    let limit = i128::from(horizontal_radius);
    let mut best: Option<(u128, BlockPos)> = None;
    for &cand in candidates {
        let dx = i128::from(cand.x) - i128::from(target.x);
        let dz = i128::from(cand.z) - i128::from(target.z);
        if dx.abs() > limit || dz.abs() > limit {
            continue;
        }
        let dy = i128::from(cand.y) - i128::from(target.y);
        let dist_sq = sq_u128(dx)
            .saturating_add(sq_u128(dy))
            .saturating_add(sq_u128(dz));
        let replace = match best {
            None => true,
            Some((bd, bp)) => {
                dist_sq < bd || (dist_sq == bd && (cand.x, cand.y, cand.z) < (bp.x, bp.y, bp.z))
            }
        };
        if replace {
            best = Some((dist_sq, cand));
        }
    }
    best.map(|(_, pos)| pos)
}

#[inline]
pub(crate) fn sq_u128(v: i128) -> u128 {
    let a = v.unsigned_abs();
    a.saturating_mul(a)
}
