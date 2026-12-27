//! 门周围的工装：吊机和冷源车摆在门核心四个方位外两格处，蓄能组摆在门顶，场缓冲器垫在门下。

use crate::gravity::FIELD_BUFFER;
use mw_endgame::warp_gate::{Aids, WarpSegment};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};

/// 吊机方块。
pub const GATE_CRANE: &str = "base:gate_crane";
/// 冷源车方块。
pub const GATE_CHILLER: &str = "base:gate_chiller";
/// 蓄能组方块。
pub const GATE_SURGE_BANK: &str = "base:gate_surge_bank";

/// 某个分段的吊机（校准时是冷源车）相对门核心的位置：北、东、南、西各一个，隔一格好走线缆。
pub fn aid_offset(side: WarpSegment) -> [i32; 3] {
    match side {
        WarpSegment::Structure => [0, 0, -2],
        WarpSegment::Power => [2, 0, 0],
        WarpSegment::Control => [0, 0, 2],
        WarpSegment::Assembly => [-2, 0, 0],
    }
}

/// 认工装方块；占多格的整机四个朝向各有编号。
#[derive(Default)]
pub(crate) struct AidBlocks {
    buffer: Vec<BlockId>,
    crane: Vec<BlockId>,
    chiller: Vec<BlockId>,
    surge: Vec<BlockId>,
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
        }
    }

    /// 这个方块是不是某一种工装。
    pub fn contains(&self, block: BlockId) -> bool {
        [&self.buffer, &self.crane, &self.chiller, &self.surge]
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
        for side in WarpSegment::ALL {
            let set = |mask: &mut u8, found: bool| {
                *mask = (*mask & !side.bit()) | (u8::from(found) * side.bit());
            };
            if let Some(found) = see(aid_offset(side), &self.crane) {
                set(&mut aids.cranes, found);
            }
            if let Some(found) = see(aid_offset(side), &self.chiller) {
                set(&mut aids.chillers, found);
            }
        }
    }
}
