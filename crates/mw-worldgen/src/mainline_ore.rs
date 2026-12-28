//! 主世界深层晶矿（`base:ore_deep_crystal`）与裂隙岩（`base:rift_stone`）确定性生成阶段。
//!
//! 仅在调用方通过 [`MainlineBlocks`] 注入对应 [`BlockId`] 时写入方块；
//! 两者均未注入时直接返回，对既有世界生成零影响。

use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash3};
use crate::lava::LAKE_TOP;
use crate::mainline::MainlineBlocks;
use crate::palette::{BlockId, Palette};
use mw_world::Coord;

/// 深层晶矿团单元门控盐值。
const SALT_DEEP_CRYSTAL_GATE: u32 = 0xF80;
/// 深层晶矿团边缘缺角盐值。
const SALT_DEEP_CRYSTAL_RIM: u32 = 0xF81;
/// 深层裂隙岩脉单元门控盐值。
const SALT_RIFT_SEAM_GATE: u32 = 0xF82;
/// 深层裂隙岩脉边缘缺角盐值。
const SALT_RIFT_SEAM_RIM: u32 = 0xF83;
/// 熔岩湖邻近岩壁转化为裂隙岩的盐值。
const SALT_RIFT_LAVA_RIM: u32 = 0xF84;

/// 深层晶矿最低生成高度（严格高于 `y=0` 基岩）。
pub const DEEP_CRYSTAL_MIN_Y: Coord = 2;
/// 深层晶矿最高生成高度（位于深岩层 `y<=24` 内）。
pub const DEEP_CRYSTAL_MAX_Y: Coord = 22;
/// 裂隙岩脉最低生成高度（围绕 `LAKE_TOP = 14`）。
pub const RIFT_STONE_MIN_Y: Coord = 10;
/// 裂隙岩脉最高生成高度（围绕 `LAKE_TOP = 14`）。
pub const RIFT_STONE_MAX_Y: Coord = 18;

pub(crate) const DEEP_CRYSTAL_PERMILLE: u64 = 550;
pub(crate) const DEEP_CRYSTAL_RADIUS: Coord = 2;
pub(crate) const RIFT_SEAM_PERMILLE: u64 = 500;
pub(crate) const RIFT_SEAM_RADIUS: Coord = 2;
const RIFT_LAVA_RIM_PCT: u64 = 45;

struct VeinSpec {
    salt_gate: u32,
    salt_rim: u32,
    y_min: Coord,
    y_max: Coord,
    permille: u64,
    radius: Coord,
    block: BlockId,
}

/// 在深岩层按确定性散点注入 `base:ore_deep_crystal` 与 `base:rift_stone` 的生成阶段。
#[derive(Clone, Copy, Debug)]
pub struct MainlineOreStage {
    blocks: MainlineBlocks,
}

impl MainlineOreStage {
    /// 使用调用方注入的方块槽位构造深层晶矿与裂隙岩阶段。
    pub const fn new(blocks: MainlineBlocks) -> Self {
        Self { blocks }
    }
}

impl Stage for MainlineOreStage {
    fn name(&self) -> &'static str {
        "mainline-ores"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        if self.blocks.ore_deep_crystal.is_none() && self.blocks.rift_stone.is_none() {
            return;
        }
        if let Some(rift) = self.blocks.rift_stone {
            place_lava_rim_rift(ctx, chunk, rift);
            place_veins(
                ctx,
                chunk,
                &VeinSpec {
                    salt_gate: SALT_RIFT_SEAM_GATE,
                    salt_rim: SALT_RIFT_SEAM_RIM,
                    y_min: RIFT_STONE_MIN_Y.max(1),
                    y_max: RIFT_STONE_MAX_Y,
                    permille: RIFT_SEAM_PERMILLE,
                    radius: RIFT_SEAM_RADIUS,
                    block: rift,
                },
            );
        }
        if let Some(crystal) = self.blocks.ore_deep_crystal {
            place_veins(
                ctx,
                chunk,
                &VeinSpec {
                    salt_gate: SALT_DEEP_CRYSTAL_GATE,
                    salt_rim: SALT_DEEP_CRYSTAL_RIM,
                    y_min: DEEP_CRYSTAL_MIN_Y,
                    y_max: DEEP_CRYSTAL_MAX_Y,
                    permille: DEEP_CRYSTAL_PERMILLE,
                    radius: DEEP_CRYSTAL_RADIUS,
                    block: crystal,
                },
            );
        }
    }
}

fn cell_anchor(seed: i64, spec: &VeinSpec, cell: [Coord; 3]) -> Option<[Coord; 3]> {
    let h = hash3(seed, spec.salt_gate, cell[0], cell[1], cell[2]);
    if below(h, 1000) >= spec.permille {
        return None;
    }
    let coord = |axis: u32| -> Option<Coord> {
        let off = below(h.rotate_left(16 + axis * 16), SIZE as u64) as Coord;
        cell[axis as usize].checked_mul(SIZE)?.checked_add(off)
    };
    let pos = [coord(0)?, coord(1)?, coord(2)?];
    (spec.y_min..=spec.y_max).contains(&pos[1]).then_some(pos)
}

fn place_veins(ctx: &GenCtx, chunk: &mut dyn ChunkAccess, spec: &VeinSpec) {
    let (ox, oy, oz) = chunk.origin();
    let max_cy = oy.saturating_add(SIZE - 1);
    if max_cy < spec.y_min.saturating_sub(spec.radius)
        || oy > spec.y_max.saturating_add(spec.radius)
    {
        return;
    }
    let base = [
        ox.div_euclid(SIZE),
        oy.div_euclid(SIZE),
        oz.div_euclid(SIZE),
    ];
    for dz in -1..=1 {
        let Some(cz) = base[2].checked_add(dz) else {
            continue;
        };
        for dy in -1..=1 {
            let Some(cy) = base[1].checked_add(dy) else {
                continue;
            };
            for dx in -1..=1 {
                let Some(cx) = base[0].checked_add(dx) else {
                    continue;
                };
                if let Some(a) = cell_anchor(ctx.seed, spec, [cx, cy, cz]) {
                    fill_vein(ctx, chunk, spec, a);
                }
            }
        }
    }
}

fn fill_vein(ctx: &GenCtx, chunk: &mut dyn ChunkAccess, spec: &VeinSpec, anchor: [Coord; 3]) {
    let (ox, oy, oz) = chunk.origin();
    let r = spec.radius;
    let x0 = anchor[0].saturating_sub(r).max(ox);
    let x1 = anchor[0].saturating_add(r).min(ox.saturating_add(SIZE - 1));
    let y0 = anchor[1]
        .saturating_sub(r)
        .max(oy)
        .max(spec.y_min.saturating_sub(1).max(1));
    let y1 = anchor[1]
        .saturating_add(r)
        .min(oy.saturating_add(SIZE - 1))
        .min(spec.y_max.saturating_add(1).min(24));
    let z0 = anchor[2].saturating_sub(r).max(oz);
    let z1 = anchor[2].saturating_add(r).min(oz.saturating_add(SIZE - 1));

    let inner_r = (r - 1).max(0);
    for z in z0..=z1 {
        let dz = z - anchor[2];
        for y in y0..=y1 {
            let dy = y - anchor[1];
            for x in x0..=x1 {
                let dx = x - anchor[0];
                let d2 = dx * dx + dy * dy + dz * dz;
                let rim = d2 > inner_r * inner_r;
                if d2 > r * r || (rim && below(hash3(ctx.seed, spec.salt_rim, x, y, z), 100) < 35) {
                    continue;
                }
                if chunk.get(x, y, z).is_some_and(|b| ctx.palette.is_rock(b))
                    && y < ctx.height.surface(ctx.seed, x, z) - 4
                {
                    chunk.set(x, y, z, spec.block);
                }
            }
        }
    }
}

fn touches_lava(chunk: &dyn ChunkAccess, palette: &Palette, x: Coord, y: Coord, z: Coord) -> bool {
    let lava = palette.lava.source;
    const DIRS: [(Coord, Coord, Coord); 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];
    DIRS.iter().any(|&(dx, dy, dz)| {
        let (Some(nx), Some(ny), Some(nz)) =
            (x.checked_add(dx), y.checked_add(dy), z.checked_add(dz))
        else {
            return false;
        };
        chunk.get(nx, ny, nz) == Some(lava)
    })
}

fn place_lava_rim_rift(ctx: &GenCtx, chunk: &mut dyn ChunkAccess, rift: BlockId) {
    let (ox, oy, oz) = chunk.origin();
    let y0 = oy.max(RIFT_STONE_MIN_Y.max(1));
    let y1 = oy.saturating_add(SIZE - 1).min(LAKE_TOP + 1);
    if y0 > y1 {
        return;
    }
    let x1 = ox.saturating_add(SIZE - 1);
    let z1 = oz.saturating_add(SIZE - 1);
    for z in oz..=z1 {
        for y in y0..=y1 {
            for x in ox..=x1 {
                if !chunk.get(x, y, z).is_some_and(|b| ctx.palette.is_rock(b)) {
                    continue;
                }
                if touches_lava(chunk, ctx.palette, x, y, z)
                    && below(hash3(ctx.seed, SALT_RIFT_LAVA_RIM, x, y, z), 100) < RIFT_LAVA_RIM_PCT
                {
                    chunk.set(x, y, z, rift);
                }
            }
        }
    }
}
