//! 敌怪追击与近战：只算决定，不碰世界。宿主把位姿与玩家伤害落实到自己的世界。
use mw_runtime::coord;
use mw_runtime::Coord;

use super::chase::chase_step;
use super::data::{
    ARCHER_COOLDOWN_MS, ARCHER_HOLD_MAX_MM, ARCHER_HOLD_MIN_MM, ARCHER_RANGE_MM, BASE_MOB_DAMAGE,
    MOB_AGGRO_RADIUS_MM, MOB_ARCHER_KIND, MOB_ATTACK_COOLDOWN_MS, MOB_ATTACK_RADIUS_MM,
    MOB_BLINKER_KIND, MOB_CHASE_SPEED_MM_S, MOB_SHOCKER_KIND,
};
use super::driver::CombatHost;
use super::ground::{line_clear, Ground};
use super::idle::live_poses;
use mw_behavior::wet;
use mw_combat::{melee_impulse, resolve, Elite, NoArmor, MOB_ATTACK_KNOCKBACK};
use mw_runtime::ActorPose;
mod step_ai;

/// 远程敌怪的眼高（毫米），视线从这里出发。
const ARCHER_EYE_MM: i64 = 1_500;
/// 近战够得着的高低差，毫米：上下差一格半以内。
const MELEE_RISE_MM: i64 = 1_800;

/// 一名可被追击的玩家，水平位置以毫米计。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    /// 宿主自定的玩家键，原样回给伤害结果。
    pub key: u64,
    /// 水平位置 `[x, z]`（毫米）。
    pub pos_mm: [i64; 2],
    /// 玩家眼睛的高度（毫米），远程敌怪用它判断视线。
    pub eye_y_mm: i64,
}

/// 一次敌怪命中，伤害已按精英词缀与护甲结算，由宿主交给玩家体征并施加击退。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MobHit {
    /// 出手的敌怪编号。
    pub mob: u64,
    /// 被打的玩家键。
    pub player: u64,
    /// 实际应扣的生命。
    pub damage: u32,
    /// 出手敌怪的脚位（毫米），供受击方向反馈与击退计算。
    pub attacker_pos_mm: [Coord; 3],
    /// 未经玩家护甲击退抗性衰减的基础击退初速度（毫米每秒）。
    pub knockback_mm_s: [i32; 3],
}

/// 一次推进的结果，按敌怪顺序排列，宿主依次落实。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AiOutput {
    /// 进入追击范围、应暂停被动游走的敌怪。
    pub frozen: Vec<u64>,
    /// 新位姿（移动或转向）。
    pub poses: Vec<(u64, ActorPose)>,
    /// 这一步没有目标、在闲逛或张望的敌怪；宿主同样要暂停它们的被动游走。
    pub idle: Vec<u64>,
    /// 闲逛走出的新位姿。宿主先落实它们再落实 `poses`，震开等结果以后者为准。
    pub strolls: Vec<(u64, ActorPose)>,
    /// 近战命中。
    pub hits: Vec<MobHit>,
    /// 被敌怪打垮的路障或护墙所在方块，宿主把它们从世界里拿掉。
    pub broken: Vec<[Coord; 3]>,
    /// 自爆的震荡者；被震开生物的新位姿已并入 `poses`，宿主还要把这些震荡者从世界里拿掉。
    pub bursts: Vec<super::Burst>,
}
