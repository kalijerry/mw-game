//! 选装玩法包（战斗）对生物台账的读写入口：按种类列出、生成、改位姿、暂停游走与移除。
//! 全部经生物域的 `Op` 提交，增量照常发布给分区流，在线客户端沿现有生物通道看到这些个体。

use super::Wildlife;
use mw_mod_actors::{ActorsRead, Op as ActorOp};
use mw_runtime::{ActorDelta, ActorPose, ActorRecord, Residency};
use mw_world::Coord;
use std::collections::BTreeSet;

impl Wildlife {
    /// 台账里某个编号的记录（活跃或停放）。
    pub(in crate::authority) fn actor_record(&self, id: u64) -> Option<ActorRecord> {
        self.actors.book().get(id).copied()
    }

    /// 某个编号的种类名；台账里没有时为空。
    pub(in crate::authority) fn kind_name(&self, id: u64) -> Option<String> {
        let kind = self.actor_record(id)?.kind;
        self.actors.names().name(kind).map(str::to_owned)
    }

    /// 台账里某个编号是不是指定种类。
    pub(in crate::authority) fn is_kind(&self, id: u64, kind: &str) -> bool {
        let handle = self.actors.names().handle(kind);
        handle.is_some() && self.actor_record(id).map(|r| r.kind) == handle
    }

    /// 若干种类合在一起的活跃个体与位姿，按编号升序。
    pub(in crate::authority) fn active_of_any(&self, kinds: &[&str]) -> Vec<(u64, ActorPose)> {
        if kinds.is_empty() || self.actors.book().active().next().is_none() {
            return Vec::new();
        }
        let handles: Vec<_> = kinds
            .iter()
            .filter_map(|k| self.actors.names().handle(k))
            .collect();
        if handles.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<_> = self
            .actors
            .book()
            .active()
            .filter(|r| handles.contains(&r.kind))
            .map(|r| (r.id, r.pose))
            .collect();
        if out.len() > 1 {
            out.sort_by_key(|&(id, _)| id);
        }
        out
    }

    /// 单遍扫描返回指定种类的 `(编号, 种类名, 位姿)`，按编号升序。
    #[cfg_attr(not(feature = "combat"), allow(dead_code))]
    pub(in crate::authority) fn active_with_kind(
        &self,
        kinds: &[&'static str],
    ) -> Vec<(u64, &'static str, ActorPose)> {
        if kinds.is_empty() || self.actors.book().active().next().is_none() {
            return Vec::new();
        }
        let pairs: Vec<_> = kinds
            .iter()
            .filter_map(|&k| self.actors.names().handle(k).map(|h| (h, k)))
            .collect();
        if pairs.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for r in self.actors.book().active() {
            if let Some(&(_, kind)) = pairs.iter().find(|&&(h, _)| h == r.kind) {
                out.push((r.id, kind, r.pose));
            }
        }
        if out.len() > 1 {
            out.sort_by_key(|&(id, _, _)| id);
        }
        out
    }

    /// 若干种类合在一起的活跃个体完整记录（含留存策略），按编号升序。
    #[cfg_attr(not(feature = "combat"), allow(dead_code))]
    pub(in crate::authority) fn active_records_of_any(&self, kinds: &[&str]) -> Vec<ActorRecord> {
        if kinds.is_empty() || self.actors.book().active().next().is_none() {
            return Vec::new();
        }
        let handles: Vec<_> = kinds
            .iter()
            .filter_map(|k| self.actors.names().handle(k))
            .collect();
        if handles.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<_> = self
            .actors
            .book()
            .active()
            .filter(|r| handles.contains(&r.kind))
            .copied()
            .collect();
        if out.len() > 1 {
            out.sort_by_key(|r| r.id);
        }
        out
    }

    /// 指定种类的活跃个体与位姿，按编号升序。
    pub(in crate::authority) fn active_of(&self, kind: &str) -> Vec<(u64, ActorPose)> {
        if self.actors.book().active().next().is_none() {
            return Vec::new();
        }
        let Some(handle) = self.actors.names().handle(kind) else {
            return Vec::new();
        };
        let mut out: Vec<_> = self
            .actors
            .book()
            .active()
            .filter(|r| r.kind == handle)
            .map(|r| (r.id, r.pose))
            .collect();
        if out.len() > 1 {
            out.sort_by_key(|&(id, _)| id);
        }
        out
    }

    /// 活跃与停放的全部编号。
    pub(in crate::authority) fn live_ids(&self) -> BTreeSet<u64> {
        let book = self.actors.book();
        book.active().chain(book.parked()).map(|r| r.id).collect()
    }

    /// 移除 `center` 周围 `blocks` 格内的这几种个体（停放的也算），不掉东西、不算击倒。
    #[cfg_attr(not(feature = "combat"), allow(dead_code))]
    pub(in crate::authority) fn clear_around(
        &mut self,
        kinds: &[&str],
        center: [f64; 3],
        blocks: f64,
    ) {
        let near: Vec<u64> = self
            .live_ids()
            .into_iter()
            .filter(|&id| kinds.iter().any(|k| self.is_kind(id, k)))
            .filter(|&id| {
                self.actor_record(id).is_some_and(|r| {
                    let at = r.pose.pos_mm.map(|v| v as f64 / 1_000.0);
                    let d2: f64 = (0..3).map(|i| (at[i] - center[i]).powi(2)).sum();
                    d2 < blocks * blocks
                })
            })
            .collect();
        for id in near {
            self.despawn(id);
        }
    }

    /// 生成一个指定留存策略的个体，返回新编号；种类未登记返回 `None`。
    pub(in crate::authority) fn spawn_with(
        &mut self,
        kind: &str,
        pos_mm: [Coord; 3],
        residency: Residency,
    ) -> Option<u64> {
        let deltas = self.run_actor_op(ActorOp::SpawnWith {
            kind: kind.to_owned(),
            pos_mm,
            residency,
        });
        deltas.iter().find_map(|d| match d {
            ActorDelta::Spawned(r) => Some(r.id),
            _ => None,
        })
    }

    /// 直接设定活跃个体的位姿。
    pub(in crate::authority) fn stride(&mut self, id: u64, pose: ActorPose) {
        if !self.carried(id) {
            self.set_pose(id, pose);
        }
    }

    /// 直接改位姿，击退和爆炸的冲量也走这里。
    pub(in crate::authority) fn set_pose(&mut self, id: u64, pose: ActorPose) {
        self.run_actor_op(ActorOp::SetPose { id, pose });
    }

    /// 暂停被动游走，移动由玩法包接管。
    pub(in crate::authority) fn freeze(&mut self, id: u64) {
        self.run_actor_op(ActorOp::SetNextTurn {
            id,
            next_turn_ms: u64::MAX,
        });
    }
}
