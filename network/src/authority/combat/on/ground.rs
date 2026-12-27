//! 服务端世界的地面读数：方块取地形快照，固体、液体与发光按名称对齐参考注册表。
//!
//! 光照是估算：头顶没有挡光方块算露天（天光 15 扣天气），否则没有天光；方块光取附近发光方块
//! 按曼哈顿距离衰减的最大值，不考虑墙体阻隔。单机用逐格传播的光照，阴影边缘的数值会有出入。

use crate::authority::block_table::{reference, WalkDefs};
use crate::authority::presence::TerrainView;
use crate::authority::terrain::TerrainSnapshot;
use anyhow::Result;
use mw_mod_combat::host::{Cell, Ground};
use mw_world::{shift, BlockId, BlockPos, BlockRegistry, Coord, AIR};

/// 向上找遮挡的最大格数。
const SKY_SCAN: i32 = 64;
/// 找附近发光方块的半径。
const GLOW_RADIUS: i32 = 8;

#[derive(Clone, Copy, Default)]
pub(super) struct Flags {
    solid: bool,
    liquid: bool,
    opaque: bool,
    rock: bool,
    emission: u8,
}

/// 按存档方块编号列出每种方块的属性。参考表里没有的名称按实心不挡光处理，与方块规则表一致。
pub(super) fn flag_table(names: &[String]) -> Result<Vec<Flags>> {
    let reference = reference()?;
    Ok(names
        .iter()
        .enumerate()
        .map(|(i, name)| match reference.lookup(name) {
            Some(id) => Flags {
                solid: i != AIR.0 as usize && reference.is_solid(id),
                liquid: reference.is_liquid(id),
                opaque: reference.is_opaque(id),
                rock: matches!(
                    name.as_str(),
                    "base:stone"
                        | "base:deep_stone"
                        | "base:limestone"
                        | "base:sandstone"
                        | "base:moss_stone"
                ),
                emission: reference.emission(id),
            },
            None => Flags {
                solid: i != AIR.0 as usize,
                ..Flags::default()
            },
        })
        .collect())
}

pub(super) struct ServerGround<'a> {
    pub terrain: &'a TerrainSnapshot,
    pub flags: &'a [Flags],
    /// 整机的真实外形，和 `flags` 一样按存档方块编号排。
    pub hulls: &'a WalkDefs,
    /// 当前天气对天光的扣减。
    pub penalty: u8,
}

impl ServerGround<'_> {
    fn flags_at(&self, p: [Coord; 3]) -> Option<Flags> {
        let p = BlockPos::new(p[0], p[1], p[2]);
        let id: BlockId = self.terrain.chunks.get(&p.chunk())?.get(p.local());
        Some(self.flags.get(id.0 as usize).copied().unwrap_or_default())
    }

    fn open_sky(&self, p: [Coord; 3]) -> bool {
        for dy in 1..=SKY_SCAN {
            match self.flags_at(shift(p, [0, dy, 0])) {
                Some(f) if f.opaque => return false,
                Some(_) => {}
                // 上面没装入：不当作遮挡。
                None => return true,
            }
        }
        true
    }

    fn glow(&self, p: [Coord; 3]) -> u8 {
        let mut best = 0u8;
        for dx in -GLOW_RADIUS..=GLOW_RADIUS {
            for dy in -GLOW_RADIUS..=GLOW_RADIUS {
                for dz in -GLOW_RADIUS..=GLOW_RADIUS {
                    let d = (dx.abs() + dy.abs() + dz.abs()) as u8;
                    let Some(f) = self.flags_at(shift(p, [dx, dy, dz])) else {
                        continue;
                    };
                    best = best.max(f.emission.saturating_sub(d));
                }
            }
        }
        best
    }
}

impl Ground for ServerGround<'_> {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        let f = self.flags_at(p)?;
        let view = TerrainView(&self.terrain.chunks);
        let top = self.hulls.hull_top(&view, BlockPos::new(p[0], p[1], p[2]));
        Some(top.map_or(Cell::whole(f.solid, f.liquid), Cell::up_to))
    }

    fn cavern(&self, p: [Coord; 3]) -> bool {
        // 与地形岩石种类对齐。第一层顶板必须是岩石，不能穿过屋顶或未加载区块。
        if !self.flags_at(shift(p, [0, -1, 0])).is_some_and(|f| f.rock) {
            return false;
        }
        for dy in 0..=SKY_SCAN {
            let Some(f) = self.flags_at(shift(p, [0, dy, 0])) else {
                return false;
            };
            if f.solid || f.liquid {
                return dy >= 2 && f.rock;
            }
        }
        false
    }

    fn light(&self, p: [Coord; 3]) -> u8 {
        let sky = if self.open_sky(p) {
            15u8.saturating_sub(self.penalty)
        } else {
            0
        };
        sky.max(self.glow(p))
    }

    fn suffocates(&self, p: [Coord; 3]) -> bool {
        self.flags_at(p)
            .is_some_and(|f| f.solid && f.opaque && !f.liquid)
    }
}
