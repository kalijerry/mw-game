//! 意图命令：按发起者的权威状态把意图翻译成系统命令再执行。客户端不提供任何规则数值。
//!
//! 系统状态随工厂存档域落盘，不走交接日志；这里的动作大多不搬动物品，崩溃丢失后重做即可；
//! 搬动物品的砂床和万象仪自己走交接日志。
//! 结论用聊天栏告知（系统广播）。被拒时把“未执行”封存在原操作号下。

use super::command::{AuthorityCommand, CommandReceipt};
use super::recovery::Refusal;
use super::state::AuthorityState;
use anyhow::{anyhow, bail, Result};
use mw_session::{Digest, OpId, PlayerId};

pub(super) fn run_intent(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    #[cfg(feature = "farm")]
    if matches!(cmd, AuthorityCommand::Intent { system, .. } if system == super::farm::basket::SYSTEM)
    {
        return super::farm::basket::run(st, ticket, who, cmd, now);
    }
    if matches!(cmd, AuthorityCommand::Intent { system, .. } if system == super::hand_use::realm_relink::SYSTEM)
    {
        return super::hand_use::realm_relink::run_intent(st, ticket, who, cmd, now);
    }
    if matches!(cmd, AuthorityCommand::Intent { system, .. } if system == super::circuit::notes::SYSTEM)
    {
        return super::circuit::notes::run_intent(st, ticket, who, cmd, now);
    }
    if matches!(cmd, AuthorityCommand::Intent { system, .. } if system == super::state::warp_pearl::SYSTEM)
    {
        return super::state::warp_pearl::run_intent(st, ticket, who, cmd, now);
    }
    let (player, op, digest) = who;
    match apply(st, ticket, player, cmd, now) {
        Ok(()) => {
            let receipt = CommandReceipt {
                chunk: cmd.chunk_pos(),
                revision: 0,
                placements: 0,
            };
            let saved = st
                .online
                .sessions
                .commit(player, op, receipt.encode().to_vec())
                .map_err(|_| anyhow!("session commit failed"));
            st.online.sessions.disconnected(player, now);
            saved?;
            Ok(receipt)
        }
        Err(why) => {
            let _ = st.online.chat.system_notice(format!("操作未执行：{why}"));
            let refusal = Refusal::from_error(&why);
            let saved = st.seal_not_executed(player, op, digest, refusal);
            st.online.sessions.disconnected(player, now);
            saved?;
            Err(crate::RequestError::Rejected.into())
        }
    }
}

fn apply(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<()> {
    let AuthorityCommand::Intent { system, verb, arg } = cmd else {
        bail!("not an intent command");
    };
    st.ensure_player(player, ticket, now)?;
    if system == super::hand_use::casting::SYSTEM {
        return super::hand_use::casting::apply(st, player, verb, arg, now);
    }
    if system == super::hand_use::omni::SYSTEM {
        return super::hand_use::omni::apply(st, player, verb, arg, now);
    }
    if system == super::chests::jukebox::SYSTEM {
        return super::chests::jukebox::apply(st, player, verb, arg, now);
    }
    if system == super::hand_use::cartography::SYSTEM {
        return super::hand_use::cartography::apply(st, player, verb, arg, now);
    }
    let core = st
        .players
        .state
        .core(player.0)
        .ok_or_else(|| anyhow!("没有玩家状态"))?;
    let items = st.players.registry();
    let held = |slot: u16| {
        let stack = core.active().inv.get(usize::from(slot))?;
        Some(items.get(stack.item).key.clone())
    };
    let (target, text) =
        mw_packs::translate_intent(system, verb, arg, held).map_err(|e| anyhow!(e))?;
    st.factory
        .as_mut()
        .ok_or_else(|| anyhow!("本局没有启用机器"))?
        .system_command(target, player.0, &text)
        .map_err(|e| anyhow!(e))?;
    Ok(())
}
