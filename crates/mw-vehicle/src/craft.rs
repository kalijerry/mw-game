//! 一辆载具：格子、求解器里的刚体，以及从格子算出来的缓存。
use crate::armor::CraftArmor;
use crate::armor_bridge::apply_armor_breaches;
use crate::armor_collider::build_armor_colliders;
use crate::cell::Cell3;
use crate::centers::{ForceLedger, PhysicalCenters, VehicleTelemetry};
use crate::dense::Dense;
use crate::drive::{Controls, Works};
use crate::flood::{build_holds, Hold};
use crate::grid::{mid, Grid};
use crate::hydro::{HydroCells, HydroStatus, Skin};
use crate::hydro_geom::build_hydro_cells_in;
use crate::mass_cache::CargoMassDelta;
use crate::propulsion::gas_lift_per_cell;
use crate::seal::rooms_in;
use crate::skin::{faces, point};
use crate::terrain::SIDE;
use crate::tune::Tune;
use crate::wheel::{self, Press, Wheel};
use mw_physics::MediumSample;
use rapier3d::math::Matrix;
use rapier3d::prelude::{Collider, MassProperties, RigidBody, RigidBodyHandle, Vector};
use std::collections::{BTreeMap, BTreeSet};

/// 载具编号。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CraftId(pub u32);

/// 仪表盘和调试要看的数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Status {
    /// 总质量。
    pub mass: f32,
    /// 质心，格子坐标。
    pub center: [f32; 3],
    /// 气室温度，0 到 1。
    pub heat: f32,
    /// 气室满温升力除以自重。大于 1 才飞得起来。
    pub buoyant: f32,
    /// 船舱进水的平均程度，0 到 1。
    pub flood: f32,
    /// 抬头起飞至少要多快；没有机翼的没有。
    pub takeoff: Option<f32>,
    /// 停稳休眠了。休眠的载具几乎不花计算。
    pub asleep: bool,
    /// 五大物理中心（载具局部坐标）。
    pub centers: PhysicalCenters,
    /// 载具综合遥测快照。
    pub telemetry: VehicleTelemetry,
}

pub(crate) struct Craft {
    pub grid: Grid,
    pub body: RigidBodyHandle,
    pub controls: Controls,
    pub wheels: Vec<Wheel>,
    pub works: Works,
    pub ballast: crate::drive::ballast::Ballast,
    /// 电动机一共分到几台的电。
    pub current: f32,
    pub faces: Skin,
    pub wave_faces: Skin,
    pub hydro_cells: HydroCells,
    pub holds: Vec<Hold>,
    pub flood_deltas: Vec<CargoMassDelta>,
    pub flood_mass: f32,
    pub hydro_status: HydroStatus,
    pub last_ledger: ForceLedger,
    pub mass: f32,
    pub center: Vector,
    /// 格子的包围盒，每步要用，重算缓存时记下。
    pub bounds: Option<(Cell3, Cell3)>,
    pub heat: f32,
    /// 质心到最远格角的距离，用来决定装入多大范围的地形。
    pub reach: f32,
    /// 按 16 格切开的各段：中心和半边长。细长的载具不用整个球那么大的地形。
    pub pieces: Vec<(Vector, Vector)>,
    /// 登记在用的地形块，以及其中还没装的。
    pub chunks: BTreeSet<Cell3>,
    pub todo: Vec<Cell3>,
    /// 再走多远要重新算用哪些地形块。
    pub slack: f32,
    /// 车轮压在别的载具上的力，那辆醒着时要一直给它。
    pub presses: Vec<Press>,
    /// 是否为无核心下落体：锁住转动，不自碎也不撞碎地形。
    pub loose: bool,
    /// 可选稀疏各向异性装甲状态与拓扑（未挂接时为 `None`，零额外开销）。
    pub armor: Option<CraftArmor>,
    /// 上次重算时铺开的格子，下次比出改了哪些。
    dense: Option<Dense>,
    /// 改过、碰撞外形还没跟上的格子。
    pub reshaped: Vec<Cell3>,
}

impl Craft {
    pub fn new(grid: Grid, body: RigidBodyHandle, tune: &Tune, loose: bool) -> Self {
        let mut c = Self {
            grid,
            body,
            controls: Controls::default(),
            wheels: Vec::new(),
            works: Works::default(),
            ballast: Default::default(),
            current: 0.0,
            faces: Skin::default(),
            wave_faces: Skin::default(),
            hydro_cells: HydroCells::default(),
            holds: Vec::new(),
            flood_deltas: Vec::new(),
            flood_mass: 0.0,
            hydro_status: HydroStatus::default(),
            last_ledger: ForceLedger::default(),
            mass: 0.0,
            center: Vector::ZERO,
            bounds: None,
            heat: 0.0,
            reach: 1.0,
            pieces: Vec::new(),
            chunks: BTreeSet::new(),
            todo: Vec::new(),
            slack: 0.0,
            presses: Vec::new(),
            loose,
            armor: None,
            dense: None,
            reshaped: Vec::new(),
        };
        c.refresh(tune);
        c
    }

    /// 格子变了之后重算缓存。舱室的进水程度按边沿对上号的保留。
    pub fn refresh(&mut self, tune: &Tune) {
        self.refresh_edit(tune, None);
    }

    pub fn refresh_edit(&mut self, tune: &Tune, single: Option<Cell3>) {
        let Some(m) = self.grid.mass() else { return };
        self.mass = m.mass;
        self.center = point(m.center);
        self.works = Works::read(&self.grid, self.center, &mut self.ballast);
        self.wheels = wheel::read(&self.grid, &self.wheels, tune.travel);
        let Some((dense, changed)) = Dense::refresh(&mut self.dense, &self.grid, single) else {
            return;
        };
        let rooms = rooms_in(&dense);
        self.faces = Skin::new(faces(&self.grid, &dense, &rooms));
        let old = std::mem::take(&mut self.holds);
        self.holds = build_holds(rooms, &dense, old, changed.as_deref());
        self.reshaped.extend(changed.into_iter().flatten());
        if let Some(a) = &self.armor {
            apply_armor_breaches(&mut self.holds, &a.topology, &a.state);
        }
        self.hydro_cells = build_hydro_cells_in(&self.grid, &dense, &self.holds);
        self.ballast.refresh_hatches(&self.grid, &self.holds);
        self.bounds = Some(dense.bounds());
        self.dense = Some(dense);
        self.sync_flood_cache();
        if let Some((lo, hi)) = self.bounds {
            let far = |i: usize| (hi[i] as f32 + 1.0 - m.center[i]).max(m.center[i] - lo[i] as f32);
            self.reach = Vector::new(far(0), far(1), far(2)).length();
        }
        let mut boxes: BTreeMap<Cell3, (Cell3, Cell3)> = BTreeMap::new();
        let grow = |(lo, hi): &mut (Cell3, Cell3), c: Cell3| {
            for i in 0..3 {
                lo[i] = lo[i].min(c[i]);
                hi[i] = hi[i].max(c[i]);
            }
        };
        // 按坐标顺序遍历时同一段的格子多半连着来，攒完一串再查一次表。
        let mut run: Option<(Cell3, (Cell3, Cell3))> = None;
        for (c, _) in self.grid.iter() {
            let key = c.map(|v| v.div_euclid(SIDE));
            match &mut run {
                Some((k, b)) if *k == key => grow(b, c),
                _ => {
                    if let Some((k, b)) = run.replace((key, (c, c))) {
                        let into = boxes.entry(k).or_insert(b);
                        grow(into, b.0);
                        grow(into, b.1);
                    }
                }
            }
        }
        if let Some((k, b)) = run {
            let into = boxes.entry(k).or_insert(b);
            grow(into, b.0);
            grow(into, b.1);
        }
        self.pieces = boxes
            .into_values()
            .map(|(lo, hi)| {
                let (a, b) = (point(mid(lo)), point(mid(hi)));
                ((a + b) * 0.5, (b - a) * 0.5 + Vector::splat(0.5))
            })
            .collect();
        self.slack = 0.0;
    }

    pub(crate) fn sync_flood_cache(&mut self) {
        self.flood_deltas = self
            .holds
            .iter()
            .filter(|h| !h.gas && h.flood > 1e-6)
            .map(|h| CargoMassDelta {
                cell: [0, 0, 0],
                mass: h.flood * h.volume(),
                local_offset: (h.flood_center - Vector::splat(0.5)).into(),
            })
            .collect();
        self.flood_mass = self.flood_deltas.iter().map(|d| d.mass).sum();
        if let Some(mp) = self.mass_properties() {
            self.mass = mp.mass();
            self.center = mp.local_com;
        }
    }

    /// 将本步进水质量增量叠加到 `MassCache` 与刚体惯量属性（仅在明显变化时重建）。
    pub fn apply_flood_mass(
        &mut self,
        deltas: Vec<CargoMassDelta>,
        flood_mass: f32,
        body: &mut RigidBody,
        colliders: &rapier3d::prelude::ColliderSet,
    ) -> bool {
        let changed = (flood_mass - self.flood_mass).abs() > 1e-4
            || deltas.len() != self.flood_deltas.len()
            || deltas.iter().zip(&self.flood_deltas).any(|(a, b)| {
                (a.mass - b.mass).abs() > 1e-4
                    || (0..3).any(|i| (a.local_offset[i] - b.local_offset[i]).abs() > 1e-3)
            });
        if !changed && !self.ballast.changed {
            return false;
        }
        self.flood_deltas = deltas;
        self.flood_mass = flood_mass;
        if let Some(m) = self.mass_properties() {
            self.mass = m.mass();
            self.center = m.local_com;
            body.set_additional_mass_properties(m, false);
            body.recompute_mass_properties_from_colliders(colliders);
        }
        true
    }

    pub fn mass_properties(&self) -> Option<MassProperties> {
        let m = if self.flood_deltas.is_empty() {
            self.grid.mass()?
        } else {
            let mut combined = self.grid.mass_cache().clone();
            if combined.needs_rebuild() {
                combined.rebuild(self.grid.cells_map(), self.grid.cargo());
            }
            for d in &self.flood_deltas {
                combined.apply_cargo(None, Some(d));
            }
            combined.snapshot()?
        };
        let m = self.ballast.combine(m);
        let [xx, yy, zz, xy, xz, yz] = m.inertia;
        let t = Matrix::from_cols(
            Vector::new(xx, xy, xz),
            Vector::new(xy, yy, yz),
            Vector::new(xz, yz, zz),
        );
        Some(MassProperties::with_inertia_matrix(
            point(m.center),
            m.mass,
            t,
        ))
    }

    /// 碰撞外形。质量由刚体单独给，外形自己不带重量。
    ///
    /// 装配体与无核心下落体统一使用精确 `1.0` 格边长体素外形，并开启
    /// [`ActiveHooks::MODIFY_SOLVER_CONTACTS`] 由 [`crate::grazing::GrazingContactHook`]
    /// 过滤棱边幽灵推测接触，避免几何缩水造成落地沉陷或叠放穿插。
    pub fn colliders(&self) -> Vec<Collider> {
        build_armor_colliders(&self.grid, self.armor.as_ref())
    }

    pub fn full_lift(&self, med: &MediumSample, tune: &Tune) -> f32 {
        let cells: usize = self
            .holds
            .iter()
            .filter(|h| h.gas)
            .map(|h| h.cells.len())
            .sum();
        cells as f32 * gas_lift_per_cell(med, tune.gravity, 1.0)
    }

    pub fn status(&self, body: &RigidBody, tune: &Tune, med: &MediumSample) -> Status {
        let (p, v, r) = (body.center_of_mass(), body.linvel(), *body.rotation());
        crate::telemetry::assemble_status(self, body.is_sleeping(), p, v, r, tune, med)
    }
}
