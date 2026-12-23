//! 仪表盘：坐着的这辆是哪一类，多快、离地多高，飞机该加速还是该抬头。
pub use super::catalog_view::*;
use super::Yard;
use crate::game::VoxelGame;
use mw_fleet::{Catalog, Docked, Gauge, Status, ENVELOPE, ROTOR, WHEEL, WING};
use mw_motion::Pose;
use mw_space_store::{SpaceKey, Spaces};
use mw_world::{coord, BlockAccess, BlockId, BlockPos, BlockRegistry, Coord};

/// 往下最多看多远找地面，格。
const DEEP: i32 = 128;
/// 离地不到这么高算还在地上，格。
const LOW: f32 = 1.0;
/// 隔多少帧重新看一次有哪些部件。
const AGAIN: u32 = 60;

/// 载具的种类，按装了什么部件分。同一套按键在各类上的作用不同。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Craft {
    /// 有轮子，跳跃键是刹车。
    Car,
    /// 什么都没有，在水上漂。
    #[default]
    Boat,
    /// 靠气囊或升力桨升降。
    Lifter,
    /// 有机翼。
    Plane,
}

/// 飞机还在地上时该做什么。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DashHint {
    /// 先加速，至少到每秒这么多格。
    Faster(f32),
    /// 够快了，抬头。
    PullUp,
}

/// 电动机缺电多久才提示，毫秒。刚按下油门时电还没分到，不算。
const WEAK_AFTER: u64 = 500;

/// 将非有限浮点安全归零，避免 NaN/Inf 流入 HUD 格式化。
#[inline]
pub(super) fn finite_or_zero(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

/// 载具权威遥测快照（纯标量/布尔，不泄漏底层物理类型给上层界面）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DashTelemetry {
    /// 指示空速（IAS，格/秒）。
    pub ias: f32,
    /// 真空速（TAS，格/秒）。
    pub tas: f32,
    /// 迎角（度）。
    pub aoa_deg: f32,
    /// 采样点空气密度（项目质量单位/格³）。
    pub rho_air: f32,
    /// 质心海拔高度（格）。
    pub altitude: f32,
    /// 纵向静稳定裕度 `z_CoL - z_CoM`（格；正值表示升力中心在质心后方）。
    pub static_margin: f32,
    /// 实时吃水深度（格）。
    pub draft: f32,
    /// 实时干舷高度（格；负值表示没顶）。
    pub freeboard: f32,
    /// 总排水体积（格³）。
    pub displacement: f32,
    /// 舱室进水比例（`0.0..=1.0`）。
    pub flood_pct: f32,
    /// 横向初稳心高 `GM_T`（格）。
    pub gm_transverse: f32,
    /// 纵向初稳心高 `GM_L`（格）。
    pub gm_longitudinal: f32,
    /// 失速预警。
    pub stall_warn: bool,
    /// 倾覆预警。
    pub capsize_warn: bool,
    /// 当前总质量（项目质量单位）。
    pub mass: f32,
    /// 气室温度（`0.0..=1.0`）。
    pub heat: f32,
    /// 气室满温浮重比（大于 1 可凭浮力升空）。
    pub buoyant: f32,
    /// 总升力大小（项目力单位）。
    pub total_lift: f32,
    /// 总阻力大小（项目力单位）。
    pub total_drag: f32,
    /// 总推力大小（项目力单位）。
    pub total_thrust: f32,
    /// 总浮力大小（项目力单位）。
    pub total_buoyancy: f32,
    /// 当前总重力（项目力单位）。
    pub weight: f32,
}

impl DashTelemetry {
    /// 从权威 [`Status`]（单机实时物理或联机服务端快照）构造轻量遥测结构。
    #[must_use]
    pub(super) fn from_status(s: &Status) -> Self {
        let t = &s.telemetry;
        Self {
            ias: finite_or_zero(t.ias),
            tas: finite_or_zero(t.tas),
            aoa_deg: finite_or_zero(t.aoa_deg),
            rho_air: finite_or_zero(t.rho_air),
            altitude: finite_or_zero(t.altitude),
            static_margin: finite_or_zero(t.static_margin),
            draft: finite_or_zero(t.draft),
            freeboard: finite_or_zero(t.freeboard),
            displacement: finite_or_zero(t.displacement),
            flood_pct: finite_or_zero(t.flood_pct).clamp(0.0, 1.0),
            gm_transverse: finite_or_zero(t.gm_transverse),
            gm_longitudinal: finite_or_zero(t.gm_longitudinal),
            stall_warn: t.stall_warn,
            capsize_warn: t.capsize_warn,
            mass: finite_or_zero(s.mass),
            heat: finite_or_zero(s.heat).clamp(0.0, 1.0),
            buoyant: finite_or_zero(s.buoyant),
            total_lift: finite_or_zero(t.total_lift),
            total_drag: finite_or_zero(t.total_drag),
            total_thrust: finite_or_zero(t.total_thrust),
            total_buoyancy: finite_or_zero(t.total_buoyancy),
            weight: finite_or_zero(t.weight),
        }
    }
}

/// 坐着时屏幕上显示的数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dash {
    /// 哪一类。
    pub craft: Craft,
    /// 每秒多少格。
    pub speed: f32,
    /// 最低处离地面或水面多少格；下面太深时没有。
    pub height: Option<f32>,
    /// 起飞前的提示，只有飞机有。
    pub hint: Option<DashHint>,
    /// 对接上了没有，电够不够。`power` 只在缺电有一会儿时才有。
    pub gauge: Gauge,
    /// 权威物理遥测快照（单机来自本地物理，联机来自服务端下发帧）。
    pub telemetry: Option<DashTelemetry>,
    /// 载具欧拉姿态角与升降速率（用于人工地平线、航向弧与爬升率箭头）。
    pub attitude: Option<super::catalog_view::DashAttitude>,
}

/// 对接和用电的读数。
#[derive(Default)]
pub(super) struct Meter {
    /// 单机此刻对上的口。
    pub docked: Docked,
    /// 联机时服务端说的状况。
    pub told: Option<Gauge>,
    now: Gauge,
    /// 从哪一刻起缺电，毫秒。
    weak: Option<u64>,
}

/// 上次看过的种类，不用每帧数一遍方块。
#[derive(Default)]
pub(super) struct Kind {
    key: Option<SpaceKey>,
    age: u32,
    craft: Craft,
}

/// 按载具包含的功能部件划分仪表盘类别。
pub(super) fn classify_craft(cells: &[(BlockPos, BlockId)], catalog: &Catalog) -> Craft {
    let has = |name: &str| cells.iter().any(|(_, b)| catalog.is(*b, name));
    if has(WING) {
        Craft::Plane
    } else if has(ENVELOPE) || has(ROTOR) {
        Craft::Lifter
    } else if has(WHEEL) {
        Craft::Car
    } else {
        Craft::Boat
    }
}

impl Yard {
    /// 更新坐着的这辆的对接和用电状况。
    pub(super) fn read_gauge(&mut self, key: SpaceKey, now_ms: u64) {
        let m = &mut self.meter;
        let mut now = m.told.unwrap_or_else(|| self.fleet.gauge(key, &m.docked));
        m.weak = match now.power {
            Some(0..100) => m.weak.or(Some(now_ms)),
            _ => None,
        };
        let long = |since: u64| now_ms.saturating_sub(since) >= WEAK_AFTER;
        now.power = now.power.filter(|_| m.weak.is_some_and(long));
        m.now = now;
    }

    /// 记下坐着的这辆是哪一类。
    pub(super) fn know_craft(&mut self, spaces: &Spaces, key: SpaceKey) {
        self.craft.age += 1;
        if self.craft.key == Some(key) && self.craft.age < AGAIN {
            return;
        }
        let Some(space) = spaces.get(key) else { return };
        let craft = classify_craft(&space.cells(), &self.catalog);
        self.craft = Kind {
            key: Some(key),
            age: 0,
            craft,
        };
    }
}

impl VoxelGame {
    /// 坐在载具上时仪表盘显示什么。
    pub fn vehicle_dash(&self) -> Option<Dash> {
        let yard = self.dim.spaces.yard.as_ref()?;
        let key = yard.driving?;
        self.dash_for(yard, key, yard.craft.craft, yard.meter.now)
    }

    /// F3 诊断用：优先返回当前驾驶载具，其次返回准星对准的载具。
    #[must_use]
    pub fn inspected_vehicle_dash(&self) -> Option<Dash> {
        if let Some(d) = self.vehicle_dash() {
            return Some(d);
        }
        let yard = self.dim.spaces.yard.as_ref()?;
        let key = self.dim.spaces.target_key()?;
        let space = self.dim.spaces.spaces.get(key)?;
        let craft = classify_craft(&space.cells(), &yard.catalog);
        self.dash_for(yard, key, craft, Gauge::default())
    }

    fn dash_for(&self, yard: &Yard, key: SpaceKey, craft: Craft, gauge: Gauge) -> Option<Dash> {
        let pose = yard.fleet.shown(key)?;
        let speed = pose.velocity.iter().map(|v| v * v).sum::<f64>().sqrt() as f32;
        let height = self.clearance(&pose, yard.fleet.bounds(key)?);
        let status = yard.fleet.status(key);
        let need = status.and_then(|s| s.takeoff);
        let grounded = craft == Craft::Plane && height.is_some_and(|h| h < LOW);
        let hint = need.filter(|_| grounded).map(|need| match speed >= need {
            true => DashHint::PullUp,
            false => DashHint::Faster(need),
        });
        let telemetry = status.as_ref().map(DashTelemetry::from_status);
        let attitude = Some(super::catalog_view::attitude_from_pose(&pose));
        Some(Dash {
            craft,
            speed,
            height,
            hint,
            gauge,
            telemetry,
            attitude,
        })
    }

    /// 最低处离正下方的地面或水面多高。
    fn clearance(&self, pose: &Pose, (lo, hi): ([i32; 3], [i32; 3])) -> Option<f32> {
        let ends = |i: usize, far: bool| f64::from(if far { hi[i] + 1 } else { lo[i] });
        let corners = (0..8).map(|c| {
            let p = std::array::from_fn(|i| ends(i, c >> i & 1 == 1));
            pose.point_out(p)[1]
        });
        let low = corners.fold(f64::MAX, f64::min);
        let mid = pose.point_out(std::array::from_fn(|i| {
            (ends(i, false) + ends(i, true)) / 2.0
        }));
        let [x, _, z] = mid.map(|v| v.floor() as Coord);
        // 轮子会陷进地面一点，从稍高处找起。
        let from = (low + 0.5).floor() as Coord;
        let world = self.dim.streamer.world();
        let floor = (0..DEEP).map(|d| from - coord(d)).find(|&y| {
            let block = world.block(BlockPos::new(x, y, z));
            block.is_some_and(|b| self.registry.is_solid(b) || self.registry.is_liquid(b))
        })?;
        Some((low as f32 - (floor + 1) as f32).max(0.0))
    }
}
