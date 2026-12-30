//! 载具各向异性方向装甲集成入口：稀疏挂载、炮击偏心冲量路由、气动劣化、座圈卡滞与维修桥接。
//!
//! - 未调用 [`World::attach_armor`] 的载具保持 `armor: None`，维持零内存与零求解开销；
//! - 炮击冲量经 `apply_impulse_at_point` 按 `at_local` 施加至刚体，保留真实偏心力矩；
//! - 断缝联动 [`crate::flood`] 破口进水与内部隔舱合并，屈曲/凹陷/断缝联动 [`crate::aero`]；
//! - 超阈值局部凹陷由 [`crate::armor_collider`] 按滞回阈值触发碰撞体更新。
use crate::armor_bridge::apply_armor_breaches;
use crate::armor_carry::carry_state;
use crate::armor_collider::{clearance_offset, ArmorColliderState};
use crate::armor_detach::{apply_detached_fragments, refresh_neighbor_normals};
pub use crate::armor_query::{AeroCellDegrade, TurretRingDrag};
use crate::cell::Cell3;
use crate::craft::CraftId;
use crate::hydro_geom::build_hydro_cells;
use crate::world::{Event, World};
use mw_armor::ballistics::resolve_ballistic_hit;
use mw_armor::config::{ArmorBudgetConfig, ArmorTuning};
use mw_armor::repair::{repair_hammer_dent, repair_seam_weld};
use mw_armor::shell::ShellImpact;
use mw_armor::solver::{ArmorSolver, StepContext};
use mw_armor::state::ArmorState;
use mw_armor::topology::{compile_topology, ArmorTopology};
use mw_armor::types::{ArmorError, ArmorEvent, CellInput, SeamId};
use rapier3d::prelude::Vector;

/// 单次炮击结算汇总报告。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArmorImpactReport {
    /// 引发的载具级事件（如 `Event::Split` / `Event::CellBroken` / `Event::Gone`）。
    pub events: Vec<Event>,
    /// 装甲求解器产出的细粒度确定性事件。
    pub armor_events: Vec<ArmorEvent>,
    /// 本次结算是否触发了超阈值碰撞体更新。
    pub collider_rebuilt: bool,
    /// 是否因休眠态且无命中而跳过求解。
    pub skipped_dormant: bool,
}

/// 挂接在单辆 `Craft` 上的稀疏各向异性装甲状态与只读拓扑。
#[derive(Clone, Debug)]
pub(crate) struct CraftArmor {
    pub inputs: Vec<CellInput>,
    pub topology: ArmorTopology,
    pub state: ArmorState,
    pub budget: ArmorBudgetConfig,
    pub tuning: ArmorTuning,
    pub root_cell: Cell3,
    pub collider_state: ArmorColliderState,
    pub last_severed_count: usize,
}

/// 返回按 S08 4096 格齐射基准标定的建议预算档位。
#[must_use]
pub fn calibrated_armor_budget() -> ArmorBudgetConfig {
    ArmorBudgetConfig {
        max_propagation_hops: 4,
        max_visited_edges: 32,
        max_seams_severed_per_step: 8,
        max_fragment_bodies: 16,
        lod_full_distance: 64.0,
        lod_coarse_distance: 160.0,
        ..ArmorBudgetConfig::default()
    }
}

impl World {
    /// 为指定载具编译并挂接稀疏各向异性装甲拓扑。
    ///
    /// # Errors
    ///
    /// 载具不存在时返回 `ArmorError::InvalidInput`；拓扑或参数校验失败时透传 `ArmorError`。
    pub fn attach_armor(
        &mut self,
        id: CraftId,
        inputs: &[CellInput],
        root_cell: Cell3,
        budget: ArmorBudgetConfig,
        tuning: ArmorTuning,
    ) -> Result<(), ArmorError> {
        tuning.validate()?;
        let topology = compile_topology(inputs, &budget)?;
        let Some(craft) = self.crafts.get_mut(&id) else {
            return Err(ArmorError::InvalidInput(format!("不存在载具 {id:?}")));
        };
        // 已经挂着装甲的（改过格子重新编译）把损伤带过去。
        let state = craft.armor.as_ref().map_or_else(ArmorState::new, |old| {
            carry_state(&old.topology, &old.state, &topology)
        });
        let severed = state.severed_seam_count();
        craft.armor = Some(CraftArmor {
            inputs: inputs.to_vec(),
            topology,
            state,
            budget,
            tuning,
            root_cell,
            collider_state: ArmorColliderState::default(),
            last_severed_count: severed,
        });
        if severed > 0 {
            craft.refresh(&self.tune);
        }
        Ok(())
    }

    /// 只读访问载具稀疏装甲损伤状态。
    #[must_use]
    pub fn armor_state(&self, id: CraftId) -> Option<&ArmorState> {
        self.crafts.get(&id)?.armor.as_ref().map(|a| &a.state)
    }

    /// 只读访问载具已编译装甲拓扑。
    #[must_use]
    pub fn armor_topology(&self, id: CraftId) -> Option<&ArmorTopology> {
        self.crafts.get(&id)?.armor.as_ref().map(|a| &a.topology)
    }

    /// 返回载具因超阈值凹陷触发的碰撞体累计重建次数。
    #[must_use]
    pub fn armor_collider_rebuilds(&self, id: CraftId) -> u64 {
        self.crafts
            .get(&id)
            .and_then(|c| c.armor.as_ref())
            .map_or(0, |a| a.collider_state.rebuild_count())
    }

    /// 查询单格的有符号塑性凹陷净空偏移（负值向内退让，正值向外鼓包）。
    #[must_use]
    pub fn armor_clearance_offset(&self, id: CraftId, cell: Cell3) -> Option<f32> {
        let a = self.crafts.get(&id)?.armor.as_ref()?;
        Some(clearance_offset(cell, &a.state, &a.tuning))
    }

    /// 查询指定炮塔座圈格周边邻格凹陷导致的附加摩擦阻尼与卡滞状态。
    #[must_use]
    pub fn turret_ring_drag(
        &self,
        id: CraftId,
        ring_cell: Cell3,
        radius: i32,
    ) -> Option<TurretRingDrag> {
        let a = self.crafts.get(&id)?.armor.as_ref()?;
        Some(a.turret_ring_drag(ring_cell, radius))
    }

    /// 向指定载具路由一批局部炮击命中，施加偏心冲量并同步碰撞体、破口与拆分。
    pub fn apply_shell_impacts(&mut self, id: CraftId, hits: &[ShellImpact]) -> ArmorImpactReport {
        self.run_armor_step(id, hits)
    }

    /// 对指定凹陷格执行战地敲击整形，并同步刷新面内邻格偏移法线与碰撞体快照。
    pub fn repair_armor_dent(&mut self, id: CraftId, cell: Cell3) -> Option<ArmorEvent> {
        let (ev, rebuilt) = {
            let craft = self.crafts.get_mut(&id)?;
            let armor = craft.armor.as_mut()?;
            let ev = repair_hammer_dent(cell, &mut armor.state, &armor.tuning)?;
            refresh_neighbor_normals(cell, &armor.topology, &mut armor.state, &armor.tuning);
            armor.state.advance_rev();
            let rebuilt =
                armor
                    .collider_state
                    .sync_if_needed(&armor.state, &armor.topology, &armor.tuning);
            (ev, rebuilt)
        };
        if rebuilt {
            self.attach(id);
        }
        Some(ev)
    }

    /// 对指定接缝执行战地焊接止裂，并重新同步舱室破口以中止已修复接缝继续渗水。
    pub fn repair_armor_weld(&mut self, id: CraftId, seam: SeamId) -> Option<ArmorEvent> {
        let craft = self.crafts.get_mut(&id)?;
        let ev = {
            let armor = craft.armor.as_mut()?;
            let base_eta = armor.topology.seam(seam)?.efficiency;
            let ev = repair_seam_weld(seam, base_eta, &mut armor.state, &armor.tuning);
            armor.state.advance_rev();
            armor.last_severed_count = armor.state.severed_seam_count();
            ev
        };
        craft.refresh(&self.tune);
        Some(ev)
    }

    /// 在固定物理步内仅对拥有活跃待撕裂队列（或需回收休眠）的载具推进装甲求解。
    pub(crate) fn step_armor(&mut self, ids: &[CraftId], events: &mut Vec<Event>) {
        for &id in ids {
            let needs_step = self
                .crafts
                .get(&id)
                .and_then(|c| c.armor.as_ref())
                .is_some_and(|a| {
                    a.state.is_active()
                        && (!a.state.pending_unzip().is_empty() || a.state.is_clean())
                });
            if needs_step {
                let rep = self.run_armor_step(id, &[]);
                events.extend(rep.events);
            }
        }
    }

    fn run_armor_step(&mut self, id: CraftId, hits: &[ShellImpact]) -> ArmorImpactReport {
        let dt = self.dt;
        let Some((report, impulses, rebuilt, frags)) = (|| {
            let craft = self.crafts.get_mut(&id)?;
            let com: [f32; 3] = craft.center.into();
            let armor = craft.armor.as_mut()?;
            let mut impulses = Vec::new();
            for imp in hits {
                if let Some(hit) =
                    resolve_ballistic_hit(imp, com, &armor.topology, &armor.state, &armor.tuning)
                {
                    for l in hit.loads {
                        impulses.push((l.at_local, l.impulse_local));
                    }
                }
            }
            let ctx = StepContext {
                dt,
                root_cell: armor.root_cell,
                center_of_mass: com,
            };
            let step = ArmorSolver::step(
                ctx,
                &mut armor.state,
                &armor.topology,
                hits,
                &armor.budget,
                &armor.tuning,
            );
            let rebuilt =
                armor
                    .collider_state
                    .sync_if_needed(&armor.state, &armor.topology, &armor.tuning);
            let sev_now = armor.state.severed_seam_count();
            let need_breach = sev_now != armor.last_severed_count;
            armor.last_severed_count = sev_now;
            if need_breach && apply_armor_breaches(&mut craft.holds, &armor.topology, &armor.state)
            {
                craft.hydro_cells = build_hydro_cells(&craft.grid, &craft.holds);
            }
            Some((step, impulses, rebuilt, need_breach))
        })() else {
            return ArmorImpactReport::default();
        };

        if let Some(craft) = self.crafts.get(&id) {
            let body = &mut self.bodies[craft.body];
            let (pos, rot) = (body.translation(), *body.rotation());
            for (at_local, impulse_local) in impulses {
                let wp = pos + rot * Vector::new(at_local[0], at_local[1], at_local[2]);
                let wj = rot * Vector::new(impulse_local[0], impulse_local[1], impulse_local[2]);
                body.apply_impulse_at_point(wj, wp, true);
            }
        }
        if rebuilt {
            self.attach(id);
        }
        let mut events = Vec::new();
        if !report.detached_fragments.is_empty() {
            apply_detached_fragments(self, id, report.detached_fragments, &mut events);
        } else if frags {
            if let Some(craft) = self.crafts.get(&id) {
                self.bodies[craft.body].wake_up(true);
            }
        }
        ArmorImpactReport {
            events,
            armor_events: report.events,
            collider_rebuilt: rebuilt,
            skipped_dormant: report.skipped_dormant,
        }
    }
}
