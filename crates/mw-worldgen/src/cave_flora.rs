//! 洞穴植物：地下空腔的地面上长苍白蘑菇、发光蕨和孢子球，给黑暗里一点光；最深处偶尔有野蜂巢。
//!
//! 只看每一格自己和脚下一格，结果由种子和坐标决定，与区块边界和加载顺序无关。
//! 越深越多；孢子球只长在最深处。

use crate::access::{ChunkAccess, SIZE};
use crate::cave_zones::CaveBiome;
use crate::caves::CaveStage;
use crate::climate::Biome;
use crate::decor::Flora;
use crate::generator::{GenCtx, Stage};
use crate::hash::{below, hash3};

/// 只读环境特征位：孢子花飘散粒子。
pub const AMBIENT_SPORE: u8 = 0x08;
/// 只读环境特征位：晶洞清脆风铃音。
pub const AMBIENT_CHIME: u8 = 0x10;
/// 只读环境特征位：硫池反胃气体。
pub const AMBIENT_SULFUR_GAS: u8 = 0x20;
/// 只读环境特征位：冰晶洞窟冷雾。
pub const AMBIENT_FROST_MIST: u8 = 0x40;

/// 判定地表生态是否属于寒冷群系（地下可生成冰晶洞窟）。
pub const fn is_cold_biome(biome: Biome) -> bool {
    matches!(biome, Biome::Tundra | Biome::Taiga | Biome::SnowRidge)
}

/// 特色洞穴生态的原生生物刷新画像（供宿主刷新规则消费）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaveSpawnProfile {
    /// 对应洞穴生态。
    pub biome: CaveBiome,
    /// 友好/水栖生物短名。
    pub passive: &'static [&'static str],
    /// 敌对生物短名。
    pub hostile: &'static [&'static str],
    /// 是否为静音禁刷常规敌怪区域（深暗洞窟与古城）。
    pub silent: bool,
}

/// 返回指定洞穴生态的原生生物刷新画像。
pub const fn spawn_profile(biome: CaveBiome) -> CaveSpawnProfile {
    match biome {
        CaveBiome::Lush => CaveSpawnProfile {
            biome,
            passive: &["axolotl"],
            hostile: &[],
            silent: false,
        },
        CaveBiome::Dripstone | CaveBiome::Geode => CaveSpawnProfile {
            biome,
            passive: &[],
            hostile: &[],
            silent: false,
        },
        CaveBiome::DeepDark => CaveSpawnProfile {
            biome,
            passive: &[],
            hostile: &[],
            silent: true,
        },
        CaveBiome::Sulfur => CaveSpawnProfile {
            biome,
            passive: &[],
            hostile: &["sulfur_mimic"],
            silent: false,
        },
        CaveBiome::IceCrystal => CaveSpawnProfile {
            biome,
            passive: &[],
            hostile: &["frost_stalker", "chill_archer"],
            silent: false,
        },
    }
}

/// 计算指定洞穴生态对应的扩展环境特征位（与 `cave_micro` 基础位正交）。
pub const fn cave_ecology_ambient(biome: CaveBiome, has_potent_sulfur: bool) -> u8 {
    match biome {
        CaveBiome::Lush => AMBIENT_SPORE,
        CaveBiome::Geode => AMBIENT_CHIME,
        CaveBiome::Sulfur if has_potent_sulfur => AMBIENT_SULFUR_GAS,
        CaveBiome::IceCrystal => AMBIENT_FROST_MIST,
        CaveBiome::Dripstone | CaveBiome::DeepDark | CaveBiome::Sulfur => 0,
    }
}

/// 只在这个高度以下长。
const TOP: i64 = 48;
/// 孢子球只在这个高度以下长。
const DEEP: i64 = 26;

/// 各植物的千分点（浅处，深处更多）：蘑菇、发光蕨、孢子球。
const PALE: u64 = 14;
const GLOW: u64 = 10;
const SPORE: u64 = 8;
/// 深层野蜂巢：只在最深处，很稀。
const HIVE: u64 = 1;

#[derive(Default)]
pub struct CaveFloraStage {
    pub cave: CaveStage,
}

/// 掷到的植物。越深，总概率越高：每低 8 格多 50%。
fn pick(y: i64, roll: u64) -> Option<Flora> {
    let boost = 1000 + (TOP - y).max(0) as u64 * 1000 / 16;
    let scale = |p: u64| p * boost / 1000;
    let mut acc = scale(PALE);
    if roll < acc {
        return Some(Flora::ShroomPale);
    }
    acc += scale(GLOW);
    if roll < acc {
        return Some(Flora::GlowFern);
    }
    acc += if y < DEEP { scale(SPORE) } else { 0 };
    if roll < acc {
        return Some(Flora::SporeBulb);
    }
    acc += if y < DEEP { HIVE } else { 0 };
    (roll < acc).then_some(Flora::HiveDeep)
}

impl Stage for CaveFloraStage {
    fn name(&self) -> &'static str {
        "cave-flora"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        if crate::woodland::active(ctx).is_some() {
            return crate::woodland::caves(ctx, chunk, &self.cave);
        }
        let (ox, oy, oz) = chunk.origin();
        if oy >= TOP || oy + SIZE <= 3 {
            return;
        }
        let (p, d) = (ctx.palette, &ctx.palette.decor);
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let top = ctx.height.surface(ctx.seed, x, z) - 4;
                for y in oy.max(3)..(oy + SIZE).min(TOP + 1) {
                    if y > top || chunk.get(x, y, z) != Some(p.air) {
                        continue;
                    }
                    let floor = chunk.get(x, y - 1, z);
                    if !floor.is_some_and(|b| p.is_rock(b)) || !self.cave.is_cave(ctx.seed, x, y, z)
                    {
                        continue;
                    }
                    let h = hash3(ctx.seed, 0xA01, x, y, z);
                    if let Some(f) = pick(y, below(h, 1000)) {
                        chunk.set(x, y, z, d.flora(f));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deeper_is_denser_and_spores_stay_deep() {
        let count = |y: i64| (0..1000).filter(|&r| pick(y, r).is_some()).count();
        assert!(count(10) > count(40));
        assert!(count(47) > 0);
        assert!((0..1000).all(|r| pick(40, r) != Some(Flora::SporeBulb)));
        assert!((0..1000).any(|r| pick(10, r) == Some(Flora::SporeBulb)));
    }
}
