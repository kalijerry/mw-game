//! 筛分台：没接传动时右键手筛一段；接上水车、风车或畜力转盘后自己筛。

use crate::{Industry, UseHandler};
use mw_machine::Diagnosis;
use mw_mod_factory::{SIEVE_BATCH, SIEVE_STEP};
use mw_world::{BlockPos, BlockRegistry};

/// 右键一下推进的工时，毫秒：普通筛料两下一批，筛矿四下一批。
pub(crate) const HAND_MS: u64 = 2_000;

/// 能手动干活的方块。
pub(crate) fn block(blocks: &dyn BlockRegistry) -> Option<mw_world::BlockId> {
    blocks.lookup("base:sieve")
}

impl Industry {
    /// 这一格是不是能用手筛的筛分台。
    pub(crate) fn is_sieve(&self, pos: BlockPos) -> bool {
        self.read_machine(pos, |m| {
            m.recipe_block().is_some() && m.recipe_block() == self.sieve
        })
        .unwrap_or(false)
    }

    /// 这一格是不是正等着人手的筛分台：料齐了、输出放得下，但没有东西带动它。
    pub(crate) fn waits_for_hand(&self, pos: BlockPos) -> bool {
        self.is_sieve(pos) && matches!(self.shop.diagnose(pos), Some(Diagnosis::NoPower(_)))
    }
}

fn usable(industry: &Industry, pos: BlockPos) -> bool {
    industry.waits_for_hand(pos)
}

fn act(industry: &mut Industry, pos: BlockPos) -> bool {
    let done = industry.shop.with_machine(pos, |m| m.hand_work(HAND_MS));
    let Some((progress, duration)) = done.flatten() else {
        return false;
    };
    industry.set_notice(if progress >= duration {
        SIEVE_BATCH
    } else {
        SIEVE_STEP
    });
    true
}

/// 每个工场出生时自带的使用处理者。
pub(crate) const HANDLER: UseHandler = UseHandler { usable, act };
