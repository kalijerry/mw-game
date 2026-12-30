//! 遗迹与浮礁的世界生成阶段实现，负责将逻辑方块映射为具体 [`BlockId`] 并写入区块。

use crate::{
    anchor_in_cell, island_block_at, island_in_cell, plan_ruin, ruin_block_at, ruin_reach,
    IslandBlock, IslandConfig, RuinBlock, RuinConfig, SeededRolls, Theme,
};
use mw_world::BlockId;
use mw_worldgen::{access::SIZE, ChunkAccess, GenCtx, Palette, Stage, WorldGen};

/// 分层遗迹各类逻辑方块对应的实际方块 ID 表。
#[derive(Clone, Copy, Debug)]
pub struct RuinBlocks {
    /// 空气方块 ID。
    pub air: BlockId,
    /// 完好墙砖方块 ID。
    pub brick: BlockId,
    /// 裂纹墙砖方块 ID。
    pub brick_cracked: BlockId,
    /// 地板方块 ID。
    pub floor: BlockId,
    /// 柱子方块 ID。
    pub pillar: BlockId,
    /// 楼梯方块 ID。
    pub stair: BlockId,
    /// 宝箱方块 ID。
    pub chest: BlockId,
    /// 地表标记方块 ID。
    pub marker: BlockId,
    /// 1..=3 级封门方块 ID。
    pub doors: [BlockId; 3],
    /// 与能级封门分开，供探岩杆发现这条捷径。
    pub hidden_door: BlockId,
    /// 档案柜：近域、远域、深层。
    pub archives: [BlockId; 3],
}

impl RuinBlocks {
    /// 将遗迹逻辑方块映射为对应的 [`BlockId`]。
    pub fn id(&self, block: RuinBlock) -> BlockId {
        use RuinBlock::*;
        match block {
            Air => self.air,
            Brick => self.brick,
            BrickCracked => self.brick_cracked,
            Floor => self.floor,
            Pillar => self.pillar,
            Stair => self.stair,
            Chest => self.chest,
            Marker => self.marker,
            Door(n @ 1..=3) => self.doors[usize::from(n - 1)],
            Door(_) => self.brick,
            HiddenDoor => self.hidden_door,
            Archive(kind) => self.archives[kind as usize],
        }
    }
}

/// 各数组依次为晶石、熔渣、冻土三个主题。
#[derive(Debug, Clone, Copy)]
pub struct IslandBlocks {
    /// 基底岩体方块 ID。
    pub rock: [BlockId; 3],
    /// 表土方块 ID。
    pub soil: [BlockId; 3],
    /// 岛心核心方块 ID。
    pub core: [BlockId; 3],
    /// 能量簇方块 ID。
    pub cluster: [BlockId; 3],
    /// 特产资源方块 ID。
    pub specialty: [BlockId; 3],
    /// 岛体矿格方块 ID。
    pub ore: [BlockId; 3],
    /// 簇下露头：晶石、熔渣、冻土。冻土没有露头方块，为 `None`。
    pub outcrop: [Option<BlockId>; 3],
}

impl IslandBlocks {
    /// 将指定主题下的浮礁逻辑方块映射为对应的 [`BlockId`]。
    pub fn id(&self, theme: Theme, block: IslandBlock) -> BlockId {
        use IslandBlock::*;
        let ids = match block {
            Rock => self.rock,
            Soil => self.soil,
            Core => self.core,
            Cluster => self.cluster,
            Specialty => self.specialty,
            Ore => self.ore,
            Outcrop => {
                let i = theme as usize;
                return self.outcrop[i].unwrap_or(self.rock[i]);
            }
        };
        ids[theme as usize]
    }
}

fn visit(
    chunk: &mut dyn ChunkAccess,
    cell: i64,
    mut f: impl FnMut(&mut dyn ChunkAccess, i64, i64),
) {
    let (x, y, z) = chunk.origin();
    if cell <= 0 || y + SIZE <= 1 {
        return;
    }
    let range = |p: i64| p.div_euclid(cell)..=(p + SIZE - 1).div_euclid(cell);
    for cx in range(x) {
        for cz in range(z) {
            f(chunk, cx, cz);
        }
    }
}

fn fill(
    chunk: &mut dyn ChunkAccess,
    min: [i64; 3],
    max: [i64; 3],
    at: impl Fn(i64, i64, i64) -> Option<BlockId>,
) {
    let (ox, oy, oz) = chunk.origin();
    let range = |p: i64, i: usize| p.max(min[i])..=(p + SIZE - 1).min(max[i]);
    for y in 1.max(oy).max(min[1])..=(oy + SIZE - 1).min(max[1]) {
        for z in range(oz, 2) {
            for x in range(ox, 0) {
                if let Some(id) = at(x, y, z) {
                    chunk.set(x, y, z, id);
                }
            }
        }
    }
}

/// 将分层遗迹写入区块的生成阶段。
#[derive(Clone, Copy, Debug)]
pub struct RuinStage {
    /// 遗迹布局与准入配置。
    pub cfg: RuinConfig,
    /// 逻辑方块到 [`BlockId`] 的映射表。
    pub blocks: RuinBlocks,
}

impl Stage for RuinStage {
    fn name(&self) -> &'static str {
        "ruins"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let rolls = SeededRolls { seed: ctx.seed };
        visit(chunk, self.cfg.cell, |chunk, cx, cz| {
            let Some(a) = anchor_in_cell(&self.cfg, &rolls, ctx.height, ctx.seed, cx, cz) else {
                return;
            };
            let d = ruin_reach();
            let (ox, oy, oz) = chunk.origin();
            let overlaps = |origin: i64, min: i64, max: i64| origin <= max && origin + SIZE > min;
            if !overlaps(ox, a.x - d, a.x + d)
                || !overlaps(oy, a.surface - 24, a.surface + 3)
                || !overlaps(oz, a.z - d, a.z + d)
            {
                return;
            }
            let p = plan_ruin(a, &rolls, cx, cz);
            fill(
                chunk,
                [a.x - d, a.surface - 24, a.z - d],
                [a.x + d, a.surface + 3, a.z + d],
                |x, y, z| ruin_block_at(&p, &rolls, x, y, z).map(|b| self.blocks.id(b)),
            );
        });
    }
}

/// 将浮礁写入区块的生成阶段。
#[derive(Clone, Copy, Debug)]
pub struct IslandStage {
    /// 浮礁布局与几何配置。
    pub cfg: IslandConfig,
    /// 逻辑方块到 [`BlockId`] 的映射表。
    pub blocks: IslandBlocks,
}

impl Stage for IslandStage {
    fn name(&self) -> &'static str {
        "islands"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let rolls = SeededRolls { seed: ctx.seed };
        visit(chunk, self.cfg.cell, |chunk, cx, cz| {
            let Some(p) = island_in_cell(&self.cfg, &rolls, cx, cz) else {
                return;
            };
            let [x, y, z] = p.center;
            let d = p.radius;
            fill(
                chunk,
                [x - d, y - p.thickness, z - d],
                [x + d, y + 1, z + d],
                |x, y, z| island_block_at(&p, &rolls, x, y, z).map(|b| self.blocks.id(p.theme, b)),
            );
        });
    }
}

/// 不安装地面地形、矿床、树木或流体田阶段。
pub fn island_worldgen(seed: i64, palette: Palette, stage: IslandStage) -> WorldGen {
    let mut world = WorldGen::standard(seed, palette);
    world.stages = vec![Box::new(stage)];
    world
}
