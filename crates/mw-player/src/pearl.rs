//! 跃迁珍珠弹道与静滞舱纯规则模拟：仅依赖游戏时间步长与 [`VoxelView`]，零墙钟、零线程。
//!
//! - 飞行中命中实心方块时在落点前退回安全间距并触发传送事件与少量自伤；
//! - 落入上升气泡柱水柱后进入静滞态（`Stasis`），悬浮在水面不触发、不超时；
//! - 静滞舱活板门闭合（触发格变实心）或显式调用 [`WarpPearl::force_trigger`] 时立即召回。

mod step;

use crate::cell::{cell_at, CellVec};
use crate::voxel::VoxelView;
use glam::{DVec3, Vec3};

/// 默认投掷初速度（格/秒）。
pub const PEARL_THROW_SPEED: f32 = 22.0;
/// 跃迁珍珠重力加速度（格/秒²）。
pub const PEARL_GRAVITY: f32 = 18.0;
/// 空气阻尼系数（每秒）。
pub const PEARL_AIR_DRAG: f32 = 0.08;
/// 水中水平/竖直阻尼系数（每秒）。
pub const PEARL_WATER_DRAG: f32 = 3.2;
/// 静滞悬浮时向柱心收拢的水平阻尼（每秒）。
pub const PEARL_STASIS_CENTER_DRAG: f32 = 8.0;
/// 静滞悬浮向上回稳的加速度（格/秒²）。
pub const PEARL_STASIS_BUOYANCY: f32 = 24.0;
/// 传送命中后扣除的少量生命值（默认最大生命 20 点）。
pub const PEARL_SELF_DAMAGE: u32 = 5;
/// 同一玩家连续投掷跃迁珍珠的游戏时间冷却（毫秒）。
pub const PEARL_COOLDOWN_MS: u64 = 1_000;
/// 非静滞飞行珍珠的最大存活游戏时间（毫秒），防止坠入虚空无限堆积。
pub const PEARL_MAX_FLIGHT_MS: u64 = 60_000;
/// 飞行与落地时申请的临时加载票水平半径（区块）。
pub const PEARL_LOAD_RADIUS_H: u8 = 1;
/// 飞行与落地时申请的临时加载票垂直半径（区块）。
pub const PEARL_LOAD_RADIUS_V: u8 = 1;
/// 飞行/落地临时加载票续期时长（游戏毫秒）。
pub const PEARL_FLIGHT_TICKET_MS: u64 = 5_000;

/// 跃迁珍珠当前生命周期状态。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PearlState {
    /// 正常弹道飞行中。
    Flying,
    /// 悬浮于上升气泡柱水面静滞舱中，等待召回。
    Stasis {
        /// 气泡柱顶格。
        column_cell: CellVec,
        /// 悬浮目标水面高度。
        water_top_y: f64,
        /// 进入静滞时上方盖板格是否处于打开（非实心）状态。
        lid_was_open: bool,
    },
    /// 已落地并触发传送。
    Landed {
        /// 安全落脚点（脚底中心）。
        feet: DVec3,
        /// 命中方块格（64 位 `Coord`）。
        cell: CellVec,
    },
    /// 超时失效。
    Expired,
}

/// 推进一次跃迁珍珠产生的外部事件。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PearlEvent {
    /// 无状态切换事件。
    None,
    /// 珍珠进入上升气泡柱静滞态。
    EnteredStasis {
        /// 气泡柱所在格。
        cell: CellVec,
    },
    /// 请求权威端先加载目标区块碰撞再传送玩家并扣除自伤。
    Teleport {
        /// 投掷者数字编号。
        owner: u64,
        /// 建议的安全落脚点（脚底中心）。
        feet: DVec3,
        /// 触发格坐标。
        cell: CellVec,
        /// 固定自伤点数。
        damage: u32,
    },
    /// 飞行超时回收。
    Expired,
}

/// 一颗正在飞行或静滞中的跃迁珍珠。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WarpPearl {
    /// 实体唯一编号。
    pub id: u64,
    /// 投掷者编号。
    pub owner: u64,
    /// 当前世界位置（64 位浮点，兼容远坐标）。
    pub pos: DVec3,
    /// 当前速度（格/秒）。
    pub vel: Vec3,
    /// 当前状态。
    pub state: PearlState,
    /// 累计已存活的整数游戏毫秒（静滞时不计入超时上限）。
    pub age_ms: u64,
}

impl WarpPearl {
    /// 按给定位置和速度创建一颗跃迁珍珠。
    pub fn new(id: u64, owner: u64, pos: DVec3, vel: Vec3) -> Self {
        Self {
            id,
            owner,
            pos,
            vel,
            state: PearlState::Flying,
            age_ms: 0,
        }
    }

    /// 按朝向单位向量以默认初速度投掷。
    pub fn launch(id: u64, owner: u64, origin: DVec3, dir: Vec3) -> Self {
        let unit = dir.normalize_or_zero();
        let vel = if unit == Vec3::ZERO {
            Vec3::NEG_Z * PEARL_THROW_SPEED
        } else {
            unit * PEARL_THROW_SPEED
        };
        Self::new(id, owner, origin, vel)
    }

    /// 以纯数组坐标与朝向投掷（供不直接依赖 `glam` 的宿主调用）。
    pub fn launch_from(id: u64, owner: u64, origin: [f64; 3], dir: [f32; 3]) -> Self {
        Self::launch(id, owner, DVec3::from(origin), Vec3::from(dir))
    }

    /// 是否正处于静滞舱悬浮状态。
    pub const fn is_stasis(&self) -> bool {
        matches!(self.state, PearlState::Stasis { .. })
    }

    /// 是否已结束生命周期（落地或超时）。
    pub const fn is_done(&self) -> bool {
        matches!(self.state, PearlState::Landed { .. } | PearlState::Expired)
    }

    /// 显式召回静滞或飞行中的珍珠（例如活板门信号联动一键召回）。
    pub fn force_trigger(&mut self) -> PearlEvent {
        if self.is_done() {
            return PearlEvent::None;
        }
        let feet = match self.state {
            PearlState::Stasis { water_top_y, .. } => {
                DVec3::new(self.pos.x, water_top_y.max(self.pos.y), self.pos.z)
            }
            _ => self.pos,
        };
        let cell = cell_at(feet);
        self.state = PearlState::Landed { feet, cell };
        self.vel = Vec3::ZERO;
        PearlEvent::Teleport {
            owner: self.owner,
            feet,
            cell,
            damage: PEARL_SELF_DAMAGE,
        }
    }

    /// 按整数游戏毫秒推进（确定性无墙钟）。
    pub fn step_ms<V: VoxelView + ?Sized>(&mut self, view: &V, dt_ms: u64) -> PearlEvent {
        if self.is_done() || dt_ms == 0 {
            return PearlEvent::None;
        }
        if matches!(self.state, PearlState::Flying) {
            self.age_ms = self.age_ms.saturating_add(dt_ms);
            if self.age_ms >= PEARL_MAX_FLIGHT_MS {
                self.state = PearlState::Expired;
                return PearlEvent::Expired;
            }
        }
        self.step_seconds(view, dt_ms as f32 * 0.001)
    }

    /// 按秒推进弹道与静滞舱逻辑（内部按固定小步细分，防高速穿墙且降低帧率误差）。
    pub fn step<V: VoxelView + ?Sized>(&mut self, view: &V, dt: f32) -> PearlEvent {
        if self.is_done() || !dt.is_finite() || dt <= 0.0 {
            return PearlEvent::None;
        }
        let add_ms = (dt * 1000.0).round() as u64;
        if matches!(self.state, PearlState::Flying) {
            self.age_ms = self.age_ms.saturating_add(add_ms);
            if self.age_ms >= PEARL_MAX_FLIGHT_MS {
                self.state = PearlState::Expired;
                return PearlEvent::Expired;
            }
        }
        self.step_seconds(view, dt)
    }
}
