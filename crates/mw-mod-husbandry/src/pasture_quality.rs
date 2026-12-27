//! 产物品质与育种：配合饲料让产出变多；配合饲料管饱时出生的幼崽是良种，长成后栏里长期多产。
//! 账都记在饲槽表里自己的键上（畜栏规则只认普通饲料键），存档格式不变。全部整数，数值暂定。

use crate::pasture::PenEntry;

/// 饲槽里还没折算成加产的配合饲料余量（微份）。
pub const RICH: &str = "feed_mix";
/// 余量至少这么多时，出生的幼崽是良种。
pub const PEDIGREE_NEEDS_MICRO: u32 = 2_000;

fn pedigree_key(species: u16) -> String {
    format!("pedigree:{species}")
}
fn carry_key(species: u16) -> String {
    format!("carry:{species}")
}

impl PenEntry {
    fn tally(&self, key: &str) -> u32 {
        self.trough.0.get(key).copied().unwrap_or(0)
    }

    /// 栏里这个物种的良种头数。
    pub fn pedigree(&self, species: u16) -> u32 {
        self.tally(&pedigree_key(species))
    }

    /// 一次产出另外多给几件。
    pub(crate) fn extra_product(&mut self, species: u16, feed_micro: u32) -> u32 {
        let mut extra = 0;
        // 余量够两个周期的口粮就多给一件：长期约多一半。
        let cost = feed_micro.saturating_mul(2);
        if self.tally(RICH) >= cost {
            *self.trough.0.entry(RICH.into()).or_default() -= cost;
            extra += 1;
        }
        // 良种按它在成年牲畜里的占比攒进度，全是良种时每两次产出多一件。
        let adults = self.pen.adults(species);
        let good = self.pedigree(species).min(adults);
        if good > 0 {
            let carry = self.trough.0.entry(carry_key(species)).or_default();
            *carry += good * 1_000 / adults;
            if *carry >= 2_000 {
                *carry -= 2_000;
                extra += 1;
            }
        }
        extra
    }

    /// 记一头新生幼崽。
    pub(crate) fn note_birth(&mut self, species: u16) {
        if self.tally(RICH) >= PEDIGREE_NEEDS_MICRO {
            *self.trough.0.entry(pedigree_key(species)).or_default() += 1;
        }
    }
}
