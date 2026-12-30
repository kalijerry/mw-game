//! 绑定储物箱的打开与存取：内容在玩家自己身上（`PlayerInv::bound`），不在世界里。
//! 客户端按普通箱子发 `Container` 命令，这里改记成发令人自己的背包操作，
//! 与其他背包命令走同一套日志和重放。

use anyhow::{anyhow, bail, Result};
use mw_actions::base::BaseStages;
use mw_coord::Coord;
use mw_mod_containers::ContainersStage;
use mw_mod_drops::DropsStage;
use mw_mod_player::{InvKind, InvOp, Op};
use mw_mod_terrain::TerrainStage;
use mw_session::{Digest, OpId, PlayerId};

use super::{block_name_at, check_edit};
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::exec_act_commit::{chunk_of_cell, commit_stages};
use crate::authority::state::AuthorityState;

/// 背包操作里绑定储物箱的选区编号。
const SECTION_BOUND: u16 = 9;
/// 箱子命令的种类，数值同客户端窗口。
const TAKE: u8 = 0;
const LEFT: u8 = 2;
const RIGHT: u8 = 3;
const PLACE: u8 = 4;
const QUICK_IN: u8 = 5;

/// 这一格是不是绑定储物箱。
pub(in crate::authority) fn is_bound_chest_at(st: &AuthorityState, pos: [Coord; 3]) -> bool {
    block_name_at(st, pos).is_some_and(|n| mw_mod_containers::portable::is_bound_chest_block(&n))
}

pub(super) fn run(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
    pos: [Coord; 3],
    (kind, slot, count): (u8, u16, u32),
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    st.ensure_player(player, ticket, now)?;
    check_edit(st, ticket, player, pos)?;
    let (kind, button) = match kind {
        LEFT => (InvKind::Section, 0),
        RIGHT => (InvKind::Section, 1),
        TAKE => (InvKind::Section, 2),
        QUICK_IN => (InvKind::Section, 3),
        PLACE => (
            InvKind::Place,
            u8::try_from(count).map_err(|_| anyhow!("count"))?,
        ),
        _ => bail!("绑定储物箱不支持这个操作"),
    };
    let inv = InvOp {
        kind,
        slot,
        slot2: SECTION_BOUND,
        button,
    };
    let stages = BaseStages {
        player: st.players.plan(player, Op::Inv(inv), None)?,
        terrain: TerrainStage::default(),
        containers: ContainersStage::default(),
        drops: DropsStage::default(),
    };
    commit_stages(st, who, cmd, (chunk_of_cell(pos), stages, None), None)
}
