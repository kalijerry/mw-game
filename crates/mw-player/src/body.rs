//! 玩家身体：一个物理步内的输入、速度、重力、碰撞和状态变化。

pub(crate) use crate::body_report::{toward, toward_f};
pub use crate::body_report::{Landing, StepReport};
use crate::cell::cell_at;
use crate::climb;
use crate::collide::{body_liquid, liquid_at_medium, supported, sweep, Aabb};
use crate::config::PlayerConfig;
use crate::cruise::Drive;
use crate::glide::FireworkBoost;
use crate::inertia::{horizontal, Footing, Walk};
use crate::input::MoveInput;
use crate::movement::{move_horizontal, stride};
use crate::swim;
use crate::voxel::{Medium, VoxelView};
use glam::{DVec3, Vec2, Vec3};
use mw_physics::ContactResult;
mod mobility_hooks;
mod step_with_pitch;

#[derive(Clone, Debug)]
pub struct Body {
    /// 脚底中心。
    pub pos: DVec3,
    pub vel: Vec3,
    pub on_ground: bool,
    pub in_liquid: bool,
    pub head_in_liquid: bool,
    pub in_lava: bool,
    pub head_in_lava: bool,
    pub crouching: bool,
    /// 身体放平（匍匐或潜游）。与 `crouching` 不同时为真。
    pub prone: bool,
    /// 玩家要匍匐：由宿主按键切换。
    pub crawl: bool,
    pub sprinting: bool,
    pub eye_height: f32,
    pub fov_boost: f32,
    /// 正在飞行：不受重力，空格上升、潜行下降。只有 `can_fly` 为真时才能进入。
    pub flying: bool,
    /// 当前模式允许飞行（创造模式或旁观模式）。关掉时立刻落下。
    pub can_fly: bool,
    /// 旁观穿墙模式：飞行时忽略实心方块碰撞且不会落地退出飞行。
    pub noclip: bool,
    /// 正在用气动滑翔翼滑翔（胸甲槽装备，空中二次按跳切换）。
    pub gliding: bool,
    /// 当前生效的烟花火箭推进状态（非滑翔时为 `None`）。
    pub glide_boost: Option<FireworkBoost>,
    /// 本帧飞行的速度指令，由 [`crate::Cruise`] 给出。
    pub drive: Drive,
    /// 最近一次地面接触与摩擦求解结果（非地面时为 `None`）。
    pub contact: Option<ContactResult>,
    pub(crate) rope: Option<crate::Rope>,
    pub(crate) apex_y: f64,
    coyote: f32,
    buffer: f32,
    repeat: f32,
    pub(crate) jump_down: bool,
    /// 上一步想走但被挡住，在梯子上即向上爬。
    pub(crate) pushing: bool,
}

impl Body {
    pub fn new(pos: impl Into<DVec3>, cfg: &PlayerConfig) -> Self {
        let pos = pos.into();
        Self {
            pos,
            vel: Vec3::ZERO,
            on_ground: false,
            in_liquid: false,
            head_in_liquid: false,
            in_lava: false,
            head_in_lava: false,
            crouching: false,
            prone: false,
            crawl: false,
            sprinting: false,
            eye_height: cfg.eye_height,
            fov_boost: 0.0,
            flying: false,
            can_fly: false,
            noclip: false,
            gliding: false,
            glide_boost: None,
            drive: Drive::default(),
            contact: None,
            rope: None,
            apex_y: pos.y,
            coyote: 0.0,
            buffer: 0.0,
            repeat: 0.0,
            jump_down: false,
            pushing: false,
        }
    }

    pub fn aabb(&self, cfg: &PlayerConfig) -> Aabb {
        let h = cfg.height_of(self.posture());
        Aabb::from_feet(self.pos, cfg.radius, h)
    }

    pub fn eye(&self) -> DVec3 {
        self.pos + DVec3::Y * f64::from(self.eye_height)
    }

    /// 挂绳和接收权威快照时，清除上个运动状态遗留的起跳计时和攀爬意图。
    pub(crate) fn reset_rope_motion(&mut self) {
        self.buffer = 0.0;
        self.coyote = 0.0;
        self.repeat = 0.0;
        self.pushing = false;
        self.contact = None;
        self.sprinting = false;
        self.flying = false;
        self.stop_gliding();
    }

    pub fn step<V: VoxelView + ?Sized>(
        &mut self,
        v: &V,
        c: &PlayerConfig,
        yaw: f32,
        i: &MoveInput,
        dt: f32,
    ) -> StepReport {
        self.step_with_pitch(v, c, yaw, 0.0, i, dt)
    }
}
