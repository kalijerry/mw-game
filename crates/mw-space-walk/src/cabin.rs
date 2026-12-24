//! 直格舱（飞机、载具、无重力飞船试验舱）内乘员的惯性与接触规则。
//!
//! 将坐席约束与甲板库仑摩擦严格分开：
//! - 坐席乘员（[`OccupantMode::Seated`]）受显式刚性座位约束锁定在座位点，不随舱体加减速或转弯滑动；
//! - 未固定乘员（[`OccupantMode::Deck`]）复用 `mw-physics` 的随体系加速度与无状态库仑接触求解器，
//!   在加速、刹车、转弯、停推和自由落体下保留真实惯性；
//! - 离座、起跳和换空间只通过 `Pose::surface_velocity` / `mw_physics::{enter_frame, leave_frame}`
//!   换算一次速度，不跨传送、断开或卸载做差分。
use mw_physics::contact::{
    normal_load_from_accel, resolve_material_pair, solve_contact, ContactInput,
};
use mw_physics::{
    enter_frame, frame_accel, leave_frame, ContactResult, ContactState, FrameSample, MaterialDef,
    MaterialId, MaterialPairOverride, PhysicsError,
};
use mw_space::{Mover, Placed};
mod step_cabin_occupant_ops;
pub use step_cabin_occupant_ops::step_cabin_occupant;
use step_cabin_occupant_ops::unit3;

/// 直格舱乘员约束模式。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OccupantMode {
    /// 坐在驾驶位或乘客座上，受刚性坐席约束锁定于 `seat_local`。
    Seated {
        /// 座位在舱体格子坐标中的位置。
        seat_local: [f64; 3],
    },
    /// 未固定，站在或漂浮在舱内，受参考系惯性项与甲板摩擦约束。
    Deck,
}

/// 直格舱甲板表面属性。
#[derive(Clone, Debug, PartialEq)]
pub struct CabinDeck {
    /// 指向乘员受力侧的甲板法线（随体轴，不必预归一化）。
    pub normal_local: [f32; 3],
    /// 甲板材质标识。
    pub material: MaterialId,
    /// 甲板材质参数（静/动摩擦与恢复系数）。
    pub material_def: MaterialDef,
    /// 当前是否与乘员脚底接触。
    pub contacting: bool,
    /// 可选的水平甲板顶面高度（格子 `Y` 坐标），用于落地与离地判定。
    pub floor_y: Option<f64>,
}

impl CabinDeck {
    /// 构造水平甲板（法线 `+Y`）。
    #[must_use]
    pub fn level(material: MaterialId, material_def: MaterialDef, floor_y: Option<f64>) -> Self {
        Self {
            normal_local: [0.0, 1.0, 0.0],
            material,
            material_def,
            contacting: true,
            floor_y,
        }
    }
}

/// 直格舱内的乘员物理状态（舱体格子坐标与相对速度）。
#[derive(Clone, Debug, PartialEq)]
pub struct CabinOccupant {
    /// 当前约束模式（坐席约束与甲板抓地分开）。
    pub mode: OccupantMode,
    /// 相对舱体格子的位置（格）。
    pub pos_local: [f64; 3],
    /// 相对舱体格子的速度（格/秒）。
    pub vel_local: [f64; 3],
    /// 乘员质量（正有限无量纲单位）。
    pub mass: f32,
    /// 乘员鞋底/身体材质标识。
    pub material: MaterialId,
    /// 乘员材质参数。
    pub material_def: MaterialDef,
    /// 当前是否贴合甲板。
    pub on_deck: bool,
    /// 上一物理步的接触求解结果。
    pub last_contact: Option<ContactResult>,
    /// 可选的舱壁内边界 `(min, max)`，防止穿墙。
    pub bounds_local: Option<([f64; 3], [f64; 3])>,
}

impl CabinOccupant {
    /// 在甲板上创建未固定乘员。
    #[must_use]
    pub fn on_deck(
        pos_local: [f64; 3],
        vel_local: [f64; 3],
        material: MaterialId,
        material_def: MaterialDef,
    ) -> Self {
        Self {
            mode: OccupantMode::Deck,
            pos_local,
            vel_local,
            mass: 1.0,
            material,
            material_def,
            on_deck: true,
            last_contact: None,
            bounds_local: None,
        }
    }

    /// 在驾驶位创建受坐席约束锁定的乘员。
    #[must_use]
    pub fn seated(seat_local: [f64; 3], material: MaterialId, material_def: MaterialDef) -> Self {
        let mut occ = Self::on_deck(seat_local, [0.0; 3], material, material_def);
        occ.seat(seat_local);
        occ
    }

    /// 坐到指定座位上，切换为刚性坐席约束并清零相对速度与接触载荷。
    pub fn seat(&mut self, seat_local: [f64; 3]) {
        self.mode = OccupantMode::Seated { seat_local };
        (
            self.pos_local,
            self.vel_local,
            self.on_deck,
            self.last_contact,
        ) = (seat_local, [0.0; 3], false, None);
    }

    /// 离座并落到 `deck_pos_local`：相对速度为零，外层速度经 [`Self::to_outer`] 单次叠加舱体速度。
    pub fn unseat(&mut self, deck_pos_local: [f64; 3]) {
        self.mode = OccupantMode::Deck;
        (
            self.pos_local,
            self.vel_local,
            self.on_deck,
            self.last_contact,
        ) = (deck_pos_local, [0.0; 3], true, None);
    }

    /// 沿给定甲板法线起跳：保留切向相对速度，解除接触载荷。
    pub fn jump(&mut self, normal_local: [f32; 3], speed: f64) {
        if matches!(self.mode, OccupantMode::Seated { .. }) {
            return;
        }
        let Some(n) = unit3(normal_local.map(f64::from)) else {
            return;
        };
        for (v, dir) in self.vel_local.iter_mut().zip(n) {
            *v += dir * speed;
        }
        (self.on_deck, self.last_contact) = (false, None);
    }

    /// 单次转换到外层世界坐标与速度（离座、起跳、走下舱门共用）。
    #[must_use]
    pub fn to_outer(&self, placed: &Placed) -> Mover {
        leave_cabin_mover(placed, self.pos_local, self.vel_local)
    }

    /// 从外层世界坐标与速度单次转换进入直格舱。
    #[must_use]
    pub fn from_outer(
        placed: &Placed,
        outer: Mover,
        material: MaterialId,
        material_def: MaterialDef,
    ) -> Self {
        let inner = enter_frame(placed, outer);
        Self::on_deck(inner.at, inner.velocity, material, material_def)
    }

    /// 走下舱门时保留当前外层速度，不做重置。
    #[must_use]
    pub fn step_off_door(&self, placed: &Placed) -> Mover {
        self.to_outer(placed)
    }
}

/// 将直格舱内一点与相对速度单次换算到外层世界。
#[must_use]
pub fn leave_cabin_mover(placed: &Placed, pos_local: [f64; 3], vel_local: [f64; 3]) -> Mover {
    leave_frame(
        placed,
        Mover {
            at: pos_local,
            velocity: vel_local,
        },
    )
}
