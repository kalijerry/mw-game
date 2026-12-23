//! 四级三维品位壳层判定、夹石噪声、330 微份当量倍率表与 `0xE90..=0xE9F` 盐常量。
//!
//! 遵循决策 0014 D2/D3：全部绑定 `version = 2`，不新增 `base:ore_*_poor/rich` 方块变体；
//! 品位由空间场纯整数实时计算，常规档严格对应 `ore.md` 的 330 微份基准。

use crate::hash::{below, hash3_versioned};
use crate::vein_types::{Vec3i, VEIN_VERSION};

/// 品位壳层边界抖动盐值。
pub const SALT_GRADE_JITTER: u32 = 0xE90;
/// 矿脉内部夹石（废脉石）噪声盐值。
pub const SALT_GRADE_WASTE: u32 = 0xE91;
/// 共生壳层分带选矿盐值。
pub const SALT_PARA_PICK: u32 = 0xE92;
/// 痕量稀有矿门控盐值。
pub const SALT_PARA_TRACE: u32 = 0xE93;
/// 共生模板变体抽取盐值。
pub const SALT_PARA_TEMPLATE: u32 = 0xE94;
/// 宿主岩适配偏置盐值。
pub const SALT_HOST_BIAS: u32 = 0xE95;

/// 单块常规矿石标准当量（微份）：主 240 + 伴 60 + 痕 30。
pub const BASE_EQUIVALENT_MICRO: u32 = 330;
/// 爆破破坏掉落上限（微份）：常规四分之一（决策 0014 §7.2）。
pub const BLAST_EQUIVALENT_CAP_MICRO: u32 = BASE_EQUIVALENT_MICRO / 4;

/// 矿脉四级品位壳层（仅作空间场元数据与产出倍率，不新增方块变体）。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GradeTier {
    /// 蚀变围岩：最外晕线索壳，不产正矿。
    Alteration = 0,
    /// 贫矿：外带与细矿筋末端，直接熔炼折损高。
    LowGrade = 1,
    /// 常规：矿脉主体，对齐 330 微份基准。
    Standard = 2,
    /// 富矿核心：矿体中心与断层膨大富矿囊。
    Rich = 3,
}

impl GradeTier {
    /// 全部四级壳层，由外向内。
    pub const ALL: [Self; 4] = [Self::Alteration, Self::LowGrade, Self::Standard, Self::Rich];

    /// 返回 `Q10 = 1024` 定点采掘倍率（待维护者于 ADR-0014 最终校准）。
    pub const fn multiplier_q10(self) -> u32 {
        match self {
            Self::Alteration => 0,
            Self::LowGrade => 768,  // 0.75×
            Self::Standard => 1024, // 1.00×
            Self::Rich => 1792,     // 1.75×
        }
    }

    /// 返回单块合法采掘时的基准当量（微份）。
    pub const fn equivalent_micro(self) -> u32 {
        match self {
            Self::Alteration => 0,
            Self::LowGrade => 248,
            Self::Standard => BASE_EQUIVALENT_MICRO,
            Self::Rich => 578,
        }
    }

    /// 返回爆破破坏时的当量（严格封顶常规四分之一，禁止品位放大）。
    pub const fn blast_equivalent_micro(self) -> u32 {
        match self {
            Self::Alteration => 0,
            _ => BLAST_EQUIVALENT_CAP_MICRO,
        }
    }
}

/// 按归一化距离比值 `ratio_q10 ∈ [0, 1024]` 计算基础品位壳层（不含噪声抖动）。
///
/// 球形/锥形体下体积按 `r³` 缩放：`Rich`（`<= 440`）约占 8%，外晕（`Standard` +
/// `LowGrade` + `Alteration`）约占 92%，确保斑岩外晕体积恒 `>= 核心 × 3`。
pub const fn grade_from_ratio_q10(ratio_q10: i64, is_stringer: bool) -> GradeTier {
    if is_stringer {
        if ratio_q10 <= 520 {
            GradeTier::Standard
        } else if ratio_q10 <= 900 {
            GradeTier::LowGrade
        } else {
            GradeTier::Alteration
        }
    } else if ratio_q10 <= 440 {
        GradeTier::Rich
    } else if ratio_q10 <= 740 {
        GradeTier::Standard
    } else if ratio_q10 <= 920 {
        GradeTier::LowGrade
    } else {
        GradeTier::Alteration
    }
}

/// 在体素坐标叠加 `SALT_GRADE_JITTER` 有界整数扰动（`[-40, 40]`）判定四级品位壳层。
pub fn grade_at(seed: i64, p: Vec3i, ratio_q10: i64, is_stringer: bool) -> GradeTier {
    let h = hash3_versioned(VEIN_VERSION, seed, SALT_GRADE_JITTER, p.x, p.y, p.z);
    let jitter = below(h, 81) as i64 - 40;
    let adjusted = (ratio_q10 + jitter).clamp(0, 1024);
    grade_from_ratio_q10(adjusted, is_stringer)
}

/// 矿脉内部夹石（废脉石）判定：核心零夹石，常规 8%，贫矿 18%。
pub fn is_gangue(seed: i64, p: Vec3i, tier: GradeTier) -> bool {
    let pct = match tier {
        GradeTier::Alteration | GradeTier::Rich => return false,
        GradeTier::Standard => 8,
        GradeTier::LowGrade => 18,
    };
    let h = hash3_versioned(VEIN_VERSION, seed, SALT_GRADE_WASTE, p.x, p.y, p.z);
    below(h, 100) < pct
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grade_tiers_respect_micro_baseline_and_blast_guard() {
        assert_eq!(GradeTier::Alteration.equivalent_micro(), 0);
        assert_eq!(GradeTier::Standard.equivalent_micro(), 330);
        assert!(GradeTier::Rich.equivalent_micro() > GradeTier::Standard.equivalent_micro());
        assert!(GradeTier::LowGrade.equivalent_micro() < GradeTier::Standard.equivalent_micro());
        for tier in GradeTier::ALL {
            assert!(tier.blast_equivalent_micro() <= BLAST_EQUIVALENT_CAP_MICRO);
        }
    }

    #[test]
    fn spherical_shell_volume_keeps_outer_halo_far_larger_than_core() {
        let mut counts = [0u64; 4];
        let r = 16_i64;
        for z in -r..=r {
            for y in -r..=r {
                for x in -r..=r {
                    let d2 = x * x + y * y + z * z;
                    if d2 > r * r {
                        continue;
                    }
                    let ratio = ((d2 as u64).isqrt() as i64 * 1024) / r;
                    let tier = grade_from_ratio_q10(ratio, false);
                    counts[tier as usize] += 1;
                }
            }
        }
        let rich = counts[GradeTier::Rich as usize];
        let outer = counts[GradeTier::Standard as usize]
            + counts[GradeTier::LowGrade as usize]
            + counts[GradeTier::Alteration as usize];
        assert!(counts.iter().all(|&c| c > 0), "all 4 shells: {counts:?}");
        assert!(outer >= rich * 3, "outer={outer}, rich={rich}");
    }

    #[test]
    fn gangue_never_hits_rich_core() {
        for x in 0..200 {
            assert!(!is_gangue(7, Vec3i::new(x, 32, -x), GradeTier::Rich));
        }
        let hits = (0..500)
            .filter(|&x| is_gangue(7, Vec3i::new(x, 32, 0), GradeTier::LowGrade))
            .count();
        assert!((50..140).contains(&hits), "hits={hits}");
    }
}
