//! 海水和苦卤的浓缩规则：浓到什么程度析出什么，以及先提锂还是先沉镁的取舍。
//!
//! 只做整数运算，不碰世界和时间；机器配方照这里的数生成。

/// 一批海水的体积，毫升。析出的件数都按它折算。
pub const SEAWATER_BATCH: u32 = 8_000;
/// 浓到海水的几倍时析出石膏。
pub const GYPSUM_AT: u32 = 3;
/// 浓到海水的几倍时析出食盐；再往下剩的就是苦卤。
pub const SALT_AT: u32 = 10;

/// 一份卤水：体积，以及里面的溶质相当于多少海水带来的。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Liquor {
    /// 溶质折合的海水体积，毫升。
    pub seawater: u32,
    /// 现在的体积，毫升。
    pub volume: u32,
}

/// 蒸发到目标体积时沉下来的东西，按件。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Deposit {
    /// 石膏。
    pub gypsum: u32,
    /// 食盐。
    pub salt: u32,
}

impl Liquor {
    /// 没浓缩过的海水。
    pub const fn sea(volume: u32) -> Self {
        Self {
            seawater: volume,
            volume,
        }
    }

    /// 浓度是否到了海水的 `times` 倍。
    pub const fn reaches(self, times: u32) -> bool {
        self.seawater as u64 >= times as u64 * self.volume as u64
    }

    /// 蒸到 `to` 毫升。只有这一步跨过的档才析出，所以分几次蒸和一次蒸完拿到的一样多。
    /// 体积不会变大。
    pub fn evaporate(self, to: u32) -> (Self, Deposit) {
        let after = Self {
            seawater: self.seawater,
            volume: to.min(self.volume),
        };
        let crossed = |at| !self.reaches(at) && after.reaches(at);
        let deposit = Deposit {
            gypsum: if crossed(GYPSUM_AT) {
                self.seawater / SEAWATER_BATCH
            } else {
                0
            },
            salt: if crossed(SALT_AT) {
                self.seawater * 4 / SEAWATER_BATCH
            } else {
                0
            },
        };
        (after, deposit)
    }
}

/// 提锂放在沉镁之前还是之后。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// 原苦卤直接过吸附柱：镁多，锂拿得足，吸附剂要用酸再生。
    LithiumFirst,
    /// 先沉镁再过柱：锂少一半，吸附剂水洗就能接着用。
    MagnesiumFirst,
}

/// 吸附一次（用一份吸附剂过 1000 毫升卤水）的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Adsorption {
    /// 洗脱得到的锂卤水，毫升；洗脱用等量蒸馏水。
    pub eluate_ml: u32,
    /// 洗脱后吸附剂是否要用酸再生。
    pub needs_acid: bool,
}

/// 按次序给出吸附结果。
pub const fn adsorption(order: Order) -> Adsorption {
    match order {
        Order::LithiumFirst => Adsorption {
            eluate_ml: 500,
            needs_acid: true,
        },
        Order::MagnesiumFirst => Adsorption {
            eluate_ml: 250,
            needs_acid: false,
        },
    }
}

/// 再生一份吸附剂要的酸，毫升。
pub const ACID_PER_REGENERATION: u32 = 200;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_stage_drops_what_its_concentration_calls_for() {
        let (strong, first) = Liquor::sea(8_000).evaporate(2_000);
        assert_eq!(first, Deposit { gypsum: 1, salt: 0 });
        let (bittern, second) = strong.evaporate(200);
        assert_eq!(second, Deposit { gypsum: 0, salt: 4 });
        assert!(bittern.reaches(SALT_AT));
    }

    #[test]
    fn splitting_or_skipping_a_stage_gives_the_same_solids() {
        let whole = Liquor::sea(8_000).evaporate(200).1;
        assert_eq!(whole, Deposit { gypsum: 1, salt: 4 });
        let (half, none) = Liquor::sea(8_000).evaporate(4_000);
        assert_eq!(none, Deposit::default());
        let (_, rest) = half.evaporate(200);
        assert_eq!(rest, whole);
    }

    #[test]
    fn lithium_first_yields_more_but_costs_acid() {
        let first = adsorption(Order::LithiumFirst);
        let after = adsorption(Order::MagnesiumFirst);
        assert!(first.eluate_ml > after.eluate_ml);
        assert!(first.needs_acid && !after.needs_acid);
    }
}
