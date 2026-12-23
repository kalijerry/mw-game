//! 本土 `1,024×1,024` 区域共位选址模板（绑定 `version = 2`，盐槽 `0xEF1`）。
//!
//! 确保每 `1,024×1,024` 范围至少存在 1 处“铁 + 煤 + 灰岩/水”互距 `<= 256` 格的
//! 钢铁河谷候选簇与 1 处铜-硫-酸工业带候选对；每块区域仅覆盖 4 个矿脉格（< 10%），
//! 完整保留其余矿脉格的随机地质多样性。

use crate::hash::{below, hash2_versioned};
use crate::terrain::{HeightSource, SEA_LEVEL};
use crate::vein_types::{VeinArchetype, VEIN_VERSION};

/// 共位工业区域瓦片边长（格）。
pub const COLOCATION_TILE: i64 = 1024;
/// 钢铁河谷簇内元素最大允许互距（格）。
pub const COLOCATION_MAX_DIST: i64 = 256;
/// 区域共位簇选点盐值（落于 ADR-0014 D2 扩展预留段 `0xEF0..=0xEFF`）。
pub const SALT_COLOCATION_VALLEY: u32 = 0xEF1;

/// 矿脉格大小（须与 `vein_layout::VEIN_CELL` 保持一致）。
const CELL: i64 = 160;
/// 覆盖矿种槽位：0=铁，1=铜，2=煤，3=硫。
pub const SLOT_IRON: u8 = 0;
pub const SLOT_COPPER: u8 = 1;
pub const SLOT_COAL: u8 = 2;
pub const SLOT_SULFUR: u8 = 3;

/// 区域共位模板类别。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColocationTemplate {
    /// 钢铁河谷：层状铁矿 + 煤层 + 灰岩/水体。
    IronValley = 0,
    /// 铜-硫-酸工业带：斑岩铜矿 + 硫化物脉。
    CopperSulfurAcid = 1,
}

/// 单个 `1,024×1,024` 区域内的共位候选单元集合。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColocationTileSpec {
    /// 瓦片坐标 `(tx, tz)`。
    pub tile: (i64, i64),
    /// 铁矿矿脉格 `(gx, gz)`。
    pub iron_cell: (i64, i64),
    /// 煤矿矿脉格 `(gx, gz)`（与 `iron_cell` 紧邻）。
    pub coal_cell: (i64, i64),
    /// 铜矿矿脉格 `(gx, gz)`。
    pub copper_cell: (i64, i64),
    /// 硫矿矿脉格 `(gx, gz)`（与 `copper_cell` 紧邻）。
    pub sulfur_cell: (i64, i64),
}

fn tile_cell_bounds(t: i64) -> (i64, i64) {
    // 瓦片 [t*1024, (t+1)*1024) 对应的内部矿脉格闭区间（留 1 格余量确保邻格仍在同瓦片）。
    let x0 = t.saturating_mul(COLOCATION_TILE).div_euclid(CELL) + 1;
    let x1 = (t + 1)
        .saturating_mul(COLOCATION_TILE)
        .saturating_sub(1)
        .div_euclid(CELL)
        - 1;
    if x0 <= x1 {
        (x0, x1)
    } else {
        (x0, x0)
    }
}

/// 计算给定 `1,024×1,024` 瓦片的确定性共位矿脉格布局。
pub fn tile_spec(seed: i64, tx: i64, tz: i64) -> ColocationTileSpec {
    let (gx0, gx1) = tile_cell_bounds(tx);
    let (gz0, gz1) = tile_cell_bounds(tz);
    let sx = (gx1 - gx0 + 1).max(1) as u64;
    let sz = (gz1 - gz0 + 1).max(1) as u64;
    let h = hash2_versioned(VEIN_VERSION, seed, SALT_COLOCATION_VALLEY, tx, tz);
    let ix = gx0 + below(h, sx) as i64;
    let iz = gz0 + below(h.rotate_left(16), sz) as i64;
    // 煤矿放在与铁矿紧邻的一格，确保两锚点距离 <= 256 格且仍在瓦片内。
    let cdx = if ix < gx1 { 1 } else { -1 };
    let iron_cell = (ix, iz);
    let coal_cell = (ix + cdx, iz);

    // 铜-硫工业对错开至少 1 行，避免与钢铁河谷冲突。
    let cz = if iz < gz1 { iz + 1 } else { gz0 };
    let cx = if ix > gx0 { gx0 } else { (gx0 + 1).min(gx1) };
    let sdx = if cx < gx1 { 1 } else { -1 };
    let copper_cell = (cx, cz);
    let sulfur_cell = (cx + sdx, cz);
    ColocationTileSpec {
        tile: (tx, tz),
        iron_cell,
        coal_cell,
        copper_cell,
        sulfur_cell,
    }
}

/// 查询矿脉格 `(gx, gz)` 是否属于某瓦片的共位强制槽位。
pub fn colocation_override(seed: i64, gx: i64, gz: i64) -> Option<(VeinArchetype, u8, (i64, i64))> {
    let tx = gx.saturating_mul(CELL).div_euclid(COLOCATION_TILE);
    let tz = gz.saturating_mul(CELL).div_euclid(COLOCATION_TILE);
    // 相邻瓦片边界处可能落入前一或后一瓦片。
    for dtz in -1..=1 {
        for dtx in -1..=1 {
            let s = tile_spec(seed, tx + dtx, tz + dtz);
            let cell = (gx, gz);
            if cell == s.iron_cell {
                return Some((VeinArchetype::Stratiform, SLOT_IRON, s.iron_cell));
            }
            if cell == s.coal_cell {
                return Some((VeinArchetype::Stratiform, SLOT_COAL, s.iron_cell));
            }
            if cell == s.copper_cell {
                return Some((VeinArchetype::PorphyryDome, SLOT_COPPER, s.copper_cell));
            }
            if cell == s.sulfur_cell {
                return Some((VeinArchetype::MagmaticPipe, SLOT_SULFUR, s.copper_cell));
            }
        }
    }
    None
}

/// 计算共位矿脉格内受控锚点坐标（保证配对两锚点水平距离 `<= 220 < 256` 格）。
pub fn colocation_anchor_xz(gx: i64, gz: i64, partner_base: (i64, i64)) -> (i64, i64) {
    let x = if gx > partner_base.0 {
        gx.saturating_mul(CELL) + 32
    } else if gx < partner_base.0 {
        gx.saturating_mul(CELL) + CELL - 32
    } else {
        gx.saturating_mul(CELL) + CELL / 2
    };
    let z = gz.saturating_mul(CELL) + CELL / 2;
    (x, z)
}

/// 检查某水平坐标在 `COLOCATION_MAX_DIST` 格内是否具备水体或可采灰岩宿主环境。
pub fn has_water_or_limestone_near(seed: i64, height: &dyn HeightSource, cx: i64, cz: i64) -> bool {
    let r = COLOCATION_MAX_DIST;
    let r2 = i128::from(r) * i128::from(r);
    let mut dz = -r;
    while dz <= r {
        let mut dx = -r;
        while dx <= r {
            if i128::from(dx) * i128::from(dx) + i128::from(dz) * i128::from(dz) <= r2 {
                let sy = height.surface(seed, cx + dx, cz + dz);
                // 低洼处为水源；高于海平面且中低海拔岩带具灰岩盖层。
                if sy < SEA_LEVEL || (SEA_LEVEL..=SEA_LEVEL + 48).contains(&sy) {
                    return true;
                }
            }
            dx += 16;
        }
        dz += 16;
    }
    false
}
