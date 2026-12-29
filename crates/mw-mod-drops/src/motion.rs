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

fn merge_overrides(
    mut base: Vec<mw_drops::MaterialPairOverride>,
    extra: Vec<mw_drops::MaterialPairOverride>,
) -> Vec<mw_drops::MaterialPairOverride> {
    if extra.is_empty() {
        return base;
    }
    for entry in extra {
        if let Some(slot) = base.iter_mut().find(|b| {
            (b.pair.0 == entry.pair.0 && b.pair.1 == entry.pair.1)
                || (b.pair.0 == entry.pair.1 && b.pair.1 == entry.pair.0)
        }) {
            *slot = entry;
        } else {
            base.push(entry);
        }
    }
    base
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
        if steps == 0 {
            return;
        }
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
        let mut env = match self.space_resolver.as_ref().and_then(|r| r.world_gravity()) {
            Some(g) => DropEnv {
                frame: mw_drops::FrameSample::stationary(0, g),
                ..base_env
            },
            None => base_env,
        };
        env.overrides = merge_overrides(env.overrides, overworld_field.material_overrides());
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
            loc.space.is_none() && loc.frame == mw_drops::DEFAULT_FRAME && loc.dim == outer_dim
        };
        self.drops.clear_step_pulses();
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
                    if let Some((field, mut senv)) = self
                        .space_resolver
                        .as_ref()
                        .and_then(|r| r.resolve(loc, step_ms))
                    {
                        senv.overrides =
                            merge_overrides(senv.overrides, field.material_overrides());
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
        for ev in self.drops.drain_merged() {
            self.events.push_merged(to_ms, ev);
        }
    }
}

#[cfg(test)]
mod tests;
