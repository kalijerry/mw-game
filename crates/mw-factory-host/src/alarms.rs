//! 报警灯与蜂鸣器：六个邻格里有信号就换成发光的 `_lit` 方块，没有信号换回本名。
//!
//! 只查新放下、外观被改过、或邻格信号强度变了的报警器，平时不扫描。

use crate::block_spots::BlockSpots;
use crate::Industry;
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord, World, WorldEvent};

/// 六个邻格。
pub(crate) const STEP: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

const KINDS: [&str; 2] = ["base:alarm_lamp", "base:alarm_horn"];

/// 世界里的报警器。
#[derive(Default)]
pub struct Alarms {
    /// 每种的（平时，报警）两个方块。
    pairs: Vec<(BlockId, BlockId)>,
    spots: BlockSpots,
}

impl Alarms {
    /// 按注册表认出两种报警器；缺发光变体的不收。
    pub fn new(registry: &dyn BlockRegistry) -> Self {
        let pairs: Vec<_> = KINDS
            .iter()
            .filter_map(|name| {
                let lit = format!("{name}{}", mw_world::glow::LIT_SUFFIX);
                Some((registry.lookup(name)?, registry.lookup(&lit)?))
            })
            .collect();
        let kinds = pairs.iter().flat_map(|&(off, lit)| [off, lit]).collect();
        Self {
            pairs,
            spots: BlockSpots::new(kinds),
        }
    }

    /// 跟着世界事件记下报警器的位置。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        self.spots.apply(world, events);
    }

    /// 全部重查一遍。
    pub(crate) fn recheck_all(&mut self) {
        self.spots.recheck_all();
    }

    /// 这些格子的信号强度变了，挨着的报警器要重查。
    pub(crate) fn signals_changed(&mut self, cells: &[([Coord; 3], u8, u8)]) {
        for &([x, y, z], _, _) in cells {
            let pos = BlockPos::new(x, y, z);
            for face in STEP {
                self.spots.recheck(pos.offset(face));
            }
        }
    }

    /// 外观与信号不一致的格子和该换成的方块。
    pub(crate) fn edits(&mut self, world: &World, industry: &Industry) -> Vec<(BlockPos, BlockId)> {
        let pairs = &self.pairs;
        self.spots.edits(world, |pos, now| {
            let &(off, lit) = pairs.iter().find(|p| now == p.0 || now == p.1)?;
            Some(match industry.signal_around(pos) > 0 {
                true => lit,
                false => off,
            })
        })
    }
}
