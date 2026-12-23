//! 本土 1,024×1,024 工业河谷与共位选址模板（`version = 2`，盐段 `0xEF1..=0xEF3`）。
//! - 钢铁河谷：层状铁矿 + 层状煤层 + 灰岩/水体（互距 ≤ 256 格）；
//! - 铜-硫-酸工业带：斑岩铜矿 + 断层硫脉 + 含水/中热区；
//! - 岩浆高能/稀土特区：岩浆筒（铬/镍/铀）+ 高地热异常。

use crate::cave_zones::ZoneParams;
use crate::climate::{Biome, ClimateSource};
use crate::hash::{below, hash2_versioned};
use crate::lattice::Layer;
use crate::palette::{BlockId, Palette};
use crate::terrain::{HeightSource, SEA_LEVEL};
use crate::vein_types::{VeinArchetype, VEIN_VERSION};

/// 共位选址区域边长与三要素最大允许互距（格）。
pub const COLOCATION_REGION: i64 = 1024;
pub const COLOCATION_MAX_DIST: i64 = 256;
const CELL: i64 = 160;
const MARGIN: i64 = 24;
const FLUX_SEARCH_RADIUS: i64 = 192;
const FLUX_STEP: i64 = 32;

/// ADR-0014 D2 扩展段 `0xEF0..=0xEFF` 盐值（避开 `vein_chimney::SALT_VEIN_CHIMNEY = 0xEF0`）。
pub const SALT_COLOC_CENTER: u32 = 0xEF1;
pub const SALT_COLOC_SHIFT: u32 = 0xEF2;
pub const SALT_COLOC_BELT: u32 = 0xEF3;

const CAP_PATCH: Layer = Layer::new(0x822, 40, 100);
const DIRS: [(i64, i64); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

/// 三类区域共位选址模板。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColocationProvince {
    SteelValley = 0,
    CopperSulfurBelt = 1,
    MagmaticRareZone = 2,
}

/// 单个矿脉单元的强制共位覆写项（绕过随机出现门控以保底工业河谷）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotOverride {
    pub province: ColocationProvince,
    pub archetype: VeinArchetype,
    pub anchor_xz: (i64, i64),
    pub main_ore: BlockId,
    pub root_block: BlockId,
}

/// 单个 1,024×1,024 区域内的钢铁河谷三要素候选簇。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SteelValleyCluster {
    pub region: (i64, i64),
    pub iron_cell: (i64, i64),
    pub iron_xz: (i64, i64),
    pub coal_cell: (i64, i64),
    pub coal_xz: (i64, i64),
    pub flux_xz: Option<(i64, i64)>,
    pub flux_is_water: bool,
}

/// 计算水平平方距离（128 位防溢出）。
pub fn dist_sq_xz(a: (i64, i64), b: (i64, i64)) -> i128 {
    let (dx, dz) = (
        i128::from(a.0) - i128::from(b.0),
        i128::from(a.1) - i128::from(b.1),
    );
    dx * dx + dz * dz
}

/// 判断 `(x, z)` 是否落在区域 `(rx, rz)` 内。
pub const fn in_region(rx: i64, rz: i64, x: i64, z: i64) -> bool {
    let ox = rx.saturating_mul(COLOCATION_REGION);
    let oz = rz.saturating_mul(COLOCATION_REGION);
    x >= ox
        && x < ox.saturating_add(COLOCATION_REGION)
        && z >= oz
        && z < oz.saturating_add(COLOCATION_REGION)
}

/// 灰岩优先、水体兜底的共位条件判定；水体返回 `Some(true)`，灰岩返回 `Some(false)`。
pub fn is_flux_site(
    seed: i64,
    x: i64,
    z: i64,
    height: &dyn HeightSource,
    climate: &dyn ClimateSource,
) -> Option<bool> {
    let dry = matches!(
        climate.biome(seed, x, z),
        Biome::RedSand | Biome::Scrub | Biome::GravelFlat
    );
    if !dry && CAP_PATCH.sample(seed, x, z) > -40 {
        return Some(false);
    }
    (height.surface(seed, x, z) <= SEA_LEVEL).then_some(true)
}

fn find_flux_near(
    seed: i64,
    rx: i64,
    rz: i64,
    iron_xz: (i64, i64),
    coal_xz: (i64, i64),
    height: &dyn HeightSource,
    climate: &dyn ClimateSource,
) -> Option<((i64, i64), bool)> {
    let (cx, cz) = ((iron_xz.0 + coal_xz.0) / 2, iron_xz.1);
    let max_d2 = i128::from(COLOCATION_MAX_DIST) * i128::from(COLOCATION_MAX_DIST);
    if in_region(rx, rz, cx, cz) {
        if let Some(w) = is_flux_site(seed, cx, cz, height, climate) {
            return Some(((cx, cz), w));
        }
    }
    for step in 1..=(FLUX_SEARCH_RADIUS / FLUX_STEP) {
        let r = step * FLUX_STEP;
        for (sx, sz) in DIRS {
            let p = (cx.saturating_add(sx * r), cz.saturating_add(sz * r));
            if in_region(rx, rz, p.0, p.1)
                && dist_sq_xz(p, iron_xz).max(dist_sq_xz(p, coal_xz)) <= max_d2
            {
                if let Some(w) = is_flux_site(seed, p.0, p.1, height, climate) {
                    return Some((p, w));
                }
            }
        }
    }
    None
}

fn region_cell_bounds(rx: i64, rz: i64) -> (i64, i64, i64, i64) {
    let ox = rx.saturating_mul(COLOCATION_REGION);
    let oz = rz.saturating_mul(COLOCATION_REGION);
    // 保证铁/煤两单元中心坐标与锚点均严格落在本区域内，避免相邻区域认领同一单元。
    let half = CELL / 2;
    let hi_off = COLOCATION_REGION - half - 1;
    (
        ox.saturating_add(half - 1).div_euclid(CELL),
        ox.saturating_add(hi_off).div_euclid(CELL) - 1,
        oz.saturating_add(half - 1).div_euclid(CELL),
        oz.saturating_add(hi_off).div_euclid(CELL),
    )
}

/// 确定性求解区域 `(rx, rz)` 内的钢铁河谷三要素候选簇。
pub fn steel_valley_cluster(
    seed: i64,
    rx: i64,
    rz: i64,
    height: &dyn HeightSource,
    climate: &dyn ClimateSource,
) -> SteelValleyCluster {
    let oz = rz.saturating_mul(COLOCATION_REGION);
    let (min_gx, max_gx, min_gz, max_gz) = region_cell_bounds(rx, rz);
    let nx = (max_gx - min_gx + 1).max(1) as u64;
    let nz = (max_gz - min_gz + 1).max(1) as u64;
    let total = nx * nz;
    let h = hash2_versioned(VEIN_VERSION, seed, SALT_COLOC_CENTER, rx, rz);
    let start = below(h, total);
    let z_span = (CELL - 2 * MARGIN) as u64;
    let mut fallback = None;
    for i in 0..total {
        let idx = (start + i) % total;
        let (gx, gz) = (min_gx + (idx % nx) as i64, min_gz + (idx / nx) as i64);
        let bx = gx.saturating_add(1).saturating_mul(CELL);
        let z0 = gz.saturating_mul(CELL).saturating_add(MARGIN);
        let lo = z0.max(oz);
        let hi = (z0 + CELL - 2 * MARGIN).min(oz.saturating_add(COLOCATION_REGION - 1));
        let sh = hash2_versioned(VEIN_VERSION, seed, SALT_COLOC_SHIFT, gx, gz);
        let bz = z0
            .saturating_add(below(sh, z_span) as i64)
            .clamp(lo, hi.max(lo));
        let iron_xz = (bx.saturating_sub(MARGIN), bz);
        let coal_xz = (bx.saturating_add(MARGIN), bz);
        let mut base = SteelValleyCluster {
            region: (rx, rz),
            iron_cell: (gx, gz),
            iron_xz,
            coal_cell: (gx + 1, gz),
            coal_xz,
            flux_xz: None,
            flux_is_water: false,
        };
        if fallback.is_none() {
            fallback = Some(base);
        }
        if let Some((f, w)) = find_flux_near(seed, rx, rz, iron_xz, coal_xz, height, climate) {
            base.flux_xz = Some(f);
            base.flux_is_water = w;
            return base;
        }
    }
    fallback.expect("region always has at least one candidate border")
}

/// 若单元 `(gx, gz)` 属于所在区域的钢铁河谷保底槽位，返回覆写规格。
pub fn colocation_override(
    seed: i64,
    gx: i64,
    gz: i64,
    height: &dyn HeightSource,
    climate: &dyn ClimateSource,
    palette: &Palette,
) -> Option<SlotOverride> {
    let cx = gx.saturating_mul(CELL).saturating_add(CELL / 2);
    let cz = gz.saturating_mul(CELL).saturating_add(CELL / 2);
    let rx = cx.div_euclid(COLOCATION_REGION);
    let rz = cz.div_euclid(COLOCATION_REGION);
    let (min_gx, max_gx, min_gz, max_gz) = region_cell_bounds(rx, rz);
    if gx < min_gx || gx > max_gx + 1 || gz < min_gz || gz > max_gz {
        return None;
    }
    let c = steel_valley_cluster(seed, rx, rz, height, climate);
    let slot = |anchor_xz, main_ore, root_block| SlotOverride {
        province: ColocationProvince::SteelValley,
        archetype: VeinArchetype::Stratiform,
        anchor_xz,
        main_ore,
        root_block,
    };
    if (gx, gz) == c.iron_cell {
        return Some(slot(c.iron_xz, palette.ore[0], palette.root[0]));
    }
    ((gx, gz) == c.coal_cell).then_some(slot(c.coal_xz, palette.ore[2], palette.root[2]))
}

/// 为铜-硫-酸工业带与岩浆高能/稀土特区提供确定性矿物偏置。
pub fn zone_bias_ore(
    seed: i64,
    gx: i64,
    gz: i64,
    zone: ZoneParams,
    palette: &Palette,
) -> Option<(ColocationProvince, VeinArchetype, BlockId, BlockId)> {
    let h = hash2_versioned(VEIN_VERSION, seed, SALT_COLOC_BELT, gx, gz);
    let roll = below(h, 100);
    if zone.heat >= 55 && roll < 35 {
        let ext = &palette.extended_ores;
        let ore = match below(h.rotate_left(16), 3) {
            0 => ext.get("ore_chromium").unwrap_or(palette.ore[5]),
            1 => palette.ore[5],
            _ => ext.get("ore_uranium").unwrap_or(palette.ore[6]),
        };
        return Some((
            ColocationProvince::MagmaticRareZone,
            VeinArchetype::MagmaticPipe,
            ore,
            palette.root[4],
        ));
    }
    if (zone.hydro >= 45 || zone.heat >= 25) && roll < 30 {
        return Some(if below(h.rotate_left(8), 2) == 1 {
            (
                ColocationProvince::CopperSulfurBelt,
                VeinArchetype::FaultLode,
                palette.ore[6],
                palette.root[4],
            )
        } else {
            (
                ColocationProvince::CopperSulfurBelt,
                VeinArchetype::PorphyryDome,
                palette.ore[1],
                palette.root[1],
            )
        });
    }
    None
}
