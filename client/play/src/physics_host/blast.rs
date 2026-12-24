//! 单机的爆炸宿主：引信、连锁与冲击波由 `mw-mod-blast` 独占，本文件只做接线。
//!
//! - 时间：整数游戏毫秒交给 [`BlastState::advance`]。有东西在炸时与物理按爆炸的步长轮流推进，
//!   见 [`Frame::nature`]：沙子落到哪、炸到哪都只看游戏时间，与帧率无关。
//! - 写格子：每步炸掉的格子按当下的方块核对一遍（有状态的、刚换成别的方块的都不动），
//!   再按区块成批写进世界，光照与网格各区块只重建一次。
//! - 掉落：只留一部分并合成几堆，见 [`Spoils`]；创造模式不掉落。
//! - 载入：波经过的区块没载入时整个爆炸停下等，见 `mw-mod-blast` 的 `hold.rs`。
//! - 伤害：推进之后按玩家和生物所在格子的波强度结算一次，墙后绕不到的地方不受伤。
//! - 存档：状态域 [`BLAST_DOMAIN`] 每个维度各一份，炸到一半存档也接得上。停放的维度不推进。

use mw_player::CellVec;
pub(crate) mod settle;
mod torch;

use crate::VoxelGame;
use mw_mod_blast::{BlastRead, BlastState, Cell, ChunkCells, Pos, Rules};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, ChunkPos, Coord, Registry, World};
mod blast_to;

/// 一个维度实例的爆炸状态。
#[derive(Default)]
pub(crate) struct Blast {
    state: BlastState,
    /// 按方块编号查的阻力与去向，首次用到时建。
    rules: Rules,
    pub(crate) booms: crate::booms::Booms,
    /// 联机或新版单机里服务端下发的附近引信列表（按先到期排序）。
    remote_fuses: Vec<(Pos, u64)>,
}

struct Ground<'a> {
    world: &'a World,
    rules: &'a Rules,
}

impl BlastRead for Ground<'_> {
    fn cell(&self, p: Pos) -> Option<Cell> {
        let block = self.world.block(BlockPos::new(p[0], p[1], p[2]))?;
        Some(self.rules.cell(block))
    }

    fn chunk(&self, c: Pos, out: &mut ChunkCells) -> bool {
        let Some(chunk) = self.world.chunk(ChunkPos::new(c[0], c[1], c[2])) else {
            return false;
        };
        for ((_, block), cell) in chunk.iter().zip(out.iter_mut()) {
            *cell = self.rules.cell(block);
        }
        true
    }
}

fn rules(reg: &Registry) -> Rules {
    let mut plain = Registry::new();
    let known = mw_worldgen::Palette::register(&mut plain)
        .and_then(|_| mw_sandbox::blocks::register_basic_blocks(&mut plain))
        .and_then(|_| mw_sandbox::doors::register_door_blocks(&mut plain))
        .and_then(|_| mw_sandbox::construction::register_construction_blocks(&mut plain));
    if let Err(e) = known {
        eprintln!("爆炸查表建不全，认不出的方块按炸不坏处理：{e}");
    }
    Rules::new(reg, |name| plain.lookup(name).is_some())
}

impl Blast {
    pub(crate) fn fresh(now_ms: u64) -> Self {
        Self {
            state: BlastState::at(now_ms),
            ..Self::default()
        }
    }

    /// 点燃一批炸药，见 [`BlastState::ignite`]。
    fn ignite(&mut self, world: &World, reg: &Registry, sites: &[Pos], fuse_ms: u64) -> usize {
        self.prepare(reg);
        let ground = Ground {
            world,
            rules: &self.rules,
        };
        self.state.ignite(&ground, sites, fuse_ms)
    }

    fn prepare(&mut self, reg: &Registry) {
        if self.rules.len() != reg.len() {
            self.rules = rules(reg);
        }
    }
}
