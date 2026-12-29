//! 玩家右键唱片机的权威裁决：弹出当前唱片、插入手持唱片，或开启正上方箱体联动播放列表。

use super::{chest_above_state, commit_jukebox, slot_image};
use crate::authority::state::AuthorityState;
use anyhow::{ensure, Context, Result};
use mw_coord::Coord;
use mw_mod_containers::jukebox::{
    disc_signal, is_music_disc, peek_next_track, pick_next_disc_slot, JukeboxState, JUKEBOX_BLOCK,
};
use mw_mod_containers::{ContainersStage, Write};
use mw_mod_player::Op;
use mw_runtime::action::ResKey;
use mw_session::PlayerId;

fn parse_pos(arg: &str) -> Result<[Coord; 3]> {
    let mut it = arg.split(' ').map(str::parse::<Coord>);
    let mut next = || it.next().and_then(Result::ok).context("位置不对");
    let pos = [next()?, next()?, next()?];
    ensure!(it.next().is_none(), "位置不对");
    Ok(pos)
}

/// 执行 `jukebox` 意图命令（`verb == "use"`）。
pub(in crate::authority) fn apply(
    st: &mut AuthorityState,
    player: PlayerId,
    verb: &str,
    arg: &str,
    now: u64,
) -> Result<()> {
    ensure!(verb == "use", "unknown jukebox verb");
    let pos = parse_pos(arg)?;
    ensure!(
        crate::authority::factory_query::in_reach(st, player, pos),
        "够不着唱片机"
    );
    ensure!(
        st.chests.containers.locks.allows(pos, player.0),
        "唱片机已上锁"
    );
    let block_ok = {
        let names = st.block_names_near()?;
        names(pos) == Some(JUKEBOX_BLOCK)
    };
    ensure!(block_ok, "那里没有唱片机");
    let items = st.chests.items().clone();
    let current = st
        .chests
        .containers
        .get(pos)
        .and_then(|c| c.slots().first().copied().flatten());
    let mut chest_stage = ContainersStage::default();
    let mut next_records = st.chests.jukebox.records.clone();
    let game_now = st.world.now_ms();
    let (player_op, notice) = if let Some(disc) = current {
        let key = items.get(disc.item).key.clone();
        chest_stage.put(pos, Write::Image(vec![None]));
        let next = next_records.get(&pos).map_or(0, |r| r.next_track);
        next_records.insert(pos, JukeboxState::stopped(true, next));
        (
            Op::Give {
                key: ResKey::plain(key),
                count: 1,
            },
            "已弹出唱片",
        )
    } else {
        let held = st
            .players
            .state
            .core(player.0)
            .context("player missing")?
            .active()
            .held()
            .filter(|s| s.data.is_none())
            .map(|s| items.get(s.item).key.clone());
        if let Some(key) = held.filter(|k| is_music_disc(k)) {
            let track = disc_signal(&key).unwrap_or(0);
            chest_stage.put(
                pos,
                Write::Image(vec![Some((ResKey::plain(key.clone()), 1))]),
            );
            let above_next = {
                let names = st.block_names_near()?;
                chest_above_state(st, &names, pos)
                    .map_or(0, |(_, s)| peek_next_track(&s, None, 0, &items))
            };
            next_records.insert(pos, JukeboxState::play_direct(track, game_now, above_next));
            (
                Op::Take {
                    key: ResKey::plain(key),
                    count: 1,
                },
                "开始播放唱片",
            )
        } else {
            let pulled = {
                let names = st.block_names_near()?;
                chest_above_state(st, &names, pos).and_then(|(above, mut slots)| {
                    let (slot, track) = pick_next_disc_slot(&slots, None, &items)?;
                    let stack = slots[slot].take()?;
                    let next = peek_next_track(&slots, Some(slot), track, &items);
                    Some((above, slots, slot, stack, track, next))
                })
            };
            let Some((above, slots, slot, stack, track, next)) = pulled else {
                st.online
                    .chat
                    .tell(player, "手里没有唱片，上方箱子也没有唱片".into())?;
                return Ok(());
            };
            chest_stage.put(above, Write::Image(slot_image(&slots, &items)));
            chest_stage.put(pos, Write::Image(slot_image(&[Some(stack)], &items)));
            next_records.insert(
                pos,
                JukeboxState::play_from_chest(track, game_now, above, slot, next),
            );
            commit_jukebox(st, player, chest_stage, None, next_records, now)?;
            st.online
                .chat
                .tell(player, "开始循环播放上方箱体唱片".into())?;
            return Ok(());
        }
    };
    let p_stage = st
        .players
        .plan_all(player, vec![player_op])
        .context("背包放不下或手上的唱片不够")?;
    commit_jukebox(st, player, chest_stage, Some(p_stage), next_records, now)?;
    st.online.chat.tell(player, notice.into())?;
    Ok(())
}
