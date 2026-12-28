//! 在载具方块里认出拼好的炮塔。

use mw_gunnery::{Caliber, Mount, Part, PartKind};
use mw_space_store::Space;
use mw_world::{coord, delta, BlockId, BlockPos, BlockRegistry};

/// 一节炮管最多往外数几节，比重炮上限多一节，好认出超长。
const LONGEST: i32 = 11;

/// 炮塔部件的方块编号。
#[derive(Clone, Copy, Debug)]
pub struct GunBlocks {
    light_ring: BlockId,
    heavy_ring: BlockId,
    barrel: BlockId,
    loader: BlockId,
}

impl GunBlocks {
    /// 按名字从方块表查；没装这些方块的表返回 `None`。
    #[must_use]
    pub fn read(registry: &impl BlockRegistry) -> Option<Self> {
        Some(Self {
            light_ring: registry.lookup("base:gun_ring_light")?,
            heavy_ring: registry.lookup("base:gun_ring_heavy")?,
            barrel: registry.lookup("base:gun_barrel")?,
            loader: registry.lookup("base:gun_loader")?,
        })
    }

    /// 座圈的口径；不是座圈返回 `None`。
    #[must_use]
    pub fn ring(&self, block: BlockId) -> Option<Caliber> {
        if block == self.light_ring {
            Some(Caliber::Light)
        } else if block == self.heavy_ring {
            Some(Caliber::Heavy)
        } else {
            None
        }
    }
}

/// 载具上的一座炮塔。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GunSeat {
    /// 座圈在载具空间里的格。
    pub ring: BlockPos,
    /// 拼装结果，坐标相对 `origin`。
    pub mount: Mount,
}

/// 认出 `space` 里拼得成的全部炮塔，按座圈位置排序。`origin` 同 [`crate::CraftHull::origin`]。
#[must_use]
pub fn turrets(space: &Space, blocks: &GunBlocks, origin: BlockPos) -> Vec<GunSeat> {
    let mut out: Vec<GunSeat> = space
        .cells()
        .into_iter()
        .filter_map(|(ring, id)| {
            let caliber = blocks.ring(id)?;
            let mount = assemble(space, blocks, origin, ring, caliber)?;
            Some(GunSeat { ring, mount })
        })
        .collect();
    out.sort_by_key(|s| (s.ring.x, s.ring.y, s.ring.z));
    out
}

fn assemble(
    space: &Space,
    blocks: &GunBlocks,
    origin: BlockPos,
    ring: BlockPos,
    caliber: Caliber,
) -> Option<Mount> {
    let local = |p: BlockPos| {
        [
            delta(p.x, origin.x),
            delta(p.y, origin.y),
            delta(p.z, origin.z),
        ]
    };
    let at = |dx: i32, dy: i32, dz: i32| {
        BlockPos::new(ring.x + coord(dx), ring.y + coord(dy), ring.z + coord(dz))
    };
    let part = |kind, p| Part {
        kind,
        caliber,
        cell: local(p),
    };
    let mut parts = vec![part(PartKind::Ring, ring)];
    let below = at(0, -1, 0);
    if space.get(below) == blocks.loader {
        parts.push(part(PartKind::Loader, below));
    }
    for (dx, dz) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
        for k in 1..=LONGEST {
            let p = at(dx * k, 1, dz * k);
            if space.get(p) != blocks.barrel {
                break;
            }
            parts.push(part(PartKind::Barrel, p));
        }
    }
    Mount::assemble(&parts).ok()
}
