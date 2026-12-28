//! 只借用当前已加载的体素和方块表，供场景缓存、光照叠加和镜头效果采样。

use super::submerged::Submerged;
use glam::DVec3;
use mw_player::{cell_at, CellVec};
use mw_world::{
    connection_mask, fluid, BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, Coord,
    FluidClass, Registry, World,
};

/// 一格的光照，各 0 到 15。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightLevels {
    /// 天光。
    pub sky: u8,
    /// 方块光。
    pub block: u8,
}

/// 把一格的光照字节拆成天光（高四位）和方块光（低四位）。
pub fn unpack_light(byte: u8) -> LightLevels {
    LightLevels {
        sky: byte >> 4,
        block: byte & 0x0f,
    }
}

/// 当前维度的只读场景视图。所有查询都只读现有数据，不请求加载区块。
pub struct WorldView<'a> {
    world: &'a World,
    registry: &'a Registry,
}

impl<'a> WorldView<'a> {
    /// 用这一帧的世界和方块表构造视图，不复制区块。
    pub fn new(world: &'a World, registry: &'a Registry) -> Self {
        Self { world, registry }
    }

    /// 区块已加载，并且里面不全是空气。
    pub fn has_blocks(&self, chunk: ChunkPos) -> bool {
        self.world.chunk(chunk).is_some_and(|c| !c.is_empty())
    }

    /// 按区块内下标遍历方块和光照字节。光照未到时按露天算，区块未到时返回 false。
    pub fn each_cell(&self, chunk: ChunkPos, mut each: impl FnMut(usize, BlockId, u8)) -> bool {
        let Some(blocks) = self.world.chunk(chunk) else {
            return false;
        };
        let light = self.world.light_chunk(chunk);
        for (at, block) in blocks.iter() {
            let i = at.index();
            each(i, block, light.map_or(0xf0, |l| l[i]));
        }
        true
    }

    /// 连接臂的方向位图，顺序同 `Face::ALL`。
    pub fn links(&self, at: BlockPos) -> u8 {
        connection_mask(self.world, self.registry, at)
    }

    /// 单点查询只返回已有光照，未算好时不使用网格的露天缺省值。
    pub fn light_at(&self, cell: CellVec) -> Option<LightLevels> {
        let pos = BlockPos::new(cell.x, cell.y, cell.z);
        let data = self.world.light_chunk(pos.chunk())?;
        Some(unpack_light(data[pos.local().index()]))
    }

    /// 查找脚下附近方块光在指定闭区间内的可站立空格，跳过未加载的格子。
    pub fn lit_ground(&self, feet: CellVec, min: u8, max: u8) -> Vec<CellVec> {
        const REACH: Coord = 16;
        const DOWN: Coord = 8;
        const UP: Coord = 6;
        let reg = self.registry;
        let block = |x, y, z| self.world.block(BlockPos::new(x, y, z));
        let mut out = Vec::new();
        for dx in -REACH..=REACH {
            for dz in -REACH..=REACH {
                let (x, z) = (feet.x + dx, feet.z + dz);
                for dy in -DOWN..=UP {
                    let y = feet.y + dy;
                    let cell = CellVec::new(x, y, z);
                    let open =
                        block(x, y, z).is_some_and(|id| !reg.is_solid(id) && !reg.is_liquid(id));
                    if open
                        && block(x, y - 1, z)
                            .is_some_and(|id| reg.is_solid(id) && reg.is_opaque(id))
                        && block(x, y + 1, z).is_some_and(|id| !reg.is_solid(id))
                        && self
                            .light_at(cell)
                            .is_some_and(|l| (min..=max).contains(&l.block))
                    {
                        out.push(cell);
                    }
                }
            }
        }
        out
    }

    /// 液面高度，非液体或未加载时为 `None`。
    pub fn liquid_top(&self, [x, y, z]: [Coord; 3]) -> Option<f32> {
        fluid::surface_y(self.world, self.registry, BlockPos::new(x, y, z))
    }

    /// 镜头在透明且不发光的液体里时，取头顶水面和眼前光照。
    /// 只有命中这类液体后才向宿主询问镜头是否处于干船舱。
    pub fn submerged_at(
        &self,
        eye: DVec3,
        in_dry_hull: impl FnOnce() -> bool,
    ) -> Option<Submerged> {
        const REACH: usize = 96;
        let info = fluid::submerged_in(self.world, self.registry, eye.to_array())?;
        let kind = self.registry.fluid_kind(info.kind)?;
        if !kind.translucent || kind.emission != 0 || in_dry_hull() {
            return None;
        }
        let cell = cell_at(eye);
        let mut top = BlockPos::new(cell.x, cell.y, cell.z);
        for _ in 0..REACH {
            if !fluid::is_full(self.world, self.registry, top, info) {
                break;
            }
            top = top.offset([0, 1, 0]);
        }
        let above = self.world.block(top.offset([0, 1, 0]));
        let surface = match above {
            Some(id) if fluid::lifts_surface(self.registry, id) => (top.y + 1) as f32,
            _ => fluid::surface_y(self.world, self.registry, top)?,
        };
        let light = self.light_at(cell)?;
        Some(Submerged {
            surface,
            sky: f32::from(light.sky) / 15.,
            lamp: f32::from(light.block) / 15.,
        })
    }

    /// 镜头所在点是否被熔岩覆盖。
    pub fn head_in_lava(&self, eye: DVec3) -> bool {
        fluid::submerged_in(self.world, self.registry, eye.to_array())
            .and_then(|info| self.registry.fluid_kind(info.kind))
            .is_some_and(|k| k.class == FluidClass::Lava)
    }
}
