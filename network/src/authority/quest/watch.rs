//! 把玩家命令换成任务事件：执行前记下需要的样子，成功后对比或上报。

use super::team_key;
use crate::authority::command::AuthorityCommand;
use crate::authority::mainline::block_name_at;
use crate::authority::state::AuthorityState;
use mw_packs::quests::Event;
use mw_runtime::Coord;
use mw_session::PlayerId;
use std::collections::BTreeMap;

/// 一条命令执行前记下的东西。
pub(in crate::authority) enum Watch {
    None,
    Broke(String),
    Placed(String),
    Crafted(BTreeMap<String, u32>),
    Attacked(u64, String),
    Pressed([Coord; 3], String, (String, u64)),
}

fn bare(key: &str) -> &str {
    key.strip_prefix("base:").unwrap_or(key)
}

/// 玩家背包里各物品的数量。
pub(super) fn inventory(st: &AuthorityState, player: PlayerId) -> BTreeMap<String, u32> {
    let core = st.players.core(player);
    core.map(|c| crate::authority::exec_xp::inv_counts(c.active(), st.players.registry()))
        .unwrap_or_default()
}

/// 命令执行前调用。
pub(in crate::authority) fn before(
    st: &AuthorityState,
    player: PlayerId,
    cmd: &AuthorityCommand,
) -> Watch {
    match cmd {
        AuthorityCommand::Break { pos, .. } => {
            block_name_at(st, *pos).map_or(Watch::None, Watch::Broke)
        }
        AuthorityCommand::PlaceBlock { block, .. } => Watch::Placed(block.clone()),
        AuthorityCommand::Craft { .. } | AuthorityCommand::ChainCraft { .. } => {
            Watch::Crafted(inventory(st, player))
        }
        AuthorityCommand::Factory {
            pos, kind, item, ..
        } if *kind == mw_mod_factory::Kind::Configure.code() => pressed(st, *pos, item),
        AuthorityCommand::Attack { actor_id, .. } => st
            .wildlife
            .kind_name(*actor_id)
            .map_or(Watch::None, |kind| Watch::Attacked(*actor_id, kind)),
        _ => Watch::None,
    }
}

fn pressed(st: &AuthorityState, pos: [Coord; 3], setting: &str) -> Watch {
    let Some(button) = setting.strip_prefix(mw_factory_host::SITE_SPEC) else {
        return Watch::None;
    };
    let tally = st.factory.as_ref().and_then(|f| f.press_tally(pos, button));
    tally.map_or(Watch::None, |t| Watch::Pressed(pos, button.to_owned(), t))
}

/// 命令成功后调用。
pub(in crate::authority) fn after(st: &mut AuthorityState, player: PlayerId, watch: Watch) {
    match watch {
        Watch::None => {}
        Watch::Broke(block) => record(st, player, Event::Broke(bare(&block))),
        Watch::Placed(block) => record(st, player, Event::Placed(bare(&block))),
        Watch::Crafted(had) => {
            for (key, now) in inventory(st, player) {
                let made = now.saturating_sub(had.get(&key).copied().unwrap_or(0));
                if made > 0 {
                    record(st, player, Event::Crafted(&key, made));
                }
            }
        }
        Watch::Pressed(pos, button, (signal, had)) => {
            // 站点拒绝时命令照样算成功，只能靠次数有没有变多来认。
            let now = st
                .factory
                .as_ref()
                .and_then(|f| f.press_tally(pos, &button));
            if now.is_some_and(|(_, now)| now > had) {
                record(st, player, Event::Signal(&signal, 1));
            }
        }
        Watch::Attacked(id, kind) => {
            if st.wildlife.actor_record(id).is_none() {
                record(st, player, Event::Killed(bare(&kind)));
            }
        }
    }
}

pub(super) fn record(st: &mut AuthorityState, player: PlayerId, event: Event<'_>) {
    let team = team_key(st, player);
    let now = st.quest.clock();
    let host = &mut st.quest;
    host.ledger.team_mut(team).record(&host.book, event, now);
}
