//! 在干地高差仅一格的位置铺松散层。采样跨越区块边界，只读同一份基底。

use super::{ChunkAccess, GenCtx, Palette, SIZE};
use crate::Stage;
use mw_world::{Aabb, BlockDef, BlockId, BlockRegistry, Coord, Registry, Shape, AIR};

const MATERIALS: [&str; 4] = ["grass", "dirt", "gravel", "snow"];

/// 每种基底对应七档松散层；第八档仍为原来的整格。
#[derive(Clone, Debug)]
pub struct LooseLayers([(BlockId, [BlockId; 7]); MATERIALS.len()]);

/// 现有方块都登记完后再追加。视觉、选取与身体碰撞共用一套盒子。
pub fn register_loose_layers(reg: &mut Registry) -> Result<LooseLayers, String> {
    let mut layers = LooseLayers([(AIR, [AIR; 7]); MATERIALS.len()]);
    for ((base, ids), material) in layers.0.iter_mut().zip(MATERIALS) {
        *base = reg.lookup(&format!("base:{material}")).ok_or("缺少基底")?;
        let textures = reg.def(*base).ok_or("缺少基底纹理")?.textures;
        for (id, n) in ids.iter_mut().zip(1..=7) {
            let mut d = BlockDef::solid(&format!("base:loose_{material}_{n}"), 0);
            d.textures = textures;
            d.opaque = false;
            d.needs_support = true;
            d.break_ms = 0;
            let slab = Aabb::new([0, 0, 0], [32, n * 4, 32]);
            d.shape = Shape::Boxes([slab].into());
            *id = reg.register(d)?;
        }
    }
    Ok(layers)
}

impl Palette {
    /// 供需要生成平缓地表的宿主，在其余方块之后登记并绑定。
    pub fn with_loose_layers(mut self, reg: &mut Registry) -> Result<Self, String> {
        self.loose_layers = Some(register_loose_layers(reg)?);
        Ok(self)
    }
}

/// 八邻域内向上一级的格子各贡献两份，向下一级抵消一份。
/// 平地、陡坎、水边及封闭坑口不铺层。
fn eighths(ctx: &GenCtx, x: Coord, z: Coord, bed: Coord) -> Option<usize> {
    let (mut up, mut down) = (0, 0);
    for dx in -1..=1 {
        for dz in -1..=1 {
            let c = ctx
                .height
                .land_column(x.checked_add(dx)?, z.checked_add(dz)?)?;
            if c.level != c.bed || c.bed.abs_diff(bed) > 1 {
                return None;
            }
            up += Coord::from(c.bed > bed);
            down += Coord::from(c.bed < bed);
        }
    }
    (up > 0 && up < 8).then(|| (2 * up - down).clamp(1, 7) as usize)
}

impl Stage for LooseLayers {
    fn name(&self) -> &'static str {
        "loose_layers"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        if ctx
            .height
            .surface_bounds(ctx.seed, ox, oz)
            .is_some_and(|(low, high)| oy > high + 1 || oy + SIZE <= low + 1)
        {
            return;
        }
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let Some(c) = ctx.height.land_column(x, z) else {
                    continue;
                };
                let y = c.bed + 1;
                if c.level != c.bed || chunk.get(x, y, z) != Some(AIR) {
                    continue;
                }
                if chunk.get(x, c.bed, z).is_some_and(|id| id != c.top) {
                    continue;
                }
                let Some((_, ids)) = self.0.iter().find(|(id, _)| *id == c.top) else {
                    continue;
                };
                if let Some(n) = eighths(ctx, x, z, c.bed) {
                    chunk.set(x, y, z, ids[n - 1]);
                }
            }
        }
    }
}
