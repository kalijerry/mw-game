//! 地表-地下共享耦合入口契约（v2 基础骨架）。
//!
//! 本模块定义纯坐标、无区块依赖的只读描述符 [`PortalSpec`] 与 [`PortalKind`]，
//! 采用固定 `PORTAL_CELL + PORTAL_REACH` 邻域查询，确保地表雕刻与地下洞穴阶段
//! 读取到完全一致的入口位置、方向、喉管高度与水文属性。

use crate::access::SIZE;
use crate::cave_zones::{cave_zone, CaveZone, BAND2_MIN_Y, BAND3_MIN_Y};
use crate::generator::GenCtx;
use crate::hash::{below, hash2_versioned, GENERATOR_VERSION};
use crate::province::{calm_open, LandformProvince};
use crate::terrain::SEA_LEVEL;

/// 入口锚点划分单元边长（格）。
pub const PORTAL_CELL: i64 = 128;
/// 单个入口最远影响半径（格），跨区块扫描须外扩此值。
pub const PORTAL_REACH: i64 = 24;

/// 单元内尝试生成入口的千分比。
const PORTAL_PERMILLE: u64 = 320;
/// 盐值（位于冻结段 `0xF00..=0xF3F`）。
const SALT_CELL: u32 = 0xF01;
const SALT_DIR: u32 = 0xF02;
const SALT_KIND: u32 = 0xF03;
const SALT_THROAT: u32 = 0xF04;

/// 共享耦合入口类型（统一地表与地下两套设计）。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PortalKind {
    /// 天坑落水洞。
    Sinkhole = 0,
    /// 伏流消水洞。
    SinkingStream = 1,
    /// 涌泉洞口。
    ResurgenceSpring = 2,
    /// 断崖水平洞口。
    CliffMouth = 3,
    /// 海蚀穿洞。
    SeaCave = 4,
    /// 地热裂隙。
    ThermalFissure = 5,
}

impl PortalKind {
    /// 全部六类入口枚举值。
    pub const ALL: [PortalKind; 6] = [
        Self::Sinkhole,
        Self::SinkingStream,
        Self::ResurgenceSpring,
        Self::CliffMouth,
        Self::SeaCave,
        Self::ThermalFissure,
    ];
}

/// 纯坐标、无区块依赖的只读入口描述符。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortalSpec {
    /// 入口类型。
    pub kind: PortalKind,
    /// 入口锚点世界坐标 `(x, y, z)`。
    pub anchor: (i64, i64, i64),
    /// 入口主朝向单位向量 `(dx, dz)`（四向之一）。
    pub dir: (i32, i32),
    /// 入口名义半径（格）。
    pub radius: i32,
    /// 喉管上沿高度（含）。
    pub throat_top: i64,
    /// 喉管下沿高度（含，严格低于 `throat_top`）。
    pub throat_bottom: i64,
    /// 是否携水（渗流、涌泉、海蚀等）。
    pub has_water: bool,
    /// 是否影响远景基础高度包络（仅大尺度天坑等置 `true`，小洞口保持连续防止远景撕裂）。
    pub drops_far_height: bool,
    /// 锚点所在的宏观地表地貌省。
    pub province: LandformProvince,
}

fn pick_dir(seed: i64, cx: i64, cz: i64) -> (i32, i32) {
    match below(
        hash2_versioned(GENERATOR_VERSION, seed, SALT_DIR, cx, cz),
        4,
    ) {
        0 => (1, 0),
        1 => (-1, 0),
        2 => (0, 1),
        _ => (0, -1),
    }
}

fn pick_kind(
    seed: i64,
    cx: i64,
    cz: i64,
    province: LandformProvince,
    surface: i64,
    zone: CaveZone,
    calm: i64,
) -> Option<PortalKind> {
    // 海洋深水区不生成陆地入口。
    if surface < SEA_LEVEL - 4 {
        return None;
    }
    let roll = below(
        hash2_versioned(GENERATOR_VERSION, seed, SALT_KIND, cx, cz),
        100,
    );
    let kind = if (SEA_LEVEL - 4..=SEA_LEVEL + 4).contains(&surface)
        && matches!(province, LandformProvince::VolcanicCoast)
    {
        PortalKind::SeaCave
    } else if matches!(province, LandformProvince::TravertineTerrace)
        || (zone == CaveZone::ThermalDry && roll < 25)
    {
        PortalKind::ThermalFissure
    } else if matches!(province, LandformProvince::KarstTowers) {
        if roll < 55 {
            PortalKind::Sinkhole
        } else {
            PortalKind::SinkingStream
        }
    } else if matches!(
        province,
        LandformProvince::RedMesa | LandformProvince::GlacialPeaks
    ) {
        PortalKind::CliffMouth
    } else if matches!(province, LandformProvince::AlluvialPlain) || surface <= SEA_LEVEL + 10 {
        if roll < 50 {
            PortalKind::ResurgenceSpring
        } else {
            PortalKind::SinkingStream
        }
    } else if roll < 45 {
        PortalKind::CliffMouth
    } else if roll < 70 {
        PortalKind::SinkingStream
    } else {
        PortalKind::ResurgenceSpring
    };

    // 出生内圈压制大型天坑与地热裂隙，保证初始建造区开阔安全。
    if calm == 0 && matches!(kind, PortalKind::Sinkhole | PortalKind::ThermalFissure) {
        return None;
    }
    Some(kind)
}

/// 查询单元 `(cx, cz)` 内的唯一候选入口（若无则返回 `None`）。
pub fn portal_in_cell(ctx: &GenCtx, cx: i64, cz: i64) -> Option<PortalSpec> {
    let h = hash2_versioned(GENERATOR_VERSION, ctx.seed, SALT_CELL, cx, cz);
    if below(h, 1000) >= PORTAL_PERMILLE {
        return None;
    }
    let margin = PORTAL_REACH;
    let span = (PORTAL_CELL - margin * 2) as u64;
    let x = cx * PORTAL_CELL + margin + below(h.rotate_left(17), span) as i64;
    let z = cz * PORTAL_CELL + margin + below(h.rotate_left(33), span) as i64;
    let surface = ctx.height.surface(ctx.seed, x, z);
    let province = ctx.climate.province(ctx.seed, x, z);
    let zone = cave_zone(ctx.seed, x, z);
    let calm = calm_open(x, z);
    let kind = pick_kind(ctx.seed, cx, cz, province, surface, zone, calm)?;

    let th = hash2_versioned(GENERATOR_VERSION, ctx.seed, SALT_THROAT, cx, cz);
    let (radius, depth, has_water, drops_far_height) = match kind {
        PortalKind::Sinkhole => (
            6 + below(th, 7) as i32,
            24 + below(th.rotate_left(12), 20) as i64,
            below(th.rotate_left(24), 3) == 0,
            true,
        ),
        PortalKind::SinkingStream => (
            3 + below(th, 4) as i32,
            18 + below(th.rotate_left(12), 18) as i64,
            true,
            false,
        ),
        PortalKind::ResurgenceSpring => (
            3 + below(th, 4) as i32,
            16 + below(th.rotate_left(12), 16) as i64,
            true,
            false,
        ),
        PortalKind::CliffMouth => (
            4 + below(th, 5) as i32,
            10 + below(th.rotate_left(12), 12) as i64,
            false,
            false,
        ),
        PortalKind::SeaCave => (
            4 + below(th, 5) as i32,
            8 + below(th.rotate_left(12), 8) as i64,
            true,
            false,
        ),
        PortalKind::ThermalFissure => (
            2 + below(th, 4) as i32,
            28 + below(th.rotate_left(12), 24) as i64,
            false,
            false,
        ),
    };

    let floor_limit = if matches!(kind, PortalKind::ThermalFissure) {
        BAND3_MIN_Y + 4
    } else {
        BAND2_MIN_Y - 4
    };
    let throat_top = surface;
    let throat_bottom = (throat_top - depth).max(floor_limit).min(throat_top - 4);
    if throat_bottom >= throat_top {
        return None;
    }

    Some(PortalSpec {
        kind,
        anchor: (x, surface, z),
        dir: pick_dir(ctx.seed, cx, cz),
        radius,
        throat_top,
        throat_bottom,
        has_water,
        drops_far_height,
        province,
    })
}

/// 无堆分配遍历与矩形 `[min_x..=max_x] × [min_z..=max_z]` 相交（含 `PORTAL_REACH`）的全部入口。
pub fn for_each_portal_in_rect(
    ctx: &GenCtx,
    min_x: i64,
    min_z: i64,
    max_x: i64,
    max_z: i64,
    mut f: impl FnMut(PortalSpec),
) {
    let cx0 = (min_x - PORTAL_REACH).div_euclid(PORTAL_CELL);
    let cx1 = (max_x + PORTAL_REACH).div_euclid(PORTAL_CELL);
    let cz0 = (min_z - PORTAL_REACH).div_euclid(PORTAL_CELL);
    let cz1 = (max_z + PORTAL_REACH).div_euclid(PORTAL_CELL);
    for cz in cz0..=cz1 {
        for cx in cx0..=cx1 {
            if let Some(spec) = portal_in_cell(ctx, cx, cz) {
                f(spec);
            }
        }
    }
}

/// 查询与给定世界矩形相交（含 `PORTAL_REACH`）的全部入口，结果与调用顺序无关。
pub fn portals_in_rect(
    ctx: &GenCtx,
    min_x: i64,
    min_z: i64,
    max_x: i64,
    max_z: i64,
) -> Vec<PortalSpec> {
    let mut out = Vec::new();
    for_each_portal_in_rect(ctx, min_x, min_z, max_x, max_z, |s| out.push(s));
    out
}

/// 查询影响指定区块列（最小角 `(ox, oz)`）的全部入口。
pub fn portals_near_chunk(ctx: &GenCtx, ox: i64, oz: i64) -> Vec<PortalSpec> {
    portals_in_rect(ctx, ox, oz, ox + SIZE - 1, oz + SIZE - 1)
}
