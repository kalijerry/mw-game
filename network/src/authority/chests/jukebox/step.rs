//! 唱片机每刻推进：自动启动漏斗投盘、上方箱体联动无缝轮播与播完归还原槽（严格守恒）。

use super::{chest_above_state, commit_jukebox, slot_image, AboveChest};
use crate::authority::state::AuthorityState;
use crate::authority::writers::JUKEBOX as JUKEBOX_WRITER;
use anyhow::Result;
use mw_coord::Coord;
use mw_items::ItemRegistry;
use mw_mod_containers::jukebox::{
    disc_signal, peek_next_track, pick_next_disc_slot, return_disc_slot, JukeboxState,
    JUKEBOX_BLOCK, JUKEBOX_SLOTS,
};
use mw_mod_containers::{ContainersStage, Write};
use mw_session::PlayerId;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn advance_due(
    pos: [Coord; 3],
    stack: mw_items::ItemStack,
    st: JukeboxState,
    above: AboveChest,
    now: u64,
    items: &ItemRegistry,
    chest_stage: &mut ContainersStage,
) -> JukeboxState {
    if !st.playlist {
        return JukeboxState {
            playing: false,
            finished: true,
            next_track: 0,
            ..st
        };
    }
    let (chest_pos, mut slots) = match above {
        AboveChest::Unloaded => return st,
        AboveChest::Missing => {
            return JukeboxState {
                playing: false,
                finished: true,
                playlist: false,
                next_track: 0,
                ..st
            };
        }
        AboveChest::Present(chest_pos, slots) => (chest_pos, slots),
    };
    let Some(ret_slot) = return_disc_slot(&slots, usize::from(st.source_slot)) else {
        return JukeboxState {
            playing: false,
            finished: true,
            playlist: false,
            ..st
        };
    };
    slots[ret_slot] = Some(stack);
    if let Some((next_slot, next_track)) =
        pick_next_disc_slot(&slots, Some(usize::from(st.source_slot)), items)
    {
        let taken = slots[next_slot].take().unwrap();
        let preview = peek_next_track(&slots, Some(next_slot), next_track, items);
        chest_stage.put(chest_pos, Write::Image(slot_image(&slots, items)));
        chest_stage.put(pos, Write::Image(slot_image(&[Some(taken)], items)));
        JukeboxState::play_from_chest(next_track, now, chest_pos, next_slot, preview)
    } else {
        chest_stage.put(chest_pos, Write::Image(slot_image(&slots, items)));
        chest_stage.put(pos, Write::Image(vec![None]));
        JukeboxState::stopped(false, 0)
    }
}

impl AuthorityState {
    /// 推进当前维度的所有唱片机。区块未加载时保留状态不动，确保不丢盘不复制。
    pub(in crate::authority) fn step_jukeboxes(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        let items = self.chests.items().clone();
        let candidates: BTreeSet<[Coord; 3]> = self
            .chests
            .containers
            .iter()
            .filter(|(_, c)| c.slots().len() == JUKEBOX_SLOTS)
            .map(|(p, _)| *p)
            .chain(self.chests.jukebox.records.keys().copied())
            .collect();
        if candidates.is_empty() {
            return Ok(());
        }
        let mut chest_stage = ContainersStage::default();
        let mut next_records: BTreeMap<[Coord; 3], JukeboxState> =
            self.chests.jukebox.records.clone();
        let mut changed_meta = false;
        let names_fn = self.block_names_near()?;
        for pos in candidates {
            let Some(block) = names_fn(pos) else {
                continue;
            };
            if block != JUKEBOX_BLOCK {
                changed_meta |= next_records.remove(&pos).is_some();
                continue;
            }
            let disc = self
                .chests
                .containers
                .get(pos)
                .and_then(|c| c.slots().first().copied().flatten());
            let prev = next_records.get(&pos).copied();
            let above = chest_above_state(self, &names_fn, pos);
            match (disc, prev) {
                (Some(stack), Some(st)) if st.is_due(now) => {
                    let next = advance_due(pos, stack, st, above, now, &items, &mut chest_stage);
                    if next != st {
                        next_records.insert(pos, next);
                        changed_meta = true;
                    }
                }
                (Some(stack), None) => {
                    if let Some(track) = disc_signal(&items.get(stack.item).key) {
                        next_records.insert(pos, JukeboxState::play_direct(track, now, 0));
                        changed_meta = true;
                    }
                }
                (Some(stack), Some(st)) if !st.playing && !st.finished => {
                    if let Some(track) = disc_signal(&items.get(stack.item).key) {
                        next_records.insert(pos, JukeboxState::play_direct(track, now, 0));
                        changed_meta = true;
                    }
                }
                (Some(_), Some(st)) if st.playing => {
                    let preview = if !st.playlist {
                        0
                    } else {
                        match above {
                            AboveChest::Unloaded => st.next_track,
                            AboveChest::Missing => 0,
                            AboveChest::Present(_, ref s) => peek_next_track(
                                s,
                                Some(usize::from(st.source_slot)),
                                st.track,
                                &items,
                            ),
                        }
                    };
                    if preview != st.next_track {
                        next_records.insert(
                            pos,
                            JukeboxState {
                                next_track: preview,
                                ..st
                            },
                        );
                        changed_meta = true;
                    }
                }
                (None, Some(st)) if st.playing || st.finished || st.track != 0 => {
                    next_records.insert(pos, JukeboxState::stopped(st.manual_stop, 0));
                    changed_meta = true;
                }
                (None, prev_opt) => {
                    let manual = prev_opt.is_some_and(|s| s.manual_stop);
                    let preview = match above {
                        AboveChest::Unloaded => prev_opt.map_or(0, |s| s.next_track),
                        AboveChest::Missing => 0,
                        AboveChest::Present(_, ref s) => peek_next_track(s, None, 0, &items),
                    };
                    if !manual {
                        if let AboveChest::Present(chest_pos, mut slots) = above {
                            if let Some((slot, track)) = pick_next_disc_slot(&slots, None, &items) {
                                let taken = slots[slot].take().unwrap();
                                let next = peek_next_track(&slots, Some(slot), track, &items);
                                chest_stage
                                    .put(chest_pos, Write::Image(slot_image(&slots, &items)));
                                chest_stage
                                    .put(pos, Write::Image(slot_image(&[Some(taken)], &items)));
                                next_records.insert(
                                    pos,
                                    JukeboxState::play_from_chest(
                                        track, now, chest_pos, slot, next,
                                    ),
                                );
                                changed_meta = true;
                                continue;
                            }
                        }
                    }
                    if let Some(st) = prev_opt.filter(|s| s.next_track != preview) {
                        next_records.insert(
                            pos,
                            JukeboxState {
                                next_track: preview,
                                ..st
                            },
                        );
                        changed_meta = true;
                    }
                }
                _ => {}
            }
        }
        drop(names_fn);
        if !changed_meta && mw_runtime::action::Stage::is_empty(&chest_stage) {
            return Ok(());
        }
        commit_jukebox(
            self,
            PlayerId(JUKEBOX_WRITER),
            chest_stage,
            None,
            next_records,
            now,
        )
    }
}
