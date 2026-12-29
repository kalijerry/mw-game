//! 唱片机的服务端权威宿主持有、存档域（`authority-jukebox`）、右键交互与信号/景象输出。
//!
//! 唱片物品本体始终保存在 `chests` v4 单槽容器（以及正上方箱体）内，切曲时通过容器暂存差量与交接日志原子搬运，
//! 确保插拔、轮播、拆机与重启读档全链路严格守恒，不丢盘不复制。

mod step;
#[cfg(test)]
mod tests;
mod use_cmd;

pub(in crate::authority) use use_cmd::apply;

use super::ChestHost;
use crate::authority::handoff::Ledger;
use crate::authority::handoff_hook::Part;
use crate::authority::state::{qualify, AuthorityState};
use crate::authority::writers::JUKEBOX as JUKEBOX_WRITER;
use anyhow::{anyhow, bail, Result};
use mw_coord::Coord;
use mw_items::{ItemRegistry, ItemStack};
use mw_journal::Handoff;
use mw_mod_containers::jukebox::{
    decode_records, encode_records, is_playlist_chest, JukeboxState, JUKEBOX_RADIUS,
};
use mw_mod_containers::ContainersStage;
use mw_runtime::action::ResKey;
use mw_save::StateStore;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::spectacle::{Spectacle, SpectacleKind};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

/// 意图目标系统名。
pub(in crate::authority) const SYSTEM: &str = "jukebox";
/// 存档与日志域名。
pub(in crate::authority) const DOMAIN: &str = "authority-jukebox";

/// 单个维度的唱片机播放状态宿主。
#[derive(Default)]
pub(in crate::authority) struct JukeboxHost {
    pub(in crate::authority) rev: u64,
    pub(in crate::authority) records: BTreeMap<[Coord; 3], JukeboxState>,
    pub(in crate::authority) dirty: bool,
    emitted: BTreeSet<[Coord; 3]>,
}

impl JukeboxHost {
    pub(in crate::authority) fn load(store: &mut dyn StateStore) -> Result<Self> {
        let Some(bytes) = store.read_state(DOMAIN)? else {
            return Ok(Self::default());
        };
        let (rev, records) = decode_records(&bytes).map_err(|e| anyhow!("{DOMAIN}: {e}"))?;
        Ok(Self {
            rev,
            records,
            dirty: false,
            emitted: BTreeSet::new(),
        })
    }

    /// 交出要写盘的字节并清脏标记；从未用过唱片机时不写这个域。
    pub(in crate::authority) fn take_save(&mut self) -> Option<Vec<u8>> {
        self.dirty = false;
        (self.rev > 0 || !self.records.is_empty()).then(|| encode_records(self.rev, &self.records))
    }

    fn apply_stage(&mut self, bytes: &[u8]) -> Result<()> {
        let (rev, records) = decode_records(bytes).map_err(|e| anyhow!("{DOMAIN}: {e}"))?;
        self.rev = rev;
        self.records = records;
        self.dirty = true;
        Ok(())
    }

    pub(in crate::authority) fn playing_cells(&self) -> BTreeSet<[Coord; 3]> {
        self.records
            .iter()
            .filter(|(_, s)| s.playing)
            .map(|(p, _)| *p)
            .collect()
    }
}

/// 按带维度的域名切到对应维度后重放。
pub(in crate::authority) fn redo_in(
    st: &mut AuthorityState,
    name: &str,
    stage: &[u8],
    post_rev: u64,
) -> Result<()> {
    let (_, dim) = crate::authority::state::split_qualified(name)?;
    st.in_dim(&dim, |st| redo(st, stage, post_rev))?
}

/// 交接日志重放。
fn redo(st: &mut AuthorityState, stage: &[u8], post_rev: u64) -> Result<()> {
    st.chests.jukebox.apply_stage(stage)?;
    if st.chests.jukebox.rev != post_rev {
        bail!(
            "domain {DOMAIN} redone to revision {}",
            st.chests.jukebox.rev
        );
    }
    Ok(())
}

pub(super) fn slot_image(
    slots: &[Option<ItemStack>],
    items: &ItemRegistry,
) -> Vec<mw_mod_containers::Slot> {
    slots
        .iter()
        .map(|s| {
            s.map(|st| {
                let data = st
                    .data
                    .and_then(|d| items.try_item_data(d))
                    .map(|d| d.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                    .unwrap_or_default();
                (ResKey::new(items.get(st.item).key.clone(), data), st.count)
            })
        })
        .collect()
}

/// 唱片机正上方格子的查询结果：区分未加载区块与已加载非箱体，避免未加载时误断播放列表。
pub(super) enum AboveChest {
    /// 上方区块未加载：暂缓结算并保留当前状态。
    Unloaded,
    /// 上方区块已加载（或已达 `Coord::MAX` 边界），但不存在可访问的播放列表箱体。
    Missing,
    /// 上方存在可访问的播放列表箱体。
    Present([Coord; 3], Vec<Option<ItemStack>>),
}

pub(super) fn chest_above_state<'a>(
    st: &AuthorityState,
    names: &dyn Fn([Coord; 3]) -> Option<&'a str>,
    pos: [Coord; 3],
) -> AboveChest {
    let Some(y) = pos[1].checked_add(1) else {
        return AboveChest::Missing;
    };
    let above = [pos[0], y, pos[2]];
    let Some(block) = names(above) else {
        return AboveChest::Unloaded;
    };
    if !is_playlist_chest(block) {
        return AboveChest::Missing;
    }
    let owner = st.chests.containers.locks.get(pos).map_or(0, |a| a.owner());
    if !st.chests.containers.locks.allows(above, owner) {
        return AboveChest::Missing;
    }
    match st.chests.containers.get(above) {
        Some(chest) => AboveChest::Present(above, chest.slots().to_vec()),
        None => AboveChest::Missing,
    }
}

pub(super) fn commit_jukebox(
    st: &mut AuthorityState,
    player: PlayerId,
    chest_stage: ContainersStage,
    p_stage: Option<mw_mod_player::PlayerStage>,
    next_records: BTreeMap<[Coord; 3], JukeboxState>,
    now: u64,
) -> Result<()> {
    let next_rev = st.chests.jukebox.rev + 1;
    let jb_part = Part {
        name: qualify(DOMAIN, &st.route.cur_dim),
        pre: st.chests.jukebox.rev,
        post: next_rev,
        stage: encode_records(next_rev, &next_records),
    };
    let mut parts = vec![jb_part];
    parts.extend(st.chest_part(&chest_stage));
    if let Some(ps) = &p_stage {
        parts.extend(st.player_part(player, ps));
    }
    let who = (PlayerId(JUKEBOX_WRITER), OpId(next_rev), now, Digest(0));
    st.log_parts(Ledger::Server, who, Handoff::None, parts, &[])?;
    st.chests.commit(chest_stage, now);
    if let Some(ps) = p_stage {
        st.players.commit_player(player, ps, now);
    }
    st.chests.jukebox.rev = next_rev;
    st.chests.jukebox.records = next_records;
    st.chests.jukebox.dirty = true;
    Ok(())
}

impl AuthorityState {
    /// 把唱片机当前 1–15 模拟信号强度送进电路端口，供比较器与信号线读取。
    pub(in crate::authority) fn hear_jukeboxes(&mut self, now_ms: u64) {
        let prev = std::mem::take(&mut self.chests.jukebox.emitted);
        let signals: Vec<([Coord; 3], u8)> = self
            .chests
            .jukebox
            .records
            .iter()
            .filter_map(|(&pos, st)| Some((pos, st.signal()?)))
            .collect();
        let mut live = BTreeSet::new();
        for (pos, level) in signals {
            self.circuit.site_mut().emit(pos, Some(level), now_ms);
            live.insert(pos);
        }
        for pos in prev.difference(&live) {
            self.circuit.site_mut().emit(*pos, None, now_ms);
        }
        self.chests.jukebox.emitted = live;
    }

    /// 供区块发布使用的唱片机景象列表（随区块同步给进出范围的所有玩家）。
    pub(in crate::authority) fn jukebox_spectacles(&self) -> Vec<(BlockPos, Spectacle)> {
        self.chests
            .jukebox
            .records
            .iter()
            .filter(|(_, s)| s.playing || s.track != 0 || s.next_track != 0)
            .map(|(&[x, y, z], s)| {
                let at = BlockPos::new(x, y, z);
                (
                    at,
                    Spectacle {
                        kind: SpectacleKind::Jukebox {
                            track: s.track,
                            next: s.next_track,
                            playing: s.playing,
                            start_ms: s.start_ms,
                        },
                        at,
                        radius: JUKEBOX_RADIUS as u8,
                        permille: if s.playing { 1000 } else { 0 },
                    },
                )
            })
            .collect()
    }
}

impl ChestHost {
    pub(super) fn load_jukebox(&mut self, store: &mut dyn StateStore) -> Result<()> {
        self.jukebox = JukeboxHost::load(store)?;
        Ok(())
    }
}
