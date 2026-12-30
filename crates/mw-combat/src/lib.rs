//! 整数战斗规则。
//!
//! Integer combat rules. The host supplies target classifications, positions,
//! clocks and deterministic rolls and applies damage to its own entities.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
mod anger;
pub mod beacon_conduit;
pub mod boss_beacon_codec;
pub mod boss_event_ledger;
mod damage;
pub mod deep_warden;
pub mod deep_warden_codec;
mod deep_warden_sonic;
mod deep_warden_step;
mod drops;
mod elite;
mod hound;
mod knockback;
mod knockback_sweep;
mod mobs;
pub mod projectile;
mod save;
mod shield;
mod suffocate;
pub mod tactical_loadout;
pub mod tactical_loadout_codec;
mod tactical_mace;
mod tactical_polearm;
mod tactical_proj;
pub mod tools_base_turrets_later;
pub mod tools_hostile_fauna_later;
pub mod tools_mob_variants_later;
pub mod tools_neutral_anger_later;
pub mod trial;
mod turret;
pub mod village_raid;
pub mod village_raid_persist;
mod village_raid_validate;
mod village_raid_waves;
pub mod wither_boss;
pub mod wither_boss_codec;
mod wither_boss_summon;

pub use anger::*;
pub use beacon_conduit::*;
pub use damage::*;
pub use deep_warden::*;
pub use drops::*;
pub use elite::*;
pub use hound::*;
pub use knockback::*;
pub use mobs::*;
use mw_coord::Coord;
use mw_vitals::tactical_totem;
pub use shield::*;
pub use suffocate::*;
pub use tactical_mace::*;
pub use tactical_polearm::*;
pub use tactical_proj::*;
pub use tactical_totem::*;
pub use turret::*;
pub use village_raid::*;
pub use village_raid_persist::*;
pub use wither_boss::*;

/// 判定值上界（不含）：[`judge`] 的返回值落在 `0..JUDGE_RANGE`。
pub const JUDGE_RANGE: u32 = 10_000;
/// 按种子与按键列表计算确定性伪随机判定值（`0..JUDGE_RANGE`）。
pub fn judge(seed: u64, keys: &[u64]) -> u32 {
    const STEP: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut h = seed;
    for &key in keys {
        let mut z = (h ^ key.wrapping_mul(STEP)).wrapping_add(STEP);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        h = z ^ (z >> 31);
    }
    (h % u64::from(JUDGE_RANGE)) as u32
}

// Check each axis before squaring, even when positions straddle the coordinate limits.
fn within(a: [Coord; 3], b: [Coord; 3], radius: u32) -> Option<u64> {
    let mut square = 0;
    for (x, y) in a.into_iter().zip(b) {
        let d = x.abs_diff(y);
        if d > u64::from(radius) {
            return None;
        }
        square += d * d;
    }
    (square <= u64::from(radius).pow(2)).then_some(square)
}
