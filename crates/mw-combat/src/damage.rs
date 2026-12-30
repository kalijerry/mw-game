//! 盾牌格挡与护甲减伤的顺序结算。

use crate::Shield;

/// 护甲减伤接口。
pub trait Armor {
    /// 返回经护甲减免后仍需承受的整数伤害。
    fn reduce(&self, dmg: u32) -> u32;
}
/// 无护甲实现：原样透传全部伤害。
pub struct NoArmor;
impl Armor for NoArmor {
    fn reduce(&self, dmg: u32) -> u32 {
        dmg
    }
}
/// 单次受击经格挡与护甲结算后的分项结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resolved {
    /// 被盾牌格挡的伤害。
    pub blocked: u32,
    /// 被护甲减免的伤害。
    pub armor_reduced: u32,
    /// 实际承受的最终伤害。
    pub taken: u32,
}
/// 先结算盾牌格挡，再将剩余伤害交给护甲减免。
pub fn resolve(
    shield: Option<&mut Shield>,
    armor: &dyn Armor,
    dmg: u32,
    facing: (i32, i32),
    from: (i32, i32),
    now_ms: u64,
) -> Resolved {
    let blocked = shield.map_or(0, |s| s.block(dmg, facing, from, now_ms).blocked);
    let passed = dmg - blocked;
    let taken = armor.reduce(passed).min(passed);
    Resolved {
        blocked,
        armor_reduced: passed - taken,
        taken,
    }
}
