//! `sanctum_locator` 右键定位：按世界种子确定性计算终境圣所方位与距离，
//! 更新账本里程碑与只读 HUD 的 `sanctum_hint`。

use super::{check_use_access, ledger, next_receipt};
use crate::authority::command::CommandReceipt;
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_coord::Coord;
use mw_mainline::{sanctum_bearing, MS_SANCTUM_LOCATED};
use mw_session::{Digest, OpId, PlayerId};

/// 处理 `sanctum_locator` 右键使用：缓存圣所锚点、置位里程碑并向玩家发送方位与距离。
pub(super) fn use_locator(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    pos: [Coord; 3],
) -> Result<CommandReceipt> {
    let (chunk, feet) = check_use_access(st, ticket, who, pos)?;
    let anchor = st.story.mainline.anchor();
    let player_pos = [
        feet[0].floor() as Coord,
        feet[1].floor() as Coord,
        feet[2].floor() as Coord,
    ];
    let bearing = sanctum_bearing(player_pos, anchor);
    let receipt = next_receipt(st, chunk, 0);

    let need_save = st.story.mainline.ledger.sanctum_anchor != Some(anchor)
        || !st.story.mainline.ledger.has_milestone(MS_SANCTUM_LOCATED);
    if need_save {
        let mut next = st.story.mainline.ledger.clone();
        next.sanctum_anchor = Some(anchor);
        next.mark_milestone(MS_SANCTUM_LOCATED)
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        ledger::commit_ledger(st, who, Ledger::Command, next, &receipt.encode())?;
    }

    let hint = bearing.format_hint();
    st.online.chat.tell(
        who.0,
        format!("终境圣所方位：{hint}（目标坐标层 y={}）", anchor[1]),
    )?;
    Ok(receipt)
}
