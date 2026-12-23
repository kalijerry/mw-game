//! 区域稀疏矿脉骨架表：结合地貌省（`0xD00..`）、地下域（`ZoneParams`）与群落派生。
//!
//! 全部查询按包围盒裁剪至相邻矿脉格，严禁遍历全局矿脉集合。

use crate::cave_zones::{dominant_deep_domain, DeepDomain, ZoneParams};
use crate::climate::ClimateSource;
use crate::hash::{below, hash2_versioned};
use crate::palette::{BlockId, Palette};
use crate::province::{LandformProvince, ProvinceSource};
use crate::terrain::HeightSource;
use crate::vein_colocation::{
    colocation_anchor_xz, colocation_override, SLOT_COAL, SLOT_COPPER, SLOT_IRON, SLOT_SULFUR,
};
use crate::vein_shapes::build_vein;
use crate::vein_types::{
    Vec3i, VeinAabb, VeinArchetype, VeinDescriptor, SALT_VEIN_ARCHETYPE, SALT_VEIN_GATE,
    SALT_VEIN_ORE, SALT_VEIN_POS_X, SALT_VEIN_POS_Y, SALT_VEIN_POS_Z, VEIN_VERSION,
};

/// 稀疏矿脉单元水平边长（格）。
pub const VEIN_CELL: i64 = 160;
/// 单元内锚点安全边距（格）。
pub const VEIN_MARGIN: i64 = 24;
/// 单条矿脉相对锚点的最大包围盒延伸（用于确定邻域查询格数）。
pub const MAX_VEIN_REACH: i64 = 96;
/// 每个矿脉单元存在主矿脉的百分比。
pub const VEIN_PRESENCE_PERCENT: u64 = 72;

fn pick_archetype(
    seed: i64,
    gx: i64,
    gz: i64,
    prov: LandformProvince,
    zone: ZoneParams,
) -> VeinArchetype {
    let h = hash2_versioned(VEIN_VERSION, seed, SALT_VEIN_ARCHETYPE, gx, gz);
    let roll = below(h, 100);
    match dominant_deep_domain(zone) {
        DeepDomain::Volcanic if roll < 45 => return VeinArchetype::MagmaticPipe,
        DeepDomain::Aquifer if roll < 40 => return VeinArchetype::AlluvialPlacer,
        DeepDomain::Tectonic if roll < 50 => return VeinArchetype::FaultLode,
        _ => {}
    }
    match prov {
        LandformProvince::VolcanicCoast | LandformProvince::Travertine => match roll {
            0..=34 => VeinArchetype::MagmaticPipe,
            35..=59 => VeinArchetype::PorphyryDome,
            60..=79 => VeinArchetype::FaultLode,
            _ => VeinArchetype::Stratiform,
        },
        LandformProvince::AlluvialPlain => match roll {
            0..=44 => VeinArchetype::AlluvialPlacer,
            45..=74 => VeinArchetype::Stratiform,
            _ => VeinArchetype::PorphyryDome,
        },
        LandformProvince::KarstTowers
        | LandformProvince::MesaSlot
        | LandformProvince::GlacialValley => match roll {
            0..=39 => VeinArchetype::FaultLode,
            40..=74 => VeinArchetype::Stratiform,
            _ => VeinArchetype::PorphyryDome,
        },
        _ => VeinArchetype::CORE[below(h, VeinArchetype::CORE.len() as u64) as usize],
    }
}

fn pick_ore_and_root(
    seed: i64,
    gx: i64,
    gz: i64,
    arch: VeinArchetype,
    p: &Palette,
) -> (BlockId, BlockId) {
    let h = hash2_versioned(VEIN_VERSION, seed, SALT_VEIN_ORE, gx, gz);
    let ext = &p.extended_ores;
    match arch {
        VeinArchetype::Stratiform => match below(h, 3) {
            0 => (p.ore[0], p.root[0]), // iron
            1 => (p.ore[2], p.root[2]), // coal
            _ => (ext.get("ore_bauxite").unwrap_or(p.ore[0]), p.root[0]),
        },
        VeinArchetype::FaultLode => match below(h, 3) {
            0 => (p.ore[4], p.root[1]), // zinc
            1 => (ext.get("ore_lead").unwrap_or(p.ore[4]), p.root[1]),
            _ => (p.ore[0], p.root[0]),
        },
        VeinArchetype::PorphyryDome => (p.ore[1], p.root[1]), // copper
        VeinArchetype::AlluvialPlacer => match below(h, 3) {
            0 => (ext.get("ore_gold").unwrap_or(p.ore[1]), p.root[1]),
            1 => (p.ore[3], p.root[3]), // tin
            _ => (ext.get("ore_bauxite").unwrap_or(p.ore[0]), p.root[0]),
        },
        VeinArchetype::MagmaticPipe => match below(h, 3) {
            0 => (p.ore[5], p.root[4]), // nickel
            1 => (ext.get("ore_chromium").unwrap_or(p.ore[5]), p.root[4]),
            _ => (p.ore[6], p.root[4]), // sulfur
        },
        _ => (p.ore[7], p.root[4]),
    }
}

/// 生成单个矿脉单元内的描述符（无矿脉返回 `None`）。
pub fn cell_vein(
    seed: i64,
    gx: i64,
    gz: i64,
    height: &dyn HeightSource,
    _climate: &dyn ClimateSource,
    provinces: &dyn ProvinceSource,
    palette: &Palette,
) -> Option<VeinDescriptor> {
    let gate = hash2_versioned(VEIN_VERSION, seed, SALT_VEIN_GATE, gx, gz);
    let col = colocation_override(seed, gx, gz);
    if col.is_none() && below(gate, 100) >= VEIN_PRESENCE_PERCENT {
        return None;
    }
    let span = (VEIN_CELL - 2 * VEIN_MARGIN) as u64;
    let (x, z) = if let Some((_, _, base)) = col {
        colocation_anchor_xz(gx, gz, base)
    } else {
        (
            gx.saturating_mul(VEIN_CELL)
                .saturating_add(VEIN_MARGIN)
                .saturating_add(below(
                    hash2_versioned(VEIN_VERSION, seed, SALT_VEIN_POS_X, gx, gz),
                    span,
                ) as i64),
            gz.saturating_mul(VEIN_CELL)
                .saturating_add(VEIN_MARGIN)
                .saturating_add(below(
                    hash2_versioned(VEIN_VERSION, seed, SALT_VEIN_POS_Z, gx, gz),
                    span,
                ) as i64),
        )
    };
    let surface = height.surface(seed, x, z);
    let prov = provinces.sample(seed, x, z).province;
    let zone = ZoneParams::sample(seed, x, z);
    let archetype = col.map_or_else(|| pick_archetype(seed, gx, gz, prov, zone), |(a, _, _)| a);
    let y = match archetype {
        VeinArchetype::AlluvialPlacer => (surface - 5).max(12),
        VeinArchetype::Stratiform => {
            let max_y = (surface - 8).clamp(14, 68);
            14 + below(
                hash2_versioned(VEIN_VERSION, seed, SALT_VEIN_POS_Y, gx, gz),
                (max_y - 13) as u64,
            ) as i64
        }
        _ => {
            let max_y = (surface - 10).clamp(12, 56);
            12 + below(
                hash2_versioned(VEIN_VERSION, seed, SALT_VEIN_POS_Y, gx, gz),
                (max_y - 11) as u64,
            ) as i64
        }
    };
    let (main_ore, root_block) = match col.map(|(_, s, _)| s) {
        Some(SLOT_IRON) => (palette.ore[0], palette.root[0]),
        Some(SLOT_COPPER) => (palette.ore[1], palette.root[1]),
        Some(SLOT_COAL) => (palette.ore[2], palette.root[2]),
        Some(SLOT_SULFUR) => (palette.ore[6], palette.root[4]),
        _ => pick_ore_and_root(seed, gx, gz, archetype, palette),
    };
    Some(build_vein(
        seed,
        gate,
        archetype,
        Vec3i::new(x, y, z),
        main_ore,
        root_block,
    ))
}

/// 返回包围盒与 `bounds` 相交的全部候选矿脉（仅检查邻域单元，不遍历全局）。
pub fn veins_intersecting(
    seed: i64,
    bounds: VeinAabb,
    height: &dyn HeightSource,
    climate: &dyn ClimateSource,
    provinces: &dyn ProvinceSource,
    palette: &Palette,
) -> Vec<VeinDescriptor> {
    let min_gx = bounds
        .min
        .x
        .saturating_sub(MAX_VEIN_REACH)
        .div_euclid(VEIN_CELL);
    let max_gx = bounds
        .max
        .x
        .saturating_add(MAX_VEIN_REACH)
        .div_euclid(VEIN_CELL);
    let min_gz = bounds
        .min
        .z
        .saturating_sub(MAX_VEIN_REACH)
        .div_euclid(VEIN_CELL);
    let max_gz = bounds
        .max
        .z
        .saturating_add(MAX_VEIN_REACH)
        .div_euclid(VEIN_CELL);
    let mut out = Vec::new();
    for gz in min_gz..=max_gz {
        for gx in min_gx..=max_gx {
            if let Some(v) = cell_vein(seed, gx, gz, height, climate, provinces, palette) {
                if v.aabb.intersects(&bounds) {
                    out.push(v);
                }
            }
        }
    }
    out
}
