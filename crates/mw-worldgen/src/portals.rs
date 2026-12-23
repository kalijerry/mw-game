//! 6 类地表入口契约与固定 `CELL + REACH` 枚举/解封工具（盐值段 `0xF00..=0xF15`，`version = 2`）。

use crate::generator::GenCtx;
use crate::hash::{below, hash2_versioned};
use crate::province::LandformProvince;

/// 生成器 `v2` 入口专用的散列版本。
const PORTAL_VERSION: u32 = 2;

/// 盐值：天坑位置。
pub const SALT_PORTAL_SINK_POS: u32 = 0xF00;
/// 盐值：天坑参数。
pub const SALT_PORTAL_SINK_PRM: u32 = 0xF01;
/// 盐值：伏流入口位置。
pub const SALT_PORTAL_STREAM_POS: u32 = 0xF04;
/// 盐值：伏流入口参数。
pub const SALT_PORTAL_STREAM_PRM: u32 = 0xF05;
/// 盐值：复涌泉位置。
pub const SALT_PORTAL_RESURG_POS: u32 = 0xF08;
/// 盐值：复涌泉参数。
pub const SALT_PORTAL_RESURG_PRM: u32 = 0xF09;
/// 盐值：崖壁洞口位置。
pub const SALT_PORTAL_CLIFF_POS: u32 = 0xF0C;
/// 盐值：崖壁洞口参数。
pub const SALT_PORTAL_CLIFF_PRM: u32 = 0xF0D;
/// 盐值：海蚀洞位置。
pub const SALT_PORTAL_SEA_POS: u32 = 0xF10;
/// 盐值：海蚀洞参数。
pub const SALT_PORTAL_SEA_PRM: u32 = 0xF11;
/// 盐值：地热裂隙位置。
pub const SALT_PORTAL_FISSURE_POS: u32 = 0xF14;
/// 盐值：地热裂隙参数。
pub const SALT_PORTAL_FISSURE_PRM: u32 = 0xF15;

/// 6 类地表入口类型（1 字节 `repr(u8)`）。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PortalKind {
    /// 竖井天坑。
    Sinkhole = 0,
    /// 地下河伏流入口。
    SinkingStream = 1,
    /// 岩溶复涌泉口。
    ResurgenceSpring = 2,
    /// 崖壁横洞口。
    CliffMouth = 3,
    /// 海岸海蚀洞。
    SeaCave = 4,
    /// 地热裂隙口。
    ThermalFissure = 5,
}

impl PortalKind {
    /// 全部入口类型，按编号升序排列。
    pub const ALL: [Self; 6] = [
        Self::Sinkhole,
        Self::SinkingStream,
        Self::ResurgenceSpring,
        Self::CliffMouth,
        Self::SeaCave,
        Self::ThermalFissure,
    ];
    /// 返回该类型入口的固定格网与盐值规则。
    pub const fn rule(self) -> PortalRule {
        const fn mk(
            kind: PortalKind,
            cell: i64,
            reach: i64,
            (pos_salt, prm_salt): (u32, u32),
            (has_water, drops_far_height): (bool, bool),
        ) -> PortalRule {
            PortalRule {
                kind,
                cell,
                reach,
                pos_salt,
                prm_salt,
                has_water,
                drops_far_height,
            }
        }
        let s = match self {
            Self::Sinkhole => (SALT_PORTAL_SINK_POS, SALT_PORTAL_SINK_PRM),
            Self::SinkingStream => (SALT_PORTAL_STREAM_POS, SALT_PORTAL_STREAM_PRM),
            Self::ResurgenceSpring => (SALT_PORTAL_RESURG_POS, SALT_PORTAL_RESURG_PRM),
            Self::CliffMouth => (SALT_PORTAL_CLIFF_POS, SALT_PORTAL_CLIFF_PRM),
            Self::SeaCave => (SALT_PORTAL_SEA_POS, SALT_PORTAL_SEA_PRM),
            Self::ThermalFissure => (SALT_PORTAL_FISSURE_POS, SALT_PORTAL_FISSURE_PRM),
        };
        match self {
            Self::Sinkhole => mk(self, 192, 24, s, (false, true)),
            Self::SinkingStream => mk(self, 256, 28, s, (true, true)),
            Self::ResurgenceSpring => mk(self, 256, 24, s, (true, false)),
            Self::CliffMouth => mk(self, 160, 20, s, (false, false)),
            Self::SeaCave => mk(self, 224, 24, s, (true, true)),
            Self::ThermalFissure => mk(self, 288, 22, s, (true, true)),
        }
    }
}
/// 一类入口的固定 `CELL + REACH` 格网与盐值配置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortalRule {
    /// 入口类型。
    pub kind: PortalKind,
    /// 候选网格边长（格）。
    pub cell: i64,
    /// 入口影响半径上限（格）。
    pub reach: i64,
    /// 位置散列盐值（`version = 2`）。
    pub pos_salt: u32,
    /// 参数散列盐值（`version = 2`）。
    pub prm_salt: u32,
    /// 是否默认含水。
    pub has_water: bool,
    /// 是否在远景高度包络中标记压低。
    pub drops_far_height: bool,
}
impl PortalRule {
    /// 计算覆盖水平矩形 `[x0, x1] × [z0, z1]` 的全部候选格网坐标区间。
    pub fn cell_bounds(self, x0: i64, z0: i64, x1: i64, z1: i64) -> (i64, i64, i64, i64) {
        let (c, r) = (self.cell, self.reach);
        (
            (x0 - r).div_euclid(c),
            (z0 - r).div_euclid(c),
            (x1 + r).div_euclid(c),
            (z1 + r).div_euclid(c),
        )
    }
    /// 根据 `version = 2` 散列计算格网单元内的候选锚点 `(x, z)` 与参数散列值。
    pub fn candidate(self, seed: i64, gx: i64, gz: i64) -> (i64, i64, u64) {
        let h_pos = hash2_versioned(PORTAL_VERSION, seed, self.pos_salt, gx, gz);
        let h_prm = hash2_versioned(PORTAL_VERSION, seed, self.prm_salt, gx, gz);
        let span = self.cell as u64;
        let (ox, oz) = (
            below(h_pos, span) as i64,
            below(h_pos.rotate_left(29), span) as i64,
        );
        (gx * self.cell + ox, gz * self.cell + oz, h_prm)
    }
}
/// 单个地表入口的只读描述。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortalSpec {
    /// 入口类型。
    pub kind: PortalKind,
    /// 入口锚点世界坐标 `(x, y, z)`。
    pub anchor: (i64, i64, i64),
    /// 水平朝向（Q8 定点向量）。
    pub dir_q8: (i32, i32),
    /// 入口水平半径（格）。
    pub radius: i32,
    /// 咽喉顶面高度。
    pub throat_top: i64,
    /// 咽喉底面高度。
    pub throat_bottom: i64,
    /// 是否伴随水流。
    pub has_water: bool,
    /// 是否压低远景高度包络。
    pub drops_far_height: bool,
    /// 所属地貌省。
    pub province: LandformProvince,
}
/// 地表入口只读查询契约。
pub trait PortalSource: Send + Sync {
    /// 枚举水平区间 `[x0, x1] × [z0, z1]` 内可能影响地形的入口。
    fn portals_in(&self, ctx: &GenCtx, x0: i64, z0: i64, x1: i64, z1: i64) -> Vec<PortalSpec>;
    /// 查询 `(x, z)` 处是否需要解除岩顶保护，并返回解封起始高度。
    fn roof_unlock_y(&self, ctx: &GenCtx, x: i64, z: i64) -> Option<i64>;
}
/// 空入口实现：用于 `v1` 兼容或尚未挂载入口雕刻阶段的骨架。
#[derive(Clone, Copy, Debug, Default)]
pub struct NoPortals;
impl PortalSource for NoPortals {
    fn portals_in(&self, _ctx: &GenCtx, _x0: i64, _z0: i64, _x1: i64, _z1: i64) -> Vec<PortalSpec> {
        Vec::new()
    }
    fn roof_unlock_y(&self, _ctx: &GenCtx, _x: i64, _z: i64) -> Option<i64> {
        None
    }
}

/// 判断 `(x, z)` 是否落在某入口的水平解封半径内，返回 `throat_top`。
pub fn unlock_from_spec(spec: &PortalSpec, x: i64, z: i64) -> Option<i64> {
    let dx = x.saturating_sub(spec.anchor.0);
    let dz = z.saturating_sub(spec.anchor.2);
    let r = i64::from(spec.radius.max(0));
    if dx.unsigned_abs() > r as u64 || dz.unsigned_abs() > r as u64 {
        return None;
    }
    (dx * dx + dz * dz <= r * r).then_some(spec.throat_top)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portal_rules_cover_all_six_kinds_with_distinct_salts() {
        let mut salts = Vec::new();
        for kind in PortalKind::ALL {
            let rule = kind.rule();
            assert!(rule.cell > 0 && rule.reach > 0 && rule.reach < rule.cell);
            assert!(!salts.contains(&rule.pos_salt));
            assert!(!salts.contains(&rule.prm_salt));
            salts.push(rule.pos_salt);
            salts.push(rule.prm_salt);
            let (ax, az, prm) = rule.candidate(17, -2, 3);
            assert_eq!(rule.candidate(17, -2, 3), (ax, az, prm));
            assert!(((-2 * rule.cell)..(-rule.cell)).contains(&ax));
            assert!(((3 * rule.cell)..(4 * rule.cell)).contains(&az));
        }
        assert_eq!(std::mem::size_of::<PortalKind>(), 1);
    }

    #[test]
    fn unlock_from_spec_respects_radius_and_overflow() {
        let spec = PortalSpec {
            kind: PortalKind::Sinkhole,
            anchor: (100, 64, -50),
            dir_q8: (256, 0),
            radius: 6,
            throat_top: 70,
            throat_bottom: 32,
            has_water: false,
            drops_far_height: true,
            province: LandformProvince::KarstTowers,
        };
        assert_eq!(unlock_from_spec(&spec, 100, -50), Some(70));
        assert_eq!(unlock_from_spec(&spec, 106, -50), Some(70));
        assert_eq!(unlock_from_spec(&spec, 107, -50), None);
        assert_eq!(unlock_from_spec(&spec, i64::MAX, -50), None);
    }
}
