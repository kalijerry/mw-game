//! 所有载具和它们附近的地形。
use crate::cell::{Cell, Cell3};
use crate::craft::{Craft, CraftId, Status};
use crate::damage::Strain;
use crate::deck::{DeckContactReport, RingDeck};
use crate::drive::Controls;
use crate::grid::Grid;
use crate::hydro::HydroStatus;
use crate::lightweight::draw_factor;
use crate::memory::Memory;
use crate::sampling::CraftMotion;
use crate::terrain::{chunk_of, Terrain};
use crate::tune::Tune;
use crate::wheel::Wheel;
use mw_motion::{Pose, Quat};
use mw_physics::{DimensionId, MediumField, UniformGravity};
use rapier3d::prelude as rp;
use rapier3d::prelude::{ColliderHandle, Vector};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
mod hydro_status;
pub(crate) use hydro_status::cover;
pub(crate) use hydro_status::vector;
use hydro_status::wide;

/// 一步里发生的、宿主要处理的事。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// 载具的一格掉下来了，已从格子里拿掉：撞碎的，或断开后没有实心方块可依附的车轮、螺旋桨。
    CellBroken {
        /// 哪辆。
        craft: CraftId,
        /// 哪一格。
        cell: Cell3,
        /// 碎的是什么，用来决定掉落。
        was: Cell,
        /// 碎的地方，外面的坐标。
        at: [f32; 3],
    },
    /// 地形的一格该碎了。宿主改完地形后调用 [`World::ground_changed`]。
    GroundBroken(Cell3),
    /// 载具断开，断下来的部分成了新的一辆，格子坐标不变。
    Split {
        /// 原来那辆。
        from: CraftId,
        /// 断下来的。
        into: CraftId,
    },
    /// 一格也不剩，或掉到 [`Tune::floor`] 以下，已移除。
    Gone(CraftId),
}

/// 一个物理世界。
pub struct World {
    /// 物理参数，可随时改。
    pub tune: Tune,
    pub(crate) dt: f32,
    pub(crate) now: u64,
    pub(crate) next: u32,
    pub(crate) crafts: BTreeMap<CraftId, Craft>,
    /// 只按句柄查，不遍历它来决定次序。
    pub(crate) owners: HashMap<ColliderHandle, CraftId>,
    /// 显式注入的统一重力场；`None` 时按 `tune.gravity` 沿 `-Y` 回退。
    pub(crate) gravity_field: Option<UniformGravity>,
    /// 显式注入的统一介质场（大气密度、静压与温度）；`None` 时按 `tune.air`/`tune.water` 回退。
    pub(crate) medium_field: Option<Arc<dyn MediumField + Send + Sync>>,
    /// 当前物理世界所属维度标识，透传给 `GravityField` / `MediumField`。
    pub(crate) dimension: DimensionId,
    /// 当前物理步对应的游戏时刻（整数毫秒）。
    pub(crate) time_ms: u64,
    /// 各载具由实际物理步得到的运动采样（不含渲染插值）。
    pub(crate) motion: BTreeMap<CraftId, CraftMotion>,
    /// 本步参与内壁接触求解的旋转大环列表。
    pub(crate) ring_decks: Vec<RingDeck>,
    /// 最近一步的旋转内壁接触快照。
    pub(crate) deck_contacts: Vec<DeckContactReport>,
    pub(crate) terrain: Terrain,
    pub(crate) strain: Strain,
    pub(crate) pipeline: rp::PhysicsPipeline,
    pub(crate) islands: rp::IslandManager,
    pub(crate) broad: rp::DefaultBroadPhase,
    pub(crate) narrow: rp::NarrowPhase,
    pub(crate) bodies: rp::RigidBodySet,
    pub(crate) colliders: rp::ColliderSet,
    pub(crate) joints: rp::ImpulseJointSet,
    pub(crate) multi: rp::MultibodyJointSet,
    pub(crate) soft: rp::SoftBodySet,
    pub(crate) ccd: rp::CCDSolver,
}

impl World {
    /// 新世界。`dt` 是固定步长，建议 `1/120` 秒（与 [`mw_physics::FIXED_DT`] 对齐）。
    #[must_use]
    pub fn new(dt: f32, tune: Tune) -> Self {
        Self {
            tune,
            dt,
            now: 0,
            next: 1,
            crafts: BTreeMap::new(),
            owners: HashMap::new(),
            gravity_field: None,
            medium_field: None,
            dimension: DimensionId("mw-vehicle".to_owned()),
            time_ms: 0,
            motion: BTreeMap::new(),
            ring_decks: Vec::new(),
            deck_contacts: Vec::new(),
            terrain: Terrain::default(),
            strain: Strain::new(),
            pipeline: rp::PhysicsPipeline::new(),
            islands: rp::IslandManager::new(),
            broad: rp::DefaultBroadPhase::new(),
            narrow: rp::NarrowPhase::new(),
            bodies: rp::RigidBodySet::new(),
            colliders: rp::ColliderSet::new(),
            joints: rp::ImpulseJointSet::new(),
            multi: rp::MultibodyJointSet::new(),
            soft: rp::SoftBodySet::new(),
            ccd: rp::CCDSolver::new(),
        }
    }

    /// 只读取当前驾驶输入，避免为查询操作杆而复制整船的舱室、泵和车轮状态。
    #[must_use]
    pub fn controls(&self, id: CraftId) -> Option<Controls> {
        self.crafts.get(&id).map(|c| c.controls)
    }

    /// 驾驶输入。一直有效，直到下次设置。
    pub fn control(&mut self, id: CraftId, controls: Controls) {
        let Some(c) = self.crafts.get_mut(&id) else {
            return;
        };
        let new = controls.clean();
        if new != c.controls {
            c.controls = new;
            self.bodies[c.body].wake_up(true);
        }
    }

    /// 电动机在哪几格，此刻各要出几成力（0 到 1）。停稳休眠的不用电。
    #[must_use]
    pub fn motors(&self, id: CraftId) -> (&[Cell3], f32) {
        let Some(c) = self.crafts.get(&id) else {
            return (&[], 0.0);
        };
        let rests = self.bodies[c.body].is_sleeping() && c.controls.idle();
        let effort = if rests {
            0.0
        } else {
            c.works.effort(&c.controls) * draw_factor(c.mass, c.works.saved)
        };
        (c.works.motors(), effort)
    }

    /// 电动机分到的电，折合几台供足。一直有效，直到下次设置。
    pub fn energize(&mut self, id: CraftId, current: f32) {
        if let Some(c) = self.crafts.get_mut(&id) {
            c.current = if current.is_finite() { current } else { 0.0 };
        }
    }

    /// 电动机此刻分到的电，折合几台供足。
    #[must_use]
    pub fn current(&self, id: CraftId) -> f32 {
        self.crafts.get(&id).map_or(0.0, |c| c.current)
    }

    /// 存档时除了格子和姿态还要存的东西。
    #[must_use]
    pub fn memory(&self, id: CraftId) -> Option<Memory> {
        self.crafts.get(&id).map(Craft::memory)
    }

    /// 读档：把 [`World::memory`] 存下的东西放回去。格子要和存的时候一样。
    pub fn recall(&mut self, id: CraftId, memory: &Memory) {
        if let Some(c) = self.crafts.get_mut(&id) {
            let old_com = self.bodies[c.body].center_of_mass();
            c.recall(memory);
            if let Some(props) = c.mass_properties() {
                let body = &mut self.bodies[c.body];
                body.set_additional_mass_properties(props, false);
                body.recompute_mass_properties_from_colliders(&self.colliders);
                let new_com = body.center_of_mass();
                let v = body.linvel() + body.angvel().cross(new_com - old_com);
                body.set_linvel(v.clamp_length_max(self.tune.top_speed), false);
            }
        }
    }

    /// 所有载具的编号，从小到大。
    pub fn ids(&self) -> impl Iterator<Item = CraftId> + '_ {
        self.crafts.keys().copied()
    }

    /// 载具的格子。
    #[must_use]
    pub fn grid(&self, id: CraftId) -> Option<&Grid> {
        self.crafts.get(&id).map(|c| &c.grid)
    }

    /// 车轮，画面用。
    #[must_use]
    pub fn wheels(&self, id: CraftId) -> &[Wheel] {
        self.crafts.get(&id).map_or(&[], |c| &c.wheels)
    }

    /// 仪表盘。
    #[must_use]
    pub fn status(&self, id: CraftId) -> Option<Status> {
        let c = self.crafts.get(&id)?;
        let body = &self.bodies[c.body];
        let com = wide(body.center_of_mass());
        let g = self.effective_tune(com);
        let med = self.medium_sample(com, self.time_ms);
        Some(c.status(body, &g, &med))
    }
}
