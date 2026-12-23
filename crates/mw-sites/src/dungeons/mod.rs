//! Tier 2 六座原创立体地牢与吸纳经典四层蛇形遗迹变体的调度与公共构建器。
//!
//! 所有原型共享 `Tier::Dungeon`（`cell = 256`、`R_max = 48`、`min_dist = 140`），
//! 地表入口对齐站点锚点 `(anchor[0], anchor[2])`，距 Tier 1A 村庄 `>= 80`。

mod aqueduct;
mod catacomb;
mod classic_ruin;
mod fungal;
mod glacial;
mod mine;
mod spec;
mod volcanic;

pub use spec::{
    dungeon_age_profile, dungeon_bounds, dungeon_p_eff_permille, select_dungeon_archetype,
    DungeonArchetype, DungeonParams, DUNGEON_WEIGHTS,
};

use crate::compile::ChunkOp;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_world::BlockId;
use mw_worldgen::terrain::HeightSource;
use std::collections::{BTreeMap, BTreeSet};

/// 垂直入口井道记录（在主体房间全部写入后再执行开凿与补梯，防止顶板封死入口）。
struct ShaftSpec {
    ax: i64,
    az: i64,
    top_y: i64,
    bottom_y: i64,
    wall: BlockId,
    ladder: BlockId,
    air: BlockId,
}

/// 单座地牢构建输出：操作清单、受风化保护坐标与可选火源/热源坐标。
pub struct DungeonOutput {
    /// 按 `(pass, y, z, x)` 排序的去重操作列表。
    pub ops: Vec<ChunkOp>,
    /// 受风化保护的设施、梯井、门洞与重力陷阱坐标。
    pub protected: BTreeSet<[i64; 3]>,
    /// 火源坐标列表（周边避免积雪）。
    pub fires: Vec<[i64; 3]>,
    cells: BTreeMap<[i64; 3], ChunkOp>,
    shafts: Vec<ShaftSpec>,
}

impl DungeonOutput {
    fn new() -> Self {
        Self {
            ops: Vec::new(),
            protected: BTreeSet::new(),
            fires: Vec::new(),
            cells: BTreeMap::new(),
            shafts: Vec::new(),
        }
    }

    /// 写入体素（同一坐标采用后写覆盖先写，彻底避免 `Pass::Shell` 重新封死已开凿门洞）。
    pub(crate) fn set(&mut self, pass: Pass, world: [i64; 3], block: BlockId, protect: bool) {
        if (1..255).contains(&world[1]) {
            self.cells.insert(world, ChunkOp { pass, world, block });
            if protect {
                self.protected.insert(world);
            }
        }
    }

    pub(crate) fn fill(
        &mut self,
        pass: Pass,
        min: [i64; 3],
        max: [i64; 3],
        block: BlockId,
        protect: bool,
    ) {
        for y in min[1].max(1)..=max[1].min(254) {
            for z in min[2]..=max[2] {
                for x in min[0]..=max[0] {
                    self.set(pass, [x, y, z], block, protect);
                }
            }
        }
    }

    pub(crate) fn hollow(
        &mut self,
        min: [i64; 3],
        max: [i64; 3],
        wall: BlockId,
        floor: BlockId,
        air: BlockId,
    ) {
        self.fill(Pass::Shell, min, max, wall, false);
        self.fill(
            Pass::Foundation,
            [min[0], min[1], min[2]],
            [max[0], min[1], max[2]],
            floor,
            false,
        );
        if min[0] < max[0] - 1 && min[1] < max[1] - 1 && min[2] < max[2] - 1 {
            self.fill(
                Pass::Excavate,
                [min[0] + 1, min[1] + 1, min[2] + 1],
                [max[0] - 1, max[1] - 1, max[2] - 1],
                air,
                false,
            );
        }
    }

    /// 记录一条从地表向下贯通至 `bottom_y` 的 `3×3` 竖井及不断裂梯道（主体房间构建后统一开凿）。
    pub(crate) fn entry_shaft(
        &mut self,
        xz: [i64; 2],
        top_y: i64,
        bottom_y: i64,
        wall: BlockId,
        ladder: BlockId,
        air: BlockId,
    ) {
        self.shafts.push(ShaftSpec {
            ax: xz[0],
            az: xz[1],
            top_y,
            bottom_y,
            wall,
            ladder,
            air,
        });
    }

    fn apply_shafts(&mut self) {
        let shafts = std::mem::take(&mut self.shafts);
        for s in shafts {
            let y0 = s.bottom_y.max(2);
            let y1 = s.top_y.min(253);
            for y in y0..=y1 {
                for dz in -2..=2 {
                    for dx in -2..=2 {
                        let p = [s.ax + dx, y, s.az + dz];
                        if dx.abs() == 2 || dz.abs() == 2 {
                            // 保留已开凿的空气洞口与已放置的门/设施，仅补齐实心外井壁。
                            if !self.cells.contains_key(&p) {
                                self.set(Pass::Shell, p, s.wall, false);
                            }
                        } else {
                            self.set(Pass::Excavate, p, s.air, true);
                        }
                    }
                }
                self.set(Pass::Fixtures, [s.ax, y, s.az - 1], s.ladder, true);
            }
            // 地表开口上方保留 3×3×3 净空，防止被地形或门楣封死。
            for dy in 1..=3 {
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        self.set(Pass::Excavate, [s.ax + dx, y1 + dy, s.az + dz], s.air, true);
                    }
                }
            }
        }
    }

    fn finalize(&mut self) {
        self.apply_shafts();
        self.ops = std::mem::take(&mut self.cells).into_values().collect();
        self.ops
            .sort_by_key(|op| (op.pass, op.world[1], op.world[2], op.world[0]));
    }
}

/// 生成指定 Tier 2 地牢或经典遗迹变体的完整确定性操作集合。
pub fn build_dungeon_output(
    seed: i64,
    site: &PlannedSite,
    arch: DungeonArchetype,
    height: &dyn HeightSource,
    palette: &BlockPalette,
) -> DungeonOutput {
    let mut out = DungeonOutput::new();
    let p = DungeonParams::from_site_id(site.id, arch);
    match arch {
        DungeonArchetype::ShaftMine => {
            mine::build(seed, site, p, height, palette, &mut out);
        }
        DungeonArchetype::SunkenAqueduct => {
            aqueduct::build(seed, site, height, palette, &mut out);
        }
        DungeonArchetype::FungalSanctuary => {
            fungal::build(seed, site, height, palette, &mut out);
        }
        DungeonArchetype::GlacialFissure => {
            glacial::build(seed, site, height, palette, &mut out);
        }
        DungeonArchetype::VolcanicPump => {
            volcanic::build(seed, site, height, palette, &mut out);
        }
        DungeonArchetype::BuriedCatacomb => {
            catacomb::build(seed, site, height, palette, &mut out);
        }
        DungeonArchetype::ClassicRuin => {
            classic_ruin::build(seed, site, height, palette, &mut out);
        }
    }
    out.finalize();
    out
}
