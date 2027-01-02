//! 远端玩家造型的观察端状态机、屏蔽名单、序号防倒退与本机分享开关。
//!
//! 只存储经协议校验的稳定标识与 `(join, seq)` 水位；缺包、错包、错版本、
//! 未启用接收或被屏蔽时都只输出 `None`（交由 `FigureBook::remote_outfit` 回退到默认款）。
use mw_net::{OutfitRef, WardrobeEvent, WardrobeSnapshot, WARDROBE_VERSION};
use mw_scene::voxel::figure::FigureBook;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
struct PeerLook {
    join: u64,
    seq: u64,
    look: Option<OutfitRef>,
}

/// 同服造型分享的客户端侧状态（不写入世界存档）。
pub(crate) struct RemoteWardrobe {
    receive_enabled: bool,
    share_enabled: bool,
    blocked: BTreeSet<u64>,
    peers: BTreeMap<u64, PeerLook>,
    rejects: BTreeMap<&'static str, u64>,
}

impl Default for RemoteWardrobe {
    fn default() -> Self {
        Self {
            receive_enabled: true,
            share_enabled: false,
            blocked: BTreeSet::new(),
            peers: BTreeMap::new(),
            rejects: BTreeMap::new(),
        }
    }
}

impl RemoteWardrobe {
    /// 断线、重连或离开会话时清空远端缓存并关闭本轮分享许可，重连后须重新确认。
    pub(crate) fn reset_session(&mut self) {
        self.share_enabled = false;
        self.peers.clear();
    }

    /// 切换维度时清空当前可见集合，保留本机接收开关与屏蔽名单。
    pub(crate) fn clear_peers(&mut self) {
        self.peers.clear();
    }

    pub(crate) fn share_enabled(&self) -> bool {
        self.share_enabled
    }

    pub(crate) fn set_share_enabled(&mut self, on: bool) {
        self.share_enabled = on;
    }

    pub(crate) fn receive_enabled(&self) -> bool {
        self.receive_enabled
    }

    /// 开闭接收全部远端造型。关闭时立即清空所有远端外观并保留 `(join, seq)` 水位；
    /// 返回需要清掉衣物关节运动历史的玩家编号。
    pub(crate) fn set_receive_enabled(&mut self, on: bool) -> Vec<u64> {
        if self.receive_enabled == on {
            return Vec::new();
        }
        self.receive_enabled = on;
        if on {
            return Vec::new();
        }
        let mut cleared = Vec::new();
        for (&id, slot) in &mut self.peers {
            if slot.look.take().is_some() {
                cleared.push(id);
            }
        }
        cleared
    }

    /// 屏蔽某名玩家：立即清除其远端造型但保留 `(join, seq)` 水位以拒收迟到消息。
    pub(crate) fn block_player(&mut self, id: u64) -> bool {
        self.blocked.insert(id);
        let Some(slot) = self.peers.get_mut(&id) else {
            return false;
        };
        slot.look.take().is_some()
    }

    /// 解除屏蔽后返回 `true`，提示调用方请求服务端重发完整快照以恢复同序号选择。
    pub(crate) fn unblock_player(&mut self, id: u64) -> bool {
        self.blocked.remove(&id)
    }

    /// 仅保留当前可见玩家，返回离场且需要清理关节运动历史的玩家编号。
    pub(crate) fn retain_visible(&mut self, visible: &BTreeMap<u64, super::Track>) -> Vec<u64> {
        let mut removed = Vec::new();
        self.peers.retain(|id, _| {
            let keep = visible.contains_key(id);
            if !keep {
                removed.push(*id);
            }
            keep
        });
        removed
    }

    /// 根据本机是否开启分享以及生效层是否携带版本，生成上行造型载荷（无版本时按撤销处理）。
    pub(crate) fn share_payload(&self, book: &FigureBook, local_id: &str) -> Option<OutfitRef> {
        if !self.share_enabled {
            return None;
        }
        let id = book.outfit_identity(local_id)?;
        Some(OutfitRef {
            pack: id.pack.to_owned(),
            id: id.id.to_owned(),
            version: id.version.to_owned(),
        })
    }

    /// 应用服务端发来的完整快照或增量更新；返回造型真正发生变化、需清掉关节历史的玩家编号。
    pub(crate) fn apply(
        &mut self,
        snap: WardrobeSnapshot,
        visible: &BTreeMap<u64, super::Track>,
    ) -> Vec<u64> {
        let mut changed = Vec::new();
        let mut seen = BTreeSet::new();
        for ev in snap.entries {
            if !self.valid_event(&ev) {
                self.note_reject("invalid_event");
                continue;
            }
            if !visible.contains_key(&ev.player) {
                self.note_reject("not_visible");
                continue;
            }
            seen.insert(ev.player);
            let allowed = self.receive_enabled && !self.blocked.contains(&ev.player);
            let next_look = allowed.then_some(ev.look).flatten();
            match self.peers.get_mut(&ev.player) {
                Some(cur) if ev.join < cur.join => {
                    self.note_reject("stale_join");
                }
                Some(cur) if ev.join == cur.join && !snap.full && ev.seq <= cur.seq => {
                    self.note_reject("stale_seq");
                }
                Some(cur) if ev.join == cur.join && snap.full && ev.seq < cur.seq => {
                    self.note_reject("stale_seq");
                }
                Some(cur) => {
                    let prev_look = cur.look.clone();
                    let join_changed = ev.join > cur.join;
                    cur.join = ev.join;
                    cur.seq = ev.seq;
                    cur.look = next_look;
                    if join_changed || cur.look != prev_look {
                        changed.push(ev.player);
                    }
                }
                None => {
                    let had = next_look.is_some();
                    self.peers.insert(
                        ev.player,
                        PeerLook {
                            join: ev.join,
                            seq: ev.seq,
                            look: next_look,
                        },
                    );
                    if had {
                        changed.push(ev.player);
                    }
                }
            }
        }
        if snap.full {
            self.peers.retain(|id, slot| {
                if seen.contains(id) {
                    return true;
                }
                if slot.look.is_some() {
                    changed.push(*id);
                }
                false
            });
        }
        changed.sort_unstable();
        changed.dedup();
        changed
    }

    /// 导出允许绘制的远端造型映射（未启用或已屏蔽的编号不包含在内）。
    pub(crate) fn resolved(&self) -> BTreeMap<u64, OutfitRef> {
        if !self.receive_enabled {
            return BTreeMap::new();
        }
        self.peers
            .iter()
            .filter_map(|(&id, slot)| {
                if self.blocked.contains(&id) {
                    return None;
                }
                slot.look.clone().map(|look| (id, look))
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn reject_count(&self, reason: &'static str) -> u64 {
        self.rejects.get(reason).copied().unwrap_or(0)
    }

    fn note_reject(&mut self, reason: &'static str) {
        *self.rejects.entry(reason).or_insert(0) += 1;
    }

    fn valid_event(&self, ev: &WardrobeEvent) -> bool {
        ev.version == WARDROBE_VERSION
            && ev.player > 0
            && ev.join > 0
            && ev.look.as_ref().is_none_or(|l| l.validate().is_ok())
    }
}
