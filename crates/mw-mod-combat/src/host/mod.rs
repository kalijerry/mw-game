//! 战斗玩法包的宿主无关部分：常量与物品声明、地面抽象、刷怪与追击规则、存档壳和攻击结算。
//! 单机（`mw-play`）与实时服务端（`mw-network`）都只经 [`CombatHost`] 驱动 [`crate::CombatSystem`]，
//! 两边只负责把结果写回各自的世界：生物位姿、掉落与玩家伤害。刷怪判定、骰序、追击与伤害公式只有这一份。

mod afloat;
mod ai;
mod arrows;
mod blinker;
mod burst;
mod cadence;
mod chase;
mod data;
mod despawn;
mod driver;
mod ground;
mod hound;
mod idle;
mod inspect;
mod knockback;
mod rigs;
mod save;
mod shields;
mod sites;
mod spawn;
mod spoils;
mod steps;
mod suffocate;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_arrows;
#[cfg(test)]
mod tests_blinker;
#[cfg(test)]
mod tests_burst;
#[cfg(test)]
mod tests_cave;
#[cfg(test)]
mod tests_despawn;
#[cfg(test)]
mod tests_hound;
#[cfg(test)]
mod tests_idle;
#[cfg(test)]
mod tests_kinds;
#[cfg(test)]
mod tests_knockback;
#[cfg(test)]
mod tests_rigs;
#[cfg(test)]
mod tests_sites;
#[cfg(test)]
mod tests_suffocate;

pub use ai::{AiOutput, MobHit, Target};
pub use arrows::{
    ammo_of, arrow_item, launcher_of, shot_kind, shot_target, Arrow, Flight, Volley, ARROW_ITEMS,
    ARROW_KIND, ARROW_SPEC, BALL_ITEM, BALL_KIND, BOW_ITEM, CANNON_ITEM, CROSSBOW_ITEM,
};
pub use burst::Burst;
pub use cadence::ATTACK_JITTER_MS;
pub use data::*;
pub use despawn::{
    count_mobs_within_cap, dist_sq_mm, nearest_player_dist_sq, should_despawn_roll, MobCandidate,
    DESPAWN_ROLL_TAG,
};
pub use driver::{ActorInfo, ActorLookup, CombatHost, Strike};
pub use ground::{
    line_clear, open_above, sky_penalty, standable_feet, Cell, Ground, NIGHT_SKY_PENALTY,
};
pub use hound::{Feed, HoundBark, HoundOutput};
pub use inspect::MobStatus;
pub use knockback::Swing;
pub use mw_combat::projectile::{
    ArrowTier, Launcher, ShotEnd, ShotTarget, BOW_DRAW_MS, BOW_MIN_DRAW_MS, CROSSBOW_LOAD_MS,
};
pub use mw_combat::tools_base_turrets_later::{Kind as CreatureKind, TowerTier, Upgrade};
pub use mw_combat::tools_hostile_fauna_later::{Bark, Compass, HOUND_MIN_STAGE};
pub use mw_combat::{
    blast_impulse, head_suffocates, melee_impulse, BlockOutcome, KnockbackProfile, RaiseError,
    Shield, BLOCK_COST, DEFAULT_WEAPON_KNOCKBACK, KNOCKBACK_STEP_MS, KNOCKBACK_STUN_MS,
    MELEE_INVULN_MS, MOB_ATTACK_KNOCKBACK, MOB_EYE_Y_MM, MOB_HEAD_HALF_HEIGHT_MM,
    MOB_HEAD_HALF_WIDTH_MM, MOB_SUFFOCATE_DAMAGE, MOB_SUFFOCATE_INTERVAL_MS,
    PLAYER_ATTACK_COOLDOWN_MS, REGEN_DELAY_MS, REGEN_PER_S, SHIELD_MAX,
};
pub use rigs::RIG_CAP_SHOTS;
pub use save::{is_current_layout, validate, version_of};
pub use sites::{site_of, Settled, SiteKind, MAX_CATCH_UP_STEPS};
pub use spawn::{roll_elite, Calm, SpawnPlan};
pub use spoils::{mob_spoils, FEW_DROP_PERCENT};
pub use steps::mob_steps;
pub use suffocate::SuffocationOutcome;
#[cfg(test)]
mod tests_water;
