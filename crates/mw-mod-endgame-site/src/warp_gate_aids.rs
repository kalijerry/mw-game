//! 门周围的工装：吊机摆在门核心四个方位外两格处，冷源车摆在顺时针一侧的斜角上，蓄能组摆在
//! 门顶，轨道铺在工装脚下的一圈，场缓冲器垫在门下。

use crate::gravity::FIELD_BUFFER;
use mw_endgame::warp_gate::{Aids, Side};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};

/// 吊机方块。
pub const GATE_CRANE: &str = "base:gate_crane";
/// 冷源车方块。
pub const GATE_CHILLER: &str = "base:gate_chiller";
/// 蓄能组方块。
pub const GATE_SURGE_BANK: &str = "base:gate_surge_bank";

/// 工地轨道方块。
pub const GATE_RAIL: &str = "base:gate_rail";

/// 轨道铺在工装脚下：门核心下一层，离中心两格的一圈，共十六格。
pub fn rail_offsets() -> impl Iterator<Item = [i32; 3]> {
    (-2..=2).flat_map(|x| {
        (-2..=2)
            .filter(move |z| i32::abs(x) == 2 || i32::abs(*z) == 2)
            .map(move |z| [x, -1, z])
    })
}

/// 某个方位的吊机相对门核心的位置：北、东、南、西各一个，隔一格好走线缆。
pub fn aid_offset(side: Side) -> [i32; 3] {
    match side {
        Side::North => [0, 0, -2],
        Side::East => [2, 0, 0],
        Side::South => [0, 0, 2],
        Side::West => [-2, 0, 0],
    }
}

/// 某个方位的冷源车相对门核心的位置：和吊机分开，吊完接着试，不用来回换。
pub fn chiller_offset(side: Side) -> [i32; 3] {
    match side {
        Side::North => [2, 0, -2],
        Side::East => [2, 0, 2],
        Side::South => [-2, 0, 2],
        Side::West => [-2, 0, -2],
    }
}

/// 认工装方块；占多格的整机四个朝向各有编号。
#[derive(Default)]
pub(crate) struct AidBlocks {
    buffer: Vec<BlockId>,
    crane: Vec<BlockId>,
    chiller: Vec<BlockId>,
    surge: Vec<BlockId>,
    rail: Vec<BlockId>,
}

impl AidBlocks {
    pub fn resolve(blocks: &dyn BlockRegistry) -> Self {
        let all = |name: &str| {
            let Some(id) = blocks.lookup(name) else {
                return Vec::new();
            };
            let turns = blocks.state(id).map_or(1, |s| s.kind.variants());
            (id.0..).take(turns.into()).map(BlockId).collect()
        };
        Self {
            buffer: all(FIELD_BUFFER),
            crane: all(GATE_CRANE),
            chiller: all(GATE_CHILLER),
            surge: all(GATE_SURGE_BANK),
            rail: all(GATE_RAIL),
        }
    }

    /// 这个方块是不是某一种工装。
    pub fn contains(&self, block: BlockId) -> bool {
        [
            &self.buffer,
            &self.crane,
            &self.chiller,
            &self.surge,
            &self.rail,
        ]
        .iter()
        .any(|list| list.contains(&block))
    }

    /// 重看 `core` 周围。读不到的位置（区块流出）沿用原来记下的。
    pub fn read(
        &self,
        world: &dyn BlockAccess,
        core: BlockPos,
        buffered: &mut bool,
        aids: &mut Aids,
    ) {
        let see =
            |offset, list: &[BlockId]| world.block(core.offset(offset)).map(|b| list.contains(&b));
        if let Some(found) = see([0, -1, 0], &self.buffer) {
            *buffered = found;
        }
        if let Some(found) = see([0, 1, 0], &self.surge) {
            aids.surge = found;
        }
        let laid: Option<Vec<bool>> = rail_offsets().map(|o| see(o, &self.rail)).collect();
        if let Some(laid) = laid {
            aids.rail = laid.iter().all(|&x| x);
        }
        for side in Side::ALL {
            let set = |mask: &mut u8, found: bool| {
                *mask = (*mask & !side.bit()) | (u8::from(found) * side.bit());
            };
            if let Some(found) = see(aid_offset(side), &self.crane) {
                set(&mut aids.cranes, found);
            }
            if let Some(found) = see(chiller_offset(side), &self.chiller) {
                set(&mut aids.chillers, found);
            }
        }
    }
}
