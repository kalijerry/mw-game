//! Tier 0 四座原创特色奇观与跨维度遗构的调度与公共构建器。
//!
//! 所有原型共享 `Tier::Wonder`（`cell = 2048`、`R_max = 128`、`min_dist = 1400`），
//! 与 Tier 1A 村庄保持 `>= 192` 格间距，纯底座 `--no-default-features` 下完整可探索。

mod arch;
mod citadel;
mod obelisk;
mod ring;
mod spec;

pub use spec::{
    select_wonder_archetype, wonder_age_profile, wonder_bounds, wonder_p_eff_permille,
    WonderArchetype, WonderParams, CITADEL_MIN_RADIUS, OBELISK_MIN_RADIUS, RING_MIN_RADIUS,
    WONDER_VILLAGE_MIN_DIST, WONDER_WEIGHTS,
};

use crate::compile::ChunkOp;
use crate::ir::Pass;
use crate::palette::BlockPalette;
use crate::sieve::PlannedSite;
use mw_world::BlockId;
use mw_worldgen::terrain::HeightSource;
use std::collections::{BTreeMap, BTreeSet};

/// 单座奇观构建输出：去重排序操作清单、受风化保护坐标与火源坐标。
pub struct WonderOutput {
    /// 按 `(pass, y, z, x)` 排序的去重操作列表。
    pub ops: Vec<ChunkOp>,
    /// 受风化保护的不可破坏契约件、宝箱、梯井、门洞与承重桥面坐标。
    pub protected: BTreeSet<[i64; 3]>,
    /// 火源坐标列表（周边避免积雪）。
    pub fires: Vec<[i64; 3]>,
    cells: BTreeMap<[i64; 3], ChunkOp>,
}

impl WonderOutput {
    fn new() -> Self {
        Self {
            ops: Vec::new(),
            protected: BTreeSet::new(),
            fires: Vec::new(),
            cells: BTreeMap::new(),
        }
    }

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

    pub(crate) fn ensure_chest_clear(&mut self, pos: [i64; 3], air: BlockId) {
        self.protected.insert(pos);
        for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, 1, 0]] {
            self.set(
                Pass::Excavate,
                [pos[0] + d[0], pos[1] + d[1], pos[2] + d[2]],
                air,
                true,
            );
        }
    }

    fn finalize(&mut self) {
        self.ops = std::mem::take(&mut self.cells).into_values().collect();
        self.ops
            .sort_by_key(|op| (op.pass, op.world[1], op.world[2], op.world[0]));
    }
}

/// 生成指定 Tier 0 奇观的完整确定性操作集合。
pub fn build_wonder_output(
    seed: i64,
    site: &PlannedSite,
    arch: WonderArchetype,
    height: &dyn HeightSource,
    palette: &BlockPalette,
) -> WonderOutput {
    let mut out = WonderOutput::new();
    let p = WonderParams::from_site_id(site.id, arch);
    match arch {
        WonderArchetype::CavernCitadel => citadel::build(seed, site, palette, &mut out),
        WonderArchetype::WindcarvedArch => arch::build(site, p, height, palette, &mut out),
        WonderArchetype::ResonanceRing => ring::build(site, p, height, palette, &mut out),
        WonderArchetype::RiftObelisk => obelisk::build(site, height, palette, &mut out),
    }
    out.finalize();
    out
}
