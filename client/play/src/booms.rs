//! 刚发生的爆炸，只给音效等表现层读。单机由爆炸宿主记下，联机从服务端发来的区块变化认出。
//!
//! 只记最近几条，按序号读取；漏读的直接丢掉，不影响游戏状态。

use crate::VoxelGame;
use mw_mod_blast::{CHARGE_BLOCK, CHARGE_LIT_BLOCK};
use mw_world::{BlockRegistry, Chunk, ChunkPos, Coord, LocalPos, AIR};
use std::collections::VecDeque;

/// 最多留几条。
const KEEP: usize = 64;
/// 一处爆炸最多给几个分开的位置。
pub const SAMPLES: usize = 24;

/// 一处爆炸：这一步起爆的炸药合在一起。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Boom {
    /// 起爆位置的平均点。
    pub at: [f64; 3],
    /// 起爆了几个。
    pub charges: u32,
    /// 从起爆位置里匀着挑的几处，前 `spots` 个有效。画面按它们分开画，火球跟着波前走。
    pub samples: [[f64; 3]; SAMPLES],
    pub spots: u8,
}

#[derive(Default)]
pub(crate) struct Booms {
    last: u64,
    recent: VecDeque<(u64, Boom)>,
}

impl Booms {
    pub(crate) fn record(&mut self, cells: &[[Coord; 3]]) {
        if cells.is_empty() {
            return;
        }
        let n = cells.len() as f64;
        let at = std::array::from_fn(|i| cells.iter().map(|c| c[i] as f64).sum::<f64>() / n + 0.5);
        let spots = cells.len().min(SAMPLES);
        let samples = std::array::from_fn(|k| {
            // 不到上限时每个都给到，多出来的空位重复最后一个。
            let i = (2 * k + 1) * cells.len() / (2 * spots);
            let cell = cells[i.min(cells.len() - 1)];
            std::array::from_fn(|i| cell[i] as f64 + 0.5)
        });
        self.last += 1;
        self.recent.push_back((
            self.last,
            Boom {
                at,
                charges: cells.len() as u32,
                samples,
                spots: spots as u8,
            },
        ));
        if self.recent.len() > KEEP {
            self.recent.pop_front();
        }
    }
}

impl VoxelGame {
    /// 序号大于 `seen` 的爆炸，连同读到的最新序号。换维度后序号会变小，这时从头读。
    pub fn booms_after(&self, seen: u64) -> (u64, Vec<Boom>) {
        let booms = &self.dim.physics.blast.booms;
        let seen = if booms.last < seen { 0 } else { seen };
        let new = booms.recent.iter().filter(|(n, _)| *n > seen);
        (booms.last, new.map(|(_, b)| *b).collect())
    }

    /// 联机：服务端换上的新区块里，点着的炸药变成了空气就是炸了。
    /// 被别的爆炸直接引爆的炸药不经点着这一步，一次少了两个以上也算。
    /// 同一次比较统计改动数。首次载入没有旧画面，返回 None。
    pub(crate) fn remote_changes(&mut self, pos: ChunkPos, new: &Chunk) -> Option<usize> {
        let old = self.dim.streamer.world().chunk(pos)?;
        if old.is_empty() {
            return Some(new.non_air());
        }
        let id = |name| self.registry.lookup(name);
        let (plain, lit) = (id(CHARGE_BLOCK), id(CHARGE_LIT_BLOCK));
        // 整块清空且没有炸药时，超过碎屑上限只需读调色板计数。
        if new.is_empty()
            && old.non_air() > 16
            && !old.present().any(|id| Some(id) == plain || Some(id) == lit)
        {
            return Some(old.non_air());
        }
        let origin = pos.origin();
        let at = |i| {
            let local = LocalPos::from_index(i);
            let p = origin.offset([local.x, local.y, local.z].map(i32::from));
            [p.x, p.y, p.z]
        };
        let (mut fired, mut unlit, mut broken) = (Vec::new(), Vec::new(), Vec::new());
        let mut count = 0;
        old.differences(new, |i, before, after| {
            count += 1;
            if after != AIR {
                return;
            }
            if Some(before) == lit {
                fired.push(at(i));
            } else if Some(before) == plain {
                unlit.push(at(i));
            } else if broken.len() <= 16 {
                // 第 17 格只用来判断整批都不播碎屑。
                broken.push((at(i), before));
            }
        });
        let blasted = !fired.is_empty() || unlit.len() > 1;
        if blasted {
            fired.append(&mut unlit);
            self.dim.physics.blast.booms.record(&fired);
        } else if broken.len() <= 16 {
            for (at, block) in broken {
                self.fx.note_remote_break(at, block);
            }
        }
        Some(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_few_charges_are_all_sampled_and_many_are_spread_out() {
        let mut booms = Booms::default();
        let row = |n: Coord| (0..n).map(|x| [x, 0, 0]).collect::<Vec<_>>();
        booms.record(&row(3));
        booms.record(&row(4_800));
        let [few, many] = [0, 1].map(|i| booms.recent[i].1);
        let xs = |b: Boom| {
            b.samples[..usize::from(b.spots)]
                .iter()
                .map(|p| p[0])
                .collect::<Vec<_>>()
        };
        assert_eq!(xs(few), [0.5, 1.5, 2.5]);
        let many = xs(many);
        assert_eq!(many.len(), SAMPLES);
        assert!(many.windows(2).all(|w| w[1] - w[0] == 200.));
    }
}
