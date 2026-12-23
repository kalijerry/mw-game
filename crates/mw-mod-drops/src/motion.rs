//! 掉落物模拟距离门控与 120 Hz 运动推进：分离自 `system.rs` 以控制单文件规模。
use mw_runtime::Coord;

use crate::space::VoidAirField;
use crate::{DropEnv, DropLocation, DropsSystem};
use mw_drops::Field;
use std::collections::BTreeSet;
use std::sync::{Arc, RwLock};

#[derive(Clone, Debug, Default)]
struct SimGateState {
    chunks: Option<BTreeSet<[Coord; 3]>>,
    spaces: Option<BTreeSet<DropLocation>>,
}

/// 线程安全的掉落物有效模拟区块与附着空间集合；对应字段为 `None` 时不限制推进。
#[derive(Clone, Debug, Default)]
pub struct SimGate(Arc<RwLock<SimGateState>>);

impl SimGate {
    /// 创建一个默认不限制主世界区块与附着空间范围的模拟门控。
    pub fn new() -> Self {
        Self::default()
    }

    /// 更新当前允许推进物理积分与合并的主世界区块集合；`None` 表示不限制。
    ///
    /// 保留附着空间门控不变，以便只传区块集合的旧调用保持向后兼容。
    pub fn set_active(&self, active: Option<BTreeSet<[Coord; 3]>>) {
        if let Ok(mut guard) = self.0.write() {
            guard.chunks = active;
        }
    }

    /// 更新当前允许推进物理积分与合并的附着空间集合；`None` 表示不限制。
    pub fn set_active_spaces(&self, active: Option<BTreeSet<DropLocation>>) {
        if let Ok(mut guard) = self.0.write() {
            guard.spaces = active;
        }
    }

    /// 原子更新主世界区块与附着空间的有效模拟集合。
    pub fn set_active_all(
        &self,
        chunks: Option<BTreeSet<[Coord; 3]>>,
        spaces: Option<BTreeSet<DropLocation>>,
    ) {
        if let Ok(mut guard) = self.0.write() {
            guard.chunks = chunks;
            guard.spaces = spaces;
        }
    }

    /// 读取当前有效主世界模拟区块集合快照。
    pub fn snapshot(&self) -> Option<BTreeSet<[Coord; 3]>> {
        self.0.read().ok().and_then(|guard| guard.chunks.clone())
    }

    /// 读取当前有效附着空间模拟集合快照。
    pub fn active_spaces(&self) -> Option<BTreeSet<DropLocation>> {
        self.0.read().ok().and_then(|guard| guard.spaces.clone())
    }

    fn snapshot_all(&self) -> (Option<BTreeSet<[Coord; 3]>>, Option<BTreeSet<DropLocation>>) {
        self.0
            .read()
            .map(|guard| (guard.chunks.clone(), guard.spaces.clone()))
            .unwrap_or((None, None))
    }
}

struct FlatField {
    ground_y: Coord,
}

impl Field for FlatField {
    fn solid(&self, cell: [Coord; 3]) -> bool {
        cell[1] <= self.ground_y
    }

    fn wet(&self, _cell: [Coord; 3]) -> bool {
        false
    }

    fn flow(&self, _cell: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

impl DropsSystem {
    /// 绑定外部共享的模拟距离门控；未绑定时推进全部掉落物。
    pub(crate) fn set_sim_gate(&mut self, gate: SimGate) {
        self.sim_gate = Some(gate);
    }

    /// 物理步统一对齐决策 0011 有理 120 Hz（6 步 = 50 ms），与玩法包安装与否无关。
    /// 若绑定了 [`SimGate`]，范围外的主世界区块或未激活的附着空间保持可见、不老化、不积分且不合并。
    pub(crate) fn motion(&mut self, from_ms: u64, to_ms: u64) {
        if self.drops.is_empty() || to_ms <= from_ms {
            return;
        }
        let (active_chunks, active_spaces) = self
            .sim_gate
            .as_ref()
            .map_or((None, None), SimGate::snapshot_all);
        let frame = |ms| u128::from(ms) * 3 / 25;
        let (f0, f1) = (frame(from_ms), frame(to_ms));
        let steps = f1 - f0;
        let dt = 1.0 / 120.0;
        let flat = FlatField {
            ground_y: self.ground_y,
        };
        let overworld_field: &dyn Field = self.field.as_deref().unwrap_or(&flat);
        let (items, fallback) = (self.items.as_deref(), self.max_stack);
        let limit = |item: u32| match items {
            Some(r) if (item as usize) < r.len() => r.max_stack(mw_items::ItemId(item)),
            _ => fallback,
        };
        let base_env = DropEnv::overworld(self.drops.params.gravity, self.drops.params.terminal);
        let env = match self.space_resolver.as_ref().and_then(|r| r.world_gravity()) {
            Some(g) => DropEnv {
                frame: mw_drops::FrameSample::stationary(0, g),
                ..base_env
            },
            None => base_env,
        };
        let locs: BTreeSet<DropLocation> = self
            .drops
            .iter()
            .map(|d| self.drops.location_of(d.id))
            .collect();
        let zero_env = DropEnv::vacuum(mw_drops::FrameSample::stationary(0, [0.0; 3]));
        let void_air = VoidAirField;
        let chunk_active =
            |c: [Coord; 3]| active_chunks.as_ref().is_none_or(|set| set.contains(&c));
        let always_active = |_: [Coord; 3]| true;
        let outer_dim = self
            .outer_dim()
            .unwrap_or_else(|| mw_drops::DEFAULT_DIM.to_owned());
        let is_outer = |loc: &DropLocation| {
            loc.space.is_none()
                && loc.frame == mw_drops::DEFAULT_FRAME
                && (loc.dim == outer_dim || loc.dim == mw_drops::DEFAULT_DIM)
        };
        for step in 0..steps {
            let step_ms = ((f0 + step + 1) * 25).div_ceil(3) as u64;
            for loc in &locs {
                if is_outer(loc) {
                    self.drops.tick_in_chunks(
                        loc,
                        dt,
                        &env,
                        overworld_field,
                        &limit,
                        &chunk_active,
                    );
                } else {
                    // 附着空间坐标是舱内局部坐标，只能按活跃空间集合门控；
                    // 无附着空间的非默认维度/参考系仍使用外层世界区块坐标。
                    let filter: &dyn Fn([Coord; 3]) -> bool = if loc.space.is_some() {
                        if active_spaces.as_ref().is_some_and(|set| !set.contains(loc)) {
                            continue;
                        }
                        &always_active
                    } else {
                        &chunk_active
                    };
                    if let Some((field, senv)) = self
                        .space_resolver
                        .as_ref()
                        .and_then(|r| r.resolve(loc, step_ms))
                    {
                        self.drops
                            .tick_in_chunks(loc, dt, &senv, field.as_ref(), &limit, filter);
                    } else {
                        self.drops
                            .tick_in_chunks(loc, dt, &zero_env, &void_air, &limit, filter);
                    }
                }
            }
            if self.drops.is_empty() {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_sim_range_freezes_the_overworld_but_not_attached_spaces() {
        let gate = SimGate::default();
        gate.set_active(Some(BTreeSet::new()));
        let mut s = DropsSystem::empty();
        s.set_sim_gate(gate);
        let deck = DropLocation::in_space("base:overworld", 1);
        let outside = s
            .spawn_in(
                DropLocation::overworld(),
                [0.5, 5.0, 0.5],
                [0.0; 3],
                0,
                1,
                1.0,
            )
            .unwrap();
        let aboard = s
            .spawn_in(deck, [471.5, 5.0, 0.5], [0.0; 3], 0, 1, 1.0)
            .unwrap();
        s.motion(0, 2000);
        assert_eq!(s.drops.get(outside).unwrap().delay, 1.0);
        assert_eq!(s.drops.get(aboard).unwrap().delay, 0.0);
    }

    #[test]
    fn active_space_set_gates_attached_spaces_without_affecting_active_ones() {
        let active_deck = DropLocation::in_space("base:overworld", 1);
        let frozen_deck = DropLocation::in_space("base:overworld", 2);
        let gate = SimGate::new();
        gate.set_active_all(
            Some(BTreeSet::new()),
            Some(BTreeSet::from([active_deck.clone()])),
        );
        assert_eq!(
            gate.active_spaces(),
            Some(BTreeSet::from([active_deck.clone()]))
        );
        let mut s = DropsSystem::empty();
        s.set_sim_gate(gate.clone());
        let active_id = s
            .spawn_in(active_deck, [471.5, 5.0, 0.5], [0.0; 3], 0, 1, 1.0)
            .unwrap();
        let frozen_a = s
            .spawn_in(frozen_deck.clone(), [0.5, 5.0, 0.5], [0.0; 3], 0, 1, 1.0)
            .unwrap();
        let frozen_b = s
            .spawn_in(frozen_deck, [0.5, 5.0, 0.5], [0.0; 3], 0, 2, 1.0)
            .unwrap();
        s.motion(0, 2000);

        let a = s.drops.get(active_id).unwrap();
        assert_eq!(a.delay, 0.0);
        assert!(a.age > 0.0);
        let fa = s.drops.get(frozen_a).unwrap();
        let fb = s.drops.get(frozen_b).unwrap();
        assert_eq!(fa.delay, 1.0);
        assert_eq!(fa.age, 0.0);
        assert_eq!(fa.pos, [0.5, 5.0, 0.5]);
        assert_eq!(fa.count, 1);
        assert_eq!(fb.count, 2);

        // 放宽附着空间门控为 `None` 后，原冻结空间恢复推进与合并。
        gate.set_active_spaces(None);
        s.motion(2000, 4000);
        let resumed = s
            .drops
            .get(frozen_a)
            .or_else(|| s.drops.get(frozen_b))
            .unwrap();
        assert_eq!(resumed.delay, 0.0);
        assert!(resumed.age > 0.0);
    }

    #[test]
    fn non_default_outer_frame_uses_chunk_gate_not_space_gate() {
        let gate = SimGate::new();
        let other = DropLocation::with_frame("base:other", None, "base:world");
        gate.set_active_all(Some(BTreeSet::from([[0, 0, 0]])), Some(BTreeSet::new()));
        let mut s = DropsSystem::empty();
        s.set_sim_gate(gate);
        let near = s
            .spawn_in(other.clone(), [2.5, 5.0, 2.5], [0.0; 3], 0, 1, 1.0)
            .unwrap();
        let far = s
            .spawn_in(other, [64.5, 5.0, 2.5], [0.0; 3], 0, 1, 1.0)
            .unwrap();
        s.motion(0, 2000);
        assert_eq!(s.drops.get(near).unwrap().delay, 0.0);
        assert_eq!(s.drops.get(far).unwrap().delay, 1.0);
    }
}
