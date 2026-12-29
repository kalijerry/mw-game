//! 深暗古城宏区域遗址雕刻与地表洞穴入口线索（杜鹃灌丛 / 地表硫泉）生成。
//!
//! 全部散列显式绑定 `version = 2`（salt `0xE08..=0xE09`、`0xEF6`），全程整数运算，
//! 只写当前区块范围，严格遵循 64 位坐标与保护位约束。

use crate::access::{ChunkAccess, SIZE};
use crate::cave_ecology_blocks::CaveEcologyBlocks;
use crate::cave_flora::is_cold_biome;
use crate::cave_mask::{CaveKind, CaveMask};
use crate::cave_zones::{surface_clue_at, SurfaceClue, ZoneParams};
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash2_versioned, hash3_versioned};
use crate::terrain::SEA_LEVEL;
use mw_world::Coord;

const ECO_VER: u32 = 2;
/// 深暗古城宏区域边长（512×512）。
pub const REGION_CITY: i64 = 512;
/// 古城箱子战利品抽取盐值（`version = 2`）。
pub const SALT_ECOLOGY_LOOT: u32 = 0xEF6;

/// 深暗古城遗址锚点（静音大型地下遗迹）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AncientCityAnchor {
    /// 遗址中心世界 X 坐标。
    pub x: Coord,
    /// 遗址地坪世界 Y 坐标。
    pub y: Coord,
    /// 遗址中心世界 Z 坐标。
    pub z: Coord,
    /// 遗址广场半边长（`16..=24`）。
    pub half: i64,
}

impl AncientCityAnchor {
    /// 判定遗址包围盒是否与给定区块世界范围相交。
    pub const fn in_aabb(&self, ox: i64, oy: i64, oz: i64) -> bool {
        let (x1, y1, z1) = (ox + SIZE - 1, oy + SIZE - 1, oz + SIZE - 1);
        x1 >= self.x - self.half
            && ox <= self.x + self.half
            && z1 >= self.z - self.half
            && oz <= self.z + self.half
            && y1 >= self.y - 1
            && oy <= self.y + 10
    }
}

/// 确定性返回宏区域 `(rx, rz)` 内的深暗古城锚点（仅在低热 `heat < 20` 区域生成）。
pub fn ancient_city_for_region(seed: i64, rx: i64, rz: i64) -> Option<AncientCityAnchor> {
    let h = hash2_versioned(
        ECO_VER,
        seed,
        crate::cave_zones::SALT_ZONE_CITY_ANCHOR,
        rx,
        rz,
    );
    if below(h, 3) != 0 {
        return None;
    }
    let margin = 48_i64;
    let span = (REGION_CITY - margin * 2) as u64;
    let x = rx * REGION_CITY + margin + below(h.rotate_left(11), span) as i64;
    let z = rz * REGION_CITY + margin + below(h.rotate_left(29), span) as i64;
    if ZoneParams::sample(seed, x, z).heat >= 20 {
        return None;
    }
    let y = 10 + below(h.rotate_left(43), 8) as i64;
    let half = 16 + below(h.rotate_left(53), 9) as i64;
    Some(AncientCityAnchor { x, y, z, half })
}

/// 判定 `(x, y, z)` 是否为古城内的静音宝箱位（每座古城广场对称布置 4 处）。
pub fn is_ancient_city_chest(city: &AncientCityAnchor, x: Coord, y: Coord, z: Coord) -> bool {
    let d = city.half - 4;
    y == city.y + 1 && (x - city.x).abs() == d && (z - city.z).abs() == d
}

/// 确定性抽取深暗古城宝箱内容（产出迅捷潜行卷轴、界鸣片与雕纹魂页岩）。
pub fn ancient_city_loot(seed: i64, x: Coord, y: Coord, z: Coord) -> Vec<(&'static str, u32)> {
    let h = hash3_versioned(ECO_VER, seed, SALT_ECOLOGY_LOOT, x, y, z);
    let mut out = vec![("chiseled_soul_shale", 2 + below(h, 5) as u32)];
    if below(h.rotate_left(13), 100) < 75 {
        out.push(("echo_shard", 1 + below(h.rotate_left(21), 3) as u32));
    }
    if below(h.rotate_left(31), 100) < 45 {
        out.push(("swift_sneak_scroll", 1));
    }
    out
}

/// 在当前区块雕刻落入其中的深暗古城广场、雕纹魂页岩柱列与静音传感阵。
pub fn apply_ancient_city(
    ctx: &GenCtx,
    eco: &CaveEcologyBlocks,
    mask: &mut CaveMask,
    chunk: &mut dyn ChunkAccess,
) {
    let (ox, oy, oz) = chunk.origin();
    let rx0 = (ox - 24).div_euclid(REGION_CITY);
    let rx1 = (ox + SIZE + 23).div_euclid(REGION_CITY);
    let rz0 = (oz - 24).div_euclid(REGION_CITY);
    let rz1 = (oz + SIZE + 23).div_euclid(REGION_CITY);
    let p = ctx.palette;
    let shale = eco.soul_shale_or(p);
    let chiseled = eco.chiseled_soul_shale_or(p);
    let sensor = eco.echo_sensor_or(p);
    let shrieker = eco.echo_shrieker_or(p);
    let catalyst = eco.echo_catalyst_or(p);

    for rz in rz0..=rz1 {
        for rx in rx0..=rx1 {
            let Some(city) = ancient_city_for_region(ctx.seed, rx, rz) else {
                continue;
            };
            if !city.in_aabb(ox, oy, oz)
                || is_cold_biome(ctx.climate.biome(ctx.seed, city.x, city.z))
            {
                continue;
            }
            for z in oz.max(city.z - city.half)..=(oz + SIZE - 1).min(city.z + city.half) {
                for x in ox.max(city.x - city.half)..=(ox + SIZE - 1).min(city.x + city.half) {
                    let surf = ctx.height.surface(ctx.seed, x, z);
                    let (dx, dz) = (x - city.x, z - city.z);
                    let (lx, lz) = ((x - ox) as usize, (z - oz) as usize);
                    for y in oy.max(city.y - 1)..=(oy + SIZE - 1).min(city.y + 9).min(surf - 4) {
                        let ly = (y - oy) as usize;
                        if mask.flags(lx, ly, lz) & CaveMask::FLAG_LINED != 0 {
                            continue;
                        }
                        let dy = y - city.y;
                        let pillar = dx.abs() % 8 == 0
                            && dz.abs() % 8 == 0
                            && (dx != 0 || dz != 0)
                            && (1..=6).contains(&dy);
                        let arch = (dx.abs() == city.half || dz.abs() == city.half)
                            && dy == 7
                            && (dx + dz).rem_euclid(4) == 0;
                        let block = if dy == -1 || dy == 0 {
                            if (dx + dz).rem_euclid(6) == 0 {
                                chiseled
                            } else {
                                shale
                            }
                        } else if pillar || arch {
                            chiseled
                        } else if dy == 1 && dx == 0 && dz == 0 {
                            catalyst
                        } else if dy == 1 && (dx.abs() == 3 && dz == 0) {
                            shrieker
                        } else if dy == 1 && (dx == 0 && dz.abs() == 3) {
                            sensor
                        } else if dy == 1 && is_ancient_city_chest(&city, x, y, z) {
                            chiseled
                        } else {
                            p.air
                        };
                        chunk.set(x, y, z, block);
                        if block == p.air {
                            mask.set_kind(lx, ly, lz, CaveKind::SpineEdge);
                        } else {
                            mask.set_kind(lx, ly, lz, CaveKind::Solid);
                        }
                        mask.add_flags(lx, ly, lz, CaveMask::FLAG_PROTECT);
                    }
                }
            }
        }
    }
}

/// 可选地表线索阶段：在繁茂洞窟上方种杜鹃灌丛，在硫磺洞窟上方开凿小型地表硫泉。
#[derive(Clone, Copy, Debug, Default)]
pub struct SurfaceClueStage {
    /// 可选洞穴生态方块表；缺失时平滑回退至基础调色板方块。
    pub eco: CaveEcologyBlocks,
}

impl SurfaceClueStage {
    /// 创建带指定生态方块表的地表线索阶段。
    pub const fn new(eco: CaveEcologyBlocks) -> Self {
        Self { eco }
    }
}

impl Stage for SurfaceClueStage {
    fn name(&self) -> &'static str {
        "cave-surface-clues"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let p = ctx.palette;
        for z in oz..oz + SIZE {
            // 硫泉水平延伸 ±1 格，扩 1 格邻居扫描后仅写当前区块内坐标，确保跨区块池岸对称。
            for sx in (ox - 1)..=(ox + SIZE) {
                let h = ctx.height.surface(ctx.seed, sx, z);
                if h <= SEA_LEVEL || h + 2 < oy || h - 2 >= oy + SIZE {
                    continue;
                }
                let cold = is_cold_biome(ctx.climate.biome(ctx.seed, sx, z));
                let Some(clue) = surface_clue_at(ctx.seed, cold, sx, z) else {
                    continue;
                };
                let in_x = |x: i64| (ox..ox + SIZE).contains(&x);
                match clue {
                    SurfaceClue::AzaleaTree if in_x(sx) => {
                        if chunk.get(sx, h + 1, z) == Some(p.air) {
                            chunk.set(sx, h + 1, z, self.eco.azalea_bush_or(p));
                        }
                        if chunk
                            .get(sx, h, z)
                            .is_some_and(|b| b == p.grass || b == p.dirt)
                        {
                            chunk.set(sx, h, z, self.eco.moss_layer_or(p));
                        }
                    }
                    SurfaceClue::SulfurSpring => {
                        if in_x(sx) {
                            if chunk.get(sx, h - 1, z).is_some() {
                                chunk.set(sx, h - 1, z, self.eco.potent_sulfur_or(p));
                            }
                            if chunk.get(sx, h, z).is_some() {
                                chunk.set(sx, h, z, p.water);
                            }
                        }
                        for rim_x in [sx - 1, sx + 1] {
                            if in_x(rim_x) && chunk.get(rim_x, h, z).is_some() {
                                chunk.set(rim_x, h, z, self.eco.sulfur_rock_or(p));
                            }
                        }
                    }
                    SurfaceClue::AzaleaTree => {}
                }
            }
        }
    }
}
