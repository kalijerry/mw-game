//! 小村阶段。按预设选择原有平地布局或夯实的山坡台基。

use crate::{block_at, sites_in, Cell, Site, RADIUS};
use mw_world::BlockId;
use mw_worldgen::versioning::DEFAULT_PRESET;
use mw_worldgen::{access::SIZE, ChunkAccess, GenCtx, Stage, WorldGen};

/// 用到的方块名，顺序与 [`Cell`] 一致。
pub const BLOCKS: [&str; 9] = [
    "base:air",
    "base:grass",
    "base:dirt",
    "base:log",
    "base:planks",
    "base:cobble",
    "base:glass",
    "base:lantern",
    "base:water",
];

/// 小村的生成阶段。
pub struct HamletStage {
    blocks: [BlockId; BLOCKS.len()],
}

impl HamletStage {
    /// 按名字找方块；缺任何一种返回 `None`。空气固定是 0 号。
    pub fn new(lookup: impl Fn(&str) -> Option<BlockId>) -> Option<Self> {
        let mut blocks = [BlockId(0); BLOCKS.len()];
        for (slot, name) in blocks.iter_mut().zip(BLOCKS).skip(1) {
            *slot = lookup(name)?;
        }
        Some(Self { blocks })
    }

    // 平台居中挖填，房屋与井下夯入碎石，向下接进原坡至少三格。
    // 按列先找天然基底，跨垂直区块也写入同样深度的地基。
    fn terrace(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess, site: &Site) {
        let (ox, oy, oz) = chunk.origin();
        for z in oz.max(site.z - RADIUS)..=(oz + SIZE - 1).min(site.z + RADIUS) {
            for x in ox.max(site.x - RADIUS)..=(ox + SIZE - 1).min(site.x + RADIUS) {
                let bed = ctx.height.surface(ctx.seed, x, z);
                let bottom = bed.min(site.y) - 3;
                let paved = matches!(
                    block_at(site, x, site.y, z),
                    Some(Cell::Cobble | Cell::Water)
                );
                for y in oy.max(bottom)..=oy + SIZE - 1 {
                    if y > site.y + 8 {
                        // 树干随整平被移除时一并清除其高处枝叶。
                        if chunk.get(x, y, z).is_some_and(|id| ctx.palette.is_tree(id)) {
                            chunk.set(x, y, z, self.id(Cell::Air));
                        }
                        continue;
                    }
                    let cell = if y < site.y && (paved || y <= site.y - 3) {
                        Cell::Cobble
                    } else {
                        block_at(site, x, y, z).unwrap_or(Cell::Dirt)
                    };
                    chunk.set(x, y, z, self.id(cell));
                }
            }
        }
    }

    fn id(&self, cell: Cell) -> BlockId {
        self.blocks[cell as usize]
    }
}

impl Stage for HamletStage {
    fn name(&self) -> &'static str {
        "hamlets"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let max = [ox + SIZE - 1, oz + SIZE - 1];
        let mountains = ctx.height.mountains().is_some();
        // 中间平台相对天然地面最多高低四格，树冠还可能跨列伸入占地。
        if mountains
            && ctx
                .height
                .surface_bounds(ctx.seed, ox, oz)
                .is_some_and(|(low, high)| oy + SIZE <= low - 11 || oy > high + 32)
        {
            return;
        }
        for site in sites_in(ctx.seed, ctx.height, [ox, oz], max) {
            if mountains {
                self.terrace(ctx, chunk, &site);
                continue;
            }
            for y in oy.max(1)..oy + SIZE {
                for z in oz..oz + SIZE {
                    for x in ox..ox + SIZE {
                        if let Some(cell) = block_at(&site, x, y, z) {
                            chunk.set(x, y, z, self.id(cell));
                        }
                    }
                }
            }
        }
    }
}

/// 默认预设在树后生成，山海大陆在全部装饰和松散层之后整平并建村。
pub fn dress(
    mut gen: WorldGen,
    preset: &str,
    lookup: impl Fn(&str) -> Option<BlockId>,
) -> WorldGen {
    if let Some(map) = gen.height.mountains() {
        if map.permits_settlements() {
            if let Some(stage) = HamletStage::new(lookup) {
                gen.stages.push(Box::new(stage));
            }
        }
    } else if preset == DEFAULT_PRESET {
        if let Some(stage) = HamletStage::new(lookup) {
            gen.insert_after("trees", Box::new(stage));
        }
    }
    gen
}
