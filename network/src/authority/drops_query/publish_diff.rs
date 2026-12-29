//! 地形 `Publication` 掉落物差量过滤辅助：跳过未休眠移动堆的 4096 格重编码。

use crate::authority::decks::Decks;
use crate::authority::drop_space::outer_pos_mm;
use crate::authority::publish::group_drops_with_meta;
use crate::authority::state::AuthorityState;
use crate::coords::chunk_of_mm;
use crate::sync::Entity;
use anyhow::Result;
use mw_mod_drops::{DropsSnapshot, DROPS_ID, FLAG_SLEEPING};
use mw_world::{Chunk, ChunkPos};
use std::collections::{BTreeMap, BTreeSet};

/// 掉落物发布刷新计划（仅脏块写回 `published_drops`，未脏块保留原值防覆盖）。
#[derive(Default)]
pub(in crate::authority) struct DropRefreshPlan {
    grouped: BTreeMap<ChunkPos, BTreeMap<u64, Entity>>,
    sleeping: BTreeMap<ChunkPos, BTreeMap<u64, bool>>,
    settled_only: Vec<(ChunkPos, BTreeMap<u64, bool>)>,
    awake_unchanged: Vec<(ChunkPos, Vec<(u64, bool)>)>,
}

impl DropRefreshPlan {
    /// 取某区块规划后的掉落物实体表。
    pub(in crate::authority) fn entities_for(&self, pos: &ChunkPos) -> BTreeMap<u64, Entity> {
        self.grouped.get(pos).cloned().unwrap_or_default()
    }

    /// 仅对实际编入 `dirty` 的区块更新 `published_drops` 与 `published_sleeping`，再同步 `MWD2`。
    pub(in crate::authority) fn commit(
        self,
        st: &mut AuthorityState,
        dirty: &BTreeSet<ChunkPos>,
    ) -> Result<()> {
        for &pos in dirty {
            match self.grouped.get(&pos) {
                Some(ents) => {
                    st.dim.published_drops.insert(pos, ents.clone());
                    let sleeps = self.sleeping.get(&pos).cloned().unwrap_or_default();
                    st.dim.published_sleeping.insert(pos, sleeps);
                }
                None => {
                    st.dim.published_drops.remove(&pos);
                    st.dim.published_sleeping.remove(&pos);
                }
            }
        }
        self.apply_sleep_notes(st)
    }

    /// `dirty` 为空时仅更新休眠位图并同步 `MWD2`。
    pub(in crate::authority) fn apply_sleep_notes(self, st: &mut AuthorityState) -> Result<()> {
        for (pos, sleeps) in self.settled_only {
            st.dim.published_sleeping.insert(pos, sleeps);
        }
        for (pos, pairs) in self.awake_unchanged {
            let entry = st.dim.published_sleeping.entry(pos).or_default();
            for (id, sleeping) in pairs {
                entry.insert(id, sleeping);
            }
        }
        if st.catalog.drops_enabled {
            sync_drop_feed(st)?;
        }
        Ok(())
    }
}

/// 计算本轮掉落物导致的脏块与通知块，跳过未休眠移动堆。
pub(in crate::authority) fn plan_drop_refresh(
    st: &AuthorityState,
    chunks: &BTreeMap<ChunkPos, Chunk>,
    dirty: &mut BTreeSet<ChunkPos>,
    news: &mut BTreeSet<ChunkPos>,
) -> Result<DropRefreshPlan> {
    let mut plan = DropRefreshPlan::default();
    if st.catalog.drops_enabled {
        let now_ms = st.dim.world.now_ms();
        let dim = st.route.cur_dim.as_str();
        let version = st.online.next_scene_rev;
        if let Some((_, snap)) = st.dim.world.snapshot_of::<DropsSnapshot>(DROPS_ID) {
            plan.grouped = group_drops_with_meta(
                snap,
                &st.catalog.items,
                st.catalog.explicit_items,
                dim,
                &st.dim.decks,
                now_ms,
                version,
                |pos| chunks.contains_key(pos),
            )?;
            plan.sleeping = chunk_drop_sleeping(snap, dim, &st.dim.decks, now_ms, |pos| {
                chunks.contains_key(pos)
            });
        }
    }
    let table_len = st.catalog.items.names().len() as u32;
    for (&pos, ents) in &plan.grouped {
        let sleeps = plan.sleeping.get(&pos).cloned().unwrap_or_default();
        let Some(old) = st.dim.published_drops.get(&pos) else {
            dirty.insert(pos);
            news.insert(pos);
            continue;
        };
        if old == ents {
            plan.settled_only.push((pos, sleeps));
            continue;
        }
        if drop_only_awake_move(old, ents, &sleeps, table_len) {
            let kept: Vec<(u64, bool)> = ents
                .iter()
                .filter(|(id, ent)| old.get(id) == Some(*ent))
                .map(|(&id, _)| (id, sleeps.get(&id).copied().unwrap_or(false)))
                .collect();
            if !kept.is_empty() {
                plan.awake_unchanged.push((pos, kept));
            }
            continue;
        }
        dirty.insert(pos);
        if !old.keys().eq(ents.keys()) {
            news.insert(pos);
        }
    }
    for &pos in st.dim.published_drops.keys() {
        if !plan.grouped.contains_key(&pos) && chunks.contains_key(&pos) {
            dirty.insert(pos);
            news.insert(pos);
        }
    }
    Ok(plan)
}

/// 将当前维度的权威掉落物快照同步到 `DropFeedTracker`。
pub(in crate::authority) fn sync_drop_feed(st: &mut AuthorityState) -> Result<()> {
    let now_ms = st.dim.world.now_ms();
    let dim = st.route.cur_dim.as_str();
    if let Some((_, snap)) = st.dim.world.snapshot_of::<DropsSnapshot>(DROPS_ID) {
        st.dim.drop_feed.sync(
            snap,
            &st.catalog.items,
            st.catalog.explicit_items,
            dim,
            &st.dim.decks,
            now_ms,
        )?;
    }
    Ok(())
}

/// 按区块收集当前掉落物的休眠位图。
pub(in crate::authority) fn chunk_drop_sleeping(
    snap: &DropsSnapshot,
    dim: &str,
    decks: &Decks,
    now_ms: u64,
    mut keep: impl FnMut(&ChunkPos) -> bool,
) -> BTreeMap<ChunkPos, BTreeMap<u64, bool>> {
    let mut out = BTreeMap::<ChunkPos, BTreeMap<u64, bool>>::new();
    for d in &snap.drops {
        let loc = snap.location_of(d.id);
        if loc.space.is_some() && loc.dim != dim {
            continue;
        }
        let Some(pos_mm) = outer_pos_mm(decks, dim, &loc, d.pos, now_ms) else {
            continue;
        };
        let chunk = chunk_of_mm(pos_mm);
        if !keep(&chunk) {
            continue;
        }
        out.entry(chunk)
            .or_default()
            .insert(d.id, d.flags & FLAG_SLEEPING != 0);
    }
    out
}

fn decode_entity_stack(data: &[u8], table_len: u32) -> Option<(u32, u32)> {
    if data.len() == 8 {
        mw_wire::decode_drop_payload(data, table_len)
            .ok()
            .map(|p| (p.item_slot, p.count))
    } else {
        mw_wire::decode_drop_meta(data, table_len)
            .ok()
            .map(|m| (m.item_slot, m.count))
    }
}

/// 判定区块的掉落物变化是否仅涉及“ID 集合不变、每堆物品与数量不变、变动堆均未休眠”。
pub(in crate::authority) fn drop_only_awake_move(
    old: &BTreeMap<u64, Entity>,
    next: &BTreeMap<u64, Entity>,
    next_sleeping: &BTreeMap<u64, bool>,
    table_len: u32,
) -> bool {
    if !old.keys().eq(next.keys()) {
        return false;
    }
    for (&id, next_ent) in next {
        let Some(old_ent) = old.get(&id) else {
            return false;
        };
        if old_ent == next_ent {
            continue;
        }
        if next_sleeping.get(&id).copied().unwrap_or(false) {
            return false;
        }
        let Some(old_stack) = decode_entity_stack(&old_ent.data, table_len) else {
            return false;
        };
        let Some(next_stack) = decode_entity_stack(&next_ent.data, table_len) else {
            return false;
        };
        if old_stack != next_stack {
            return false;
        }
    }
    true
}
