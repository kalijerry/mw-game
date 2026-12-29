//! 把玩家命令换成任务事件：执行前记下需要的样子，成功后对比或上报。

use super::{gear, team_key};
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
    /// 拿着这件东西点了一下：点中的格和它外面那格原来是什么。
    Used(String, [([Coord; 3], String); 2]),
    Crafted(BTreeMap<String, u32>),
    Attacked(u64, String),
    Station([Coord; 3], Result<String, String>, (String, u64)),
    /// 成功即算做成的命令。
    Done(&'static str),
    /// 调度节点改设置前装着的件。
    Modules([Coord; 3], Vec<String>),
    /// 背包操作前已装和散着的部件。
    Gear(gear::Parts),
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
        // 客户端从手里放方块走这条命令，放没放成要看前后的格子。
        AuthorityCommand::Use {
            pos, face, hand, ..
        } => used(st, player, (*pos, *face, *hand)).unwrap_or(Watch::None),
        AuthorityCommand::Craft { .. } | AuthorityCommand::ChainCraft { .. } => {
            Watch::Crafted(inventory(st, player))
        }
        AuthorityCommand::Factory {
            pos, kind, item, ..
        } => match item.strip_prefix(mw_mod_factory::SPECIMEN_REQUEST) {
            // 搬个体搬不成时命令会被拒绝，成功就是做成了。
            Some("specimen_take_queen" | "specimen_take_drone") => Watch::Done("bee:specimen_take"),
            Some("specimen_queen" | "specimen_drone") => Watch::Done("bee:specimen_put"),
            _ => station(st, *pos, *kind, item),
        },
        AuthorityCommand::Attack { actor_id, .. } => st
            .wildlife
            .kind_name(*actor_id)
            .map_or(Watch::None, |kind| Watch::Attacked(*actor_id, kind)),
        AuthorityCommand::Inv { .. } => Watch::Gear(gear::snapshot(st, player)),
        _ => Watch::None,
    }
}

fn used(st: &AuthorityState, player: PlayerId, click: ([Coord; 3], u8, u8)) -> Option<Watch> {
    let (pos, face, hand) = click;
    let inv = st.players.core(player)?.active();
    let held = match hand {
        0 => inv.held(),
        _ => inv.off_held(),
    }?;
    let key = bare(&st.players.registry().get(held.item).key).to_owned();
    let cell = |at| Some((at, block_name_at(st, at)?));
    let cells = [cell(pos)?, cell(mw_actions::face_neighbor(pos, face)?)?];
    Some(Watch::Used(key, cells))
}

/// 哪一格新出现了手里这件东西的方块；朝向、上下半扇这些变体的名字以物品键开头。
fn appeared(st: &AuthorityState, key: &str, cells: &[([Coord; 3], String)]) -> bool {
    cells.iter().any(|(at, old)| {
        !bare(old).starts_with(key)
            && block_name_at(st, *at).is_some_and(|new| bare(&new).starts_with(key))
    })
}

fn borrowed(what: &Result<String, String>) -> Result<&str, &str> {
    what.as_ref().map(String::as_str).map_err(String::as_str)
}

fn station(st: &AuthorityState, pos: [Coord; 3], kind: u8, item: &str) -> Watch {
    let what = match kind == mw_mod_factory::Kind::Configure.code() {
        true => match item.strip_prefix(mw_factory_host::SITE_SPEC) {
            Some(button) => Ok(button.to_owned()),
            None => return modules(st, pos),
        },
        false => Err(item.to_owned()),
    };
    let tally = st.factory.as_ref();
    let tally = tally.and_then(|f| f.quest_tally(pos, borrowed(&what)));
    tally.map_or(Watch::None, |t| Watch::Station(pos, what.clone(), t))
}

fn modules(st: &AuthorityState, pos: [Coord; 3]) -> Watch {
    let factory = st.factory.as_ref();
    factory.map_or(Watch::None, |f| {
        Watch::Modules(pos, f.installed_modules(pos))
    })
}

/// 这次新插进节点的模块各记一次 `route:module` 和 `route:module/<模块名>`；
/// 新贴上的机器面件记 `logistics:cover` 和 `logistics:cover/<种类>`。
fn module_signals(before: &[String], after: &[String]) -> Vec<String> {
    let mut had = before.to_vec();
    let mut out = Vec::new();
    for item in after {
        if let Some(i) = had.iter().position(|k| k == item) {
            had.swap_remove(i);
        } else if let Some(kind) = item.strip_prefix("cover_") {
            out.push("logistics:cover".to_owned());
            out.push(format!("logistics:cover/{kind}"));
        } else if let Some(name) = item.strip_prefix("route_mod_") {
            out.push("route:module".to_owned());
            out.push(format!("route:module/{name}"));
            // 抽出模块分档，另记一个不带档位的，任务不挑档。
            if name.starts_with("extract_t") {
                out.push("route:module/extract".to_owned());
            }
        }
    }
    out
}

/// 命令成功后调用。
pub(in crate::authority) fn after(st: &mut AuthorityState, player: PlayerId, watch: Watch) {
    use mw_packs::quests::AdvEvent;
    match watch {
        Watch::None => {}
        Watch::Broke(block) => {
            let key = bare(&block).to_owned();
            st.players
                .with_stats_mut(player, true, |s| s.add_block_mined(&key, 1));
            super::advancements::record_event(st, player, AdvEvent::Broke(&key));
            record(st, player, Event::Broke(&key));
        }
        Watch::Placed(block) => {
            let key = bare(&block).to_owned();
            st.players
                .with_stats_mut(player, true, |s| s.add_block_placed(&key, 1));
            super::advancements::record_event(st, player, AdvEvent::Placed(&key));
            record(st, player, Event::Placed(&key));
        }
        Watch::Used(key, cells) => {
            if appeared(st, &key, &cells) {
                st.players
                    .with_stats_mut(player, true, |s| s.add_block_placed(&key, 1));
                super::advancements::record_event(st, player, AdvEvent::Placed(&key));
                record(st, player, Event::Placed(&key));
            } else {
                st.players
                    .with_stats_mut(player, true, |s| s.add_block_used(&key, 1));
                super::advancements::record_event(st, player, AdvEvent::Used(&key));
            }
        }
        Watch::Crafted(had) => {
            for (key, now) in inventory(st, player) {
                let made = now.saturating_sub(had.get(&key).copied().unwrap_or(0));
                if made > 0 {
                    st.players.with_stats_mut(player, true, |s| {
                        s.add_block_crafted(&key, u64::from(made))
                    });
                    super::advancements::record_event(
                        st,
                        player,
                        AdvEvent::Crafted(&key, u64::from(made)),
                    );
                    record(st, player, Event::Crafted(&key, made));
                }
            }
        }
        Watch::Station(pos, what, (signal, had)) => {
            // 站点拒绝时命令照样算成功，只能靠累计数有没有变多来认。
            let now = st.factory.as_ref();
            let now = now.and_then(|f| f.quest_tally(pos, borrowed(&what)));
            if now.is_some_and(|(_, now)| now > had) {
                record(st, player, Event::Signal(&signal, 1));
            }
        }
        Watch::Done(signal) => record(st, player, Event::Signal(signal, 1)),
        Watch::Modules(pos, had) => {
            let now = st.factory.as_ref();
            let now = now.map_or_else(Vec::new, |f| f.installed_modules(pos));
            for key in module_signals(&had, &now) {
                record(st, player, Event::Signal(&key, 1));
            }
        }
        Watch::Gear(had) => {
            for key in gear::signals(&had, &gear::snapshot(st, player)) {
                record(st, player, Event::Signal(&key, 1));
            }
        }
        Watch::Attacked(id, kind) => {
            if st.wildlife.actor_record(id).is_none() {
                let key = bare(&kind).to_owned();
                st.players
                    .with_stats_mut(player, true, |s| s.add_mob_killed(&key, 1));
                super::advancements::record_event(st, player, AdvEvent::Killed(&key));
                record(st, player, Event::Killed(&key));
            }
        }
    }
}

/// 玩家做成了一件没有单独命令可对比的事。
pub(in crate::authority) fn signal(st: &mut AuthorityState, player: PlayerId, key: &str, n: u32) {
    record(st, player, Event::Signal(key, n));
}

/// 全服共有的事（发射台到货、跃迁门验收）：在线的每个队伍各记一次；`n` 为 0 不记。
pub(in crate::authority) fn signal_online(st: &mut AuthorityState, key: &str, n: u32) {
    if n == 0 {
        return;
    }
    let online: Vec<PlayerId> = st.online.active_players.keys().copied().collect();
    let mut teams = std::collections::BTreeMap::new();
    for player in online {
        teams.entry(team_key(st, player)).or_insert(player);
    }
    for player in teams.into_values() {
        signal(st, player, key, n);
    }
}

/// 弓弩射中之后：目标没了才算击败。`kind` 是射中前取的种类名。
pub(in crate::authority) fn shot(
    st: &mut AuthorityState,
    player: PlayerId,
    target: u64,
    kind: Option<String>,
) {
    if let Some(kind) = kind {
        after(st, player, Watch::Attacked(target, kind));
    }
}

pub(super) fn record(st: &mut AuthorityState, player: PlayerId, event: Event<'_>) {
    let team = team_key(st, player);
    let now = st.story.quest.clock();
    let host = &mut st.story.quest;
    host.ledger.team_mut(team).record(&host.book, event, now);
}

#[cfg(test)]
mod tests {
    use super::module_signals;

    #[test]
    fn only_newly_inserted_modules_count() {
        let keys = |list: &[&str]| list.iter().map(|k| (*k).to_owned()).collect::<Vec<_>>();
        let had = keys(&["route_slot_kit", "route_mod_supply"]);
        let now = keys(&["route_slot_kit", "route_mod_supply", "route_mod_supply"]);
        let want = keys(&["route:module", "route:module/supply"]);
        assert_eq!(module_signals(&had, &now), want);
        assert!(module_signals(&now, &had).is_empty());
        let extract = module_signals(&[], &keys(&["route_mod_extract_t2"]));
        assert!(extract.contains(&"route:module/extract".to_owned()));
        assert!(module_signals(&[], &keys(&["route_slot_kit"])).is_empty());
        let cover = keys(&["logistics:cover", "logistics:cover/pump"]);
        assert_eq!(module_signals(&[], &keys(&["cover_pump"])), cover);
    }
}
