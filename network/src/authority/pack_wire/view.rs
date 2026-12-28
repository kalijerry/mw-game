//! [`PackWorld`] 的服务端实现：读当前世界，写操作只记下，由 [`Effects`] 在成功后落实。

use super::super::death_scatter::{table_index, DROP_CAP};
use super::super::state::AuthorityState;
use super::super::terrain::{TerrainSnapshot, TERRAIN_ID};
use super::super::wildlife::Wildlife;
use anyhow::{anyhow, ensure, Result};
use mw_coord::Coord;
use mw_items::ItemRegistry;
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_packs::server::{PackActor, PackWorld};
use mw_runtime::action::ResKey;
use mw_runtime::ActorPose;
use mw_session::PlayerId;
use mw_world::{BlockPos, ChunkPos};

/// 掉在 `at` 格里的一堆：世界物品表编号与数量。
pub(super) struct Pile {
    pub at: [Coord; 3],
    pub item: u32,
    pub count: u32,
}

#[derive(Default)]
struct Staged {
    drops: Vec<([Coord; 3], String, u32)>,
    said: Vec<(u64, String)>,
    moves: Vec<(u64, ActorPose)>,
}

/// 回调期间借给包的世界。
pub(super) struct View<'a> {
    dimension: &'a str,
    terrain: Option<&'a TerrainSnapshot>,
    names: &'a [String],
    items: &'a ItemRegistry,
    wildlife: &'a Wildlife,
    drops_enabled: bool,
    /// 被操作的格子与发起的玩家；固定步长里都没有。
    home: Option<[Coord; 3]>,
    player: Option<u64>,
    staged: Staged,
}

pub(super) fn name_at<'a>(
    terrain: Option<&TerrainSnapshot>,
    names: &'a [String],
    at: BlockPos,
) -> Option<&'a String> {
    let id = terrain?.chunks.get(&at.chunk())?.get(at.local());
    names.get(id.0 as usize)
}

impl<'a> View<'a> {
    pub(super) fn new(
        st: &'a AuthorityState,
        player: Option<u64>,
        home: Option<[Coord; 3]>,
    ) -> Self {
        Self {
            dimension: st.route.cur_dim.as_str(),
            terrain: st
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .map(|(_, t)| t),
            names: &st.catalog.block_names,
            items: &st.players.reg,
            wildlife: &st.wildlife,
            drops_enabled: st.catalog.drops_enabled,
            home,
            player,
            staged: Staged::default(),
        }
    }

    pub(super) fn into_effects(self) -> Effects {
        Effects(self.staged)
    }

    /// 带上本次已记下的移动。
    fn moved(&self, mut actor: PackActor) -> PackActor {
        let last = self.staged.moves.iter().rev().find(|m| m.0 == actor.id);
        if let Some(&(_, pose)) = last {
            actor.pose = pose;
        }
        actor
    }
}

impl PackWorld for View<'_> {
    fn dimension(&self) -> &str {
        self.dimension
    }

    fn block(&self, at: BlockPos) -> Option<String> {
        name_at(self.terrain, self.names, at).cloned()
    }

    fn actor(&self, id: u64) -> Option<PackActor> {
        self.wildlife.pack_actor(id).map(|a| self.moved(a))
    }

    fn actors_in_chunk(&self, chunk: ChunkPos) -> Vec<PackActor> {
        let mut ids: Vec<u64> = self
            .wildlife
            .pack_actors_in(chunk)
            .iter()
            .map(|a| a.id)
            .chain(self.staged.moves.iter().map(|m| m.0))
            .collect();
        ids.sort_unstable();
        ids.dedup();
        let here = |a: &PackActor| {
            let c = a.pose.chunk();
            ChunkPos::new(c.x, c.y, c.z) == chunk
        };
        ids.into_iter()
            .filter_map(|id| self.actor(id))
            .filter(here)
            .collect()
    }

    fn set_actor_pose(&mut self, id: u64, pose: ActorPose) -> Result<(), String> {
        if self.wildlife.pack_actor(id).is_none() {
            return Err(format!("没有这只生物：{id}"));
        }
        let c = pose.chunk();
        if !self.wildlife.is_loaded(ChunkPos::new(c.x, c.y, c.z)) {
            return Err(format!("目标区块没有载入：{id}"));
        }
        self.staged.moves.push((id, pose));
        Ok(())
    }

    fn drop_item(&mut self, key: &str, count: u32) -> Result<(), String> {
        let at = self
            .home
            .ok_or("固定步长里没有操作位置，请用 drop_item_at")?;
        self.drop_item_at(BlockPos::new(at[0], at[1], at[2]), key, count)
    }

    fn drop_item_at(&mut self, at: BlockPos, key: &str, count: u32) -> Result<(), String> {
        if !self.drops_enabled {
            return Err("本服停用了掉落物".into());
        }
        if count == 0 || self.items.id(key).is_none() {
            return Err(format!("掉不出物品：{key} x{count}"));
        }
        if name_at(self.terrain, self.names, at).is_none() {
            return Err("掉落处的区块没有载入".into());
        }
        self.staged
            .drops
            .push(([at.x, at.y, at.z], key.to_owned(), count));
        Ok(())
    }

    fn tell(&mut self, message: &str) {
        if let Some(player) = self.player {
            self.tell_player(player, message);
        }
    }

    fn tell_player(&mut self, player: u64, message: &str) {
        self.staged.said.push((player, message.to_owned()));
    }
}

/// 一次回调记下的改动，落实之前什么都没变。
pub(in crate::authority) struct Effects(Staged);

impl Effects {
    /// 按堆叠上限拆好的掉落堆。`others` 是同一操作里默认规则要生成的堆数。
    /// 放不下或物品表里没有时返回错误，调用方应整个放弃。
    pub(super) fn piles(&self, st: &AuthorityState, others: usize) -> Result<Vec<Pile>> {
        let mut piles = Vec::new();
        if self.0.drops.is_empty() {
            return Ok(piles);
        }
        let used = st
            .world
            .snapshot_of::<DropsSnapshot>(DROPS_ID)
            .map_or(DROP_CAP, |(_, s)| s.drop_count);
        let room = DROP_CAP.saturating_sub(used).saturating_sub(others);
        for (at, key, count) in &self.0.drops {
            let item = table_index(st, &ResKey::plain(key.clone()));
            let item = item.ok_or_else(|| anyhow!("item not in world table: {key}"))?;
            let reg = &st.players.reg;
            let id = reg.id(key).ok_or_else(|| anyhow!("unknown item: {key}"))?;
            let max = reg.max_stack(id).max(1);
            let stacks = count.div_ceil(max) as usize;
            ensure!(stacks <= room.saturating_sub(piles.len()), "地面掉落已满");
            let mut left = *count;
            while left > 0 {
                let n = left.min(max);
                left -= n;
                piles.push(Pile {
                    at: *at,
                    item,
                    count: n,
                });
            }
        }
        Ok(piles)
    }

    /// 掉落之外的改动：移动生物、发提示。在操作成功之后调。
    pub(in crate::authority) fn finish(self, st: &mut AuthorityState) -> Result<()> {
        for (id, pose) in self.0.moves {
            st.wildlife.pack_set_pose(id, pose);
        }
        for (player, line) in self.0.said {
            st.online.chat.tell(PlayerId(player), line)?;
        }
        Ok(())
    }
}
