//! 选装畜牧宿主需要的生物读写：列出活动个体，生成指定种类的个体。

use super::{ActorOp, ActorsRead, Wildlife};
use mw_runtime::{ActorDelta, ActorPose, Residency};
use mw_world::Coord;

/// 一个活动个体：编号、种类名称、位置（毫米）。
pub(in crate::authority) type ActiveActor = (u64, String, [Coord; 3]);

impl Wildlife {
    /// 全部活动个体（纯底座生态共用），按编号有序。停放的个体不在内。
    pub(in crate::authority) fn active_actors_all(&self) -> Vec<ActiveActor> {
        let names = self.actors.names();
        self.actors
            .book()
            .active()
            .filter_map(|rec| Some((rec.id, names.name(rec.kind)?.to_owned(), rec.pose.pos_mm)))
            .collect()
    }

    /// 全部活动个体，按编号有序。停放的个体不在内。
    #[cfg_attr(not(feature = "husbandry"), allow(dead_code))]
    pub(in crate::authority) fn active_actors(&self) -> Vec<ActiveActor> {
        self.active_actors_all()
    }

    /// 让 `walk` 接手一批个体的走动：它返回新脚位和朝向的个体按此摆放，原有的直线游走停掉。
    /// 被骑着的不在其列。
    #[allow(dead_code)]
    pub(in crate::authority) fn drive(
        &mut self,
        mut walk: impl FnMut(u64, &str, [Coord; 3], i32) -> Option<([Coord; 3], i32)>,
    ) {
        let names = self.actors.names();
        let moves: Vec<_> = self
            .actors
            .book()
            .active()
            .filter(|r| !self.ridden(r.id) && !self.carried(r.id))
            .filter_map(|r| {
                let kind = names.name(r.kind)?;
                let (pos_mm, yaw_mdeg) = walk(r.id, kind, r.pose.pos_mm, r.pose.yaw_mdeg)?;
                let next = ActorPose {
                    pos_mm,
                    vel_mm_s: [0, r.pose.vel_mm_s[1], 0],
                    yaw_mdeg,
                };
                Some((r.id, r.next_turn_ms, r.pose, next))
            })
            .collect();
        let mut ops = Vec::with_capacity(moves.len());
        for (id, next_turn_ms, was, pose) in moves {
            if next_turn_ms != u64::MAX {
                ops.push(ActorOp::SetNextTurn {
                    id,
                    next_turn_ms: u64::MAX,
                });
            }
            if was != pose {
                ops.push(ActorOp::SetPose { id, pose });
            }
        }
        if !ops.is_empty() {
            self.run_actor_ops(ops);
        }
    }

    /// 移除个体（卸载/普通销毁，不记入近期击杀）。
    pub(in crate::authority) fn despawn(&mut self, id: u64) {
        self.hurt_seqs.remove(&id);
        self.down_actors.remove(&id);
        self.cadence.remove(id);
        self.ecology.remove(id);
        self.run_actor_op(ActorOp::Despawn { id });
    }

    /// 击杀并移除个体，写入近期击杀表以区分死亡与卸载。
    pub(in crate::authority) fn kill(&mut self, id: u64) {
        if let Some(rec) = self.actors.book().get(id) {
            self.deaths.record(id, super::wire::chunk(rec.pose.pos_mm));
        }
        self.despawn(id);
    }

    /// 在 `pos_mm` 生成一个常驻个体并发布给分区流，成功返回编号。
    #[cfg_attr(not(feature = "husbandry"), allow(dead_code))]
    pub(in crate::authority) fn spawn_kind(
        &mut self,
        kind: &str,
        pos_mm: [Coord; 3],
    ) -> Option<u64> {
        let id = self.summon(kind, pos_mm, Some(Residency::Persistent))?;
        self.run_actor_op(ActorOp::SetNextTurn {
            id,
            next_turn_ms: u64::MAX,
        });
        Some(id)
    }

    /// 生成一个个体；`residency` 不给就按种类的规定。种类没登记返回 `None`。
    pub(in crate::authority) fn summon(
        &mut self,
        kind: &str,
        pos_mm: [Coord; 3],
        residency: Option<Residency>,
    ) -> Option<u64> {
        let kind = kind.to_owned();
        let op = match residency {
            Some(residency) => ActorOp::SpawnWith {
                kind,
                pos_mm,
                residency,
            },
            None => ActorOp::Spawn { kind, pos_mm },
        };
        let now = self.actors.clock_ms();
        let id = self.run_actor_op(op).into_iter().find_map(|d| match d {
            ActorDelta::Spawned(rec) => Some(rec.id),
            _ => None,
        })?;
        self.cadence.record(id, now);
        Some(id)
    }
}
