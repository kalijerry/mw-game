//! 权威命令执行与会话幂等门禁逻辑（运行在独占 `World` 的模拟线程上）。

use super::command::{AuthorityCommand, CommandReceipt};
use super::recovery::{Refusal, RefuseRule};
use super::state::AuthorityState;
use crate::dimension::DimScope;
use anyhow::{anyhow, bail, Context, Result};
use mw_session::{Admit, OpId, Phase};
use mw_world::ChunkPos;

pub(super) fn execute_command(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    op: OpId,
    scope: &DimScope,
    raw: &[u8],
    cmd: &AuthorityCommand,
    _target_chunk: ChunkPos,
) -> Result<CommandReceipt> {
    let (player, generation) = st
        .grants
        .authorize_cmd(ticket, cmd)
        .context("command access denied")?;
    // 与写入同在模拟线程判定：入队之后才发生的维度切换，也会让这条在途写请求作废。
    st.route
        .dims
        .admit(player, scope)
        .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
    let digest = super::recovery::command_digest(generation, scope, raw);
    let now = st.server.started.elapsed().as_millis() as u64;
    st.online.active_players.insert(player, now);
    st.online.sessions.expire(player, now);
    if matches!(st.online.sessions.phase(player), Phase::Suspended { .. }) {
        st.online
            .sessions
            .resume(player, generation, 0, now, 0)
            .map_err(|_| anyhow!("resume denied"))?;
    } else {
        st.online.sessions.secure_verified(player);
        st.online
            .sessions
            .authenticated(player, generation)
            .map_err(|_| anyhow!("login denied"))?;
    }
    let replay = match st.online.sessions.submit(player, op, digest) {
        Ok(Admit::New) => None,
        Ok(Admit::Replay(receipt)) if receipt.head().starts_with(super::recovery::NOT_EXECUTED) => {
            st.online.sessions.disconnected(player, now);
            return Err(crate::RequestError::Rejected.into());
        }
        Ok(Admit::Replay(receipt)) => Some(CommandReceipt::decode(&receipt.to_bytes())?),
        Ok(Admit::InFlight) => {
            st.online.sessions.disconnected(player, now);
            return Err(crate::RequestError::Busy.into());
        }
        // 回执已被淘汰：不重新执行，要求客户端先重新取权威状态。
        Ok(Admit::Stale { .. }) => {
            st.online.sessions.disconnected(player, now);
            return Err(crate::RequestError::ResyncRequired.into());
        }
        _ => {
            st.online.sessions.disconnected(player, now);
            bail!("command rejected or conflicted");
        }
    };
    if let Some(receipt) = replay {
        st.online.sessions.disconnected(player, now);
        return Ok(receipt);
    }
    // 旧客户端把挖掘编码成放置空气：按 Break 处理，走同一套工具、触达与掉落规则。
    // 客户端改发 Break 之后可删除这条兼容。
    let converted = legacy_dig(cmd);
    let cmd = converted.as_ref().unwrap_or(cmd);
    // 连锁挖掘的点中格就是一次 Break，走同一套核对；带出的格子在核对之后并进去。
    let plain = chain_origin(cmd);
    let chain = plain.is_some();
    let cmd = plain.as_ref().unwrap_or(cmd);
    let (bare, sneak) = split_sneak(cmd);
    let cmd = bare.as_ref().unwrap_or(cmd);
    if super::quest::realm::sealed(st, player, cmd) {
        let why = Refusal::of(RefuseRule::Occupied);
        let saved = st.seal_not_executed(player, op, digest, why);
        st.online.sessions.disconnected(player, now);
        saved?;
        st.online
            .chat
            .tell(player, "矿厅仍封印，请在厅内交付试炼物资。".into())?;
        return Err(crate::RequestError::Rejected.into());
    }
    // 只有在写入前确定不执行，且把结论封存在原操作号下，才允许查询返回 NotExecuted。
    let watch = super::quest::watch::before(st, player, cmd);
    let done = match cmd {
        AuthorityCommand::PlaceBlock { .. } => {
            super::exec_place::run_place(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Inv { .. } => {
            super::exec_inv::run_inv(st, ticket, player, op, digest, cmd, now)
        }
        AuthorityCommand::PickBlock { .. } => {
            super::exec_inv::pick::run_pick(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Attack { .. } => {
            super::exec_attack::run_attack(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Shoot { .. } => {
            super::exec_attack::run_shoot(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Village { .. } => {
            super::exec_village::run_village(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Boat { .. } => {
            super::exec_vehicle::run_vehicle(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Vehicle { .. } => {
            super::exec_fleet::run_fleet(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Gun(_) => {
            super::exec_gun::run_gun(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Deck(_) => {
            super::exec_deck::run_deck(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Crew { .. } => {
            super::exec_crew::run_crew(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::FeedHound { .. } => {
            super::exec_attack::run_feed(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::TendAnimal { .. } => {
            let who = (player, op, now, digest);
            let done = match super::wildlife::ecology::try_tend(st, ticket, who, cmd) {
                Some(done) => done,
                None => match super::pack_wire::actor_hooks::on_actor(st, ticket, who, cmd) {
                    super::pack_wire::actor_hooks::ActorHook::Done(done) => done,
                    super::pack_wire::actor_hooks::ActorHook::Continue(tx) => {
                        let done = super::husbandry::tend::run(st, ticket, who, cmd);
                        if done.is_ok() {
                            if let Some(tx) = tx {
                                tx.commit();
                            }
                        }
                        done
                    }
                },
            };
            super::exec_life::settle(st, (player, op, digest), now, done)
        }
        AuthorityCommand::Craft { .. }
        | AuthorityCommand::FillGrid { .. }
        | AuthorityCommand::ChainCraft { .. }
        | AuthorityCommand::GridClear
        | AuthorityCommand::Throw { .. }
        | AuthorityCommand::Palette { .. } => {
            super::exec_craft::run_craft_cmd(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Factory { .. } => {
            super::exec_factory::run_factory_cmd(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Vault { .. } => {
            super::exec_vault::run_vault_cmd(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Intent { .. } => {
            super::exec_intent::run_intent(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Respawn => {
            super::exec_respawn::run_respawn(st, ticket, (player, op, digest), now)
        }
        AuthorityCommand::Eat { .. }
        | AuthorityCommand::Door { .. }
        | AuthorityCommand::Sleep { .. } => {
            super::exec_life::run_life_cmd(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Interact { .. } => {
            super::exec_blocks::run_interact(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Area { .. } => {
            super::area::run_area(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::PasteBlocks { .. } => {
            super::area::paste::run(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Chip { .. } => {
            super::circuit_chip::run_chip(st, ticket, (player, op, digest), cmd, now)
        }
        AuthorityCommand::Enchant(_) => {
            super::exec_enchant::run_enchant_cmd(st, ticket, (player, op, digest), cmd, now)
        }
        // 上面已经换成了 Break。
        AuthorityCommand::BreakChain { .. } => bail!("chain break not converted"),
        AuthorityCommand::Break { .. }
        | AuthorityCommand::Use { .. }
        | AuthorityCommand::Pickup { .. }
        | AuthorityCommand::Container { .. } => {
            super::exec_act::run_act(st, ticket, (player, op, digest), (cmd, chain, sneak), now)
        }
    };
    if done.is_ok() {
        super::quest::made::touched(st, player, cmd);
        super::quest::watch::after(st, player, watch);
        super::presence::ride_after(st, player, cmd);
    }
    done
}

/// 右键带来的潜行状态：返回去掉潜行位的命令（没带时不用换）和这一下潜没潜行。
/// 不是右键时返回空，潜行照旧看位姿。
fn split_sneak(cmd: &AuthorityCommand) -> (Option<AuthorityCommand>, Option<bool>) {
    let mut bare = cmd.clone();
    let AuthorityCommand::Use { hand, .. } = &mut bare else {
        return (None, None);
    };
    let sneak = *hand & mw_world::HAND_SNEAK != 0;
    *hand &= !mw_world::HAND_SNEAK;
    (sneak.then_some(bare), Some(sneak))
}

fn chain_origin(cmd: &AuthorityCommand) -> Option<AuthorityCommand> {
    match *cmd {
        AuthorityCommand::BreakChain {
            pos,
            face,
            expect_chunk_rev,
        } => Some(AuthorityCommand::Break {
            pos,
            face,
            expect_chunk_rev,
        }),
        _ => None,
    }
}

/// 放置 `base:air` 即旧客户端的挖掘：转成不核对区块修订的 Break，命中面取 +y。
fn legacy_dig(cmd: &AuthorityCommand) -> Option<AuthorityCommand> {
    match cmd {
        AuthorityCommand::PlaceBlock { pos, block } if block == "base:air" => {
            Some(AuthorityCommand::Break {
                pos: *pos,
                face: 2,
                expect_chunk_rev: 0,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod legacy_dig_tests {
    use super::*;

    #[test]
    fn placing_air_becomes_break_and_other_blocks_stay() {
        let air = AuthorityCommand::PlaceBlock {
            pos: [1, 2, 3],
            block: "base:air".into(),
        };
        assert_eq!(
            legacy_dig(&air),
            Some(AuthorityCommand::Break {
                pos: [1, 2, 3],
                face: 2,
                expect_chunk_rev: 0
            })
        );
        let stone = AuthorityCommand::PlaceBlock {
            pos: [1, 2, 3],
            block: "base:stone".into(),
        };
        assert_eq!(legacy_dig(&stone), None);
    }
}
