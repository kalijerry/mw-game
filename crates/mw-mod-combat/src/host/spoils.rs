//! 敌怪倒下掉什么：分区掉落表加种类专属物，近战、弓弩、爆炸、窒息和守卫设施都走这里。

use super::{
    BONE_ITEM, MOB_ARCHER_KIND, MOB_SHOCKER_KIND, MOB_WANDERER_KIND, SHOCK_POWDER_COUNT,
    SHOCK_POWDER_ITEM,
};
use mw_combat::tools_hostile_fauna_later::mob_drops;

/// 掉落表里标“少量”的物品每只掉一份的百分比（待平衡）。
pub const FEW_DROP_PERCENT: u64 = 25;

/// 编号为 `id`、种类为 `kind` 的敌怪倒下时的掉落。`bones` 是结算给出的骨头数（精英两份），
/// 为 0 表示这只什么都不掉（瞬移幼体、首领）。同一只的结果固定，重放不会改变。
pub fn mob_spoils(kind: &str, id: u64, bones: u32) -> Vec<(&'static str, u32)> {
    if bones == 0 {
        return Vec::new();
    }
    let mut out = vec![(BONE_ITEM, bones)];
    if kind == MOB_SHOCKER_KIND {
        out.push((SHOCK_POWDER_ITEM, SHOCK_POWDER_COUNT));
    }
    // 洞穴敌怪直接使用掉落表的基础种类，只有远程行者需要映射。
    let base = if kind == MOB_ARCHER_KIND {
        MOB_WANDERER_KIND
    } else {
        kind
    };
    // 乘法散列取高位：相邻编号的结果不成规律。
    let roll = (id.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32) % 100;
    for drop in mob_drops(base) {
        let item = drop.item.strip_prefix("base:").unwrap_or(drop.item);
        if item != BONE_ITEM && (!drop.few || roll < FEW_DROP_PERCENT) {
            out.push((item, 1));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_drops_its_own_things() {
        let of = |kind, id| mob_spoils(kind, id, 1);
        assert!(of(MOB_SHOCKER_KIND, 1).contains(&(SHOCK_POWDER_ITEM, SHOCK_POWDER_COUNT)));
        assert!(mob_spoils(MOB_SHOCKER_KIND, 1, 0).is_empty());
        for kind in [MOB_WANDERER_KIND, MOB_ARCHER_KIND] {
            let hides = (0..1_000)
                .filter(|&id| of(kind, id).contains(&("hide", 1)))
                .count();
            assert!((180..320).contains(&hides), "{kind} {hides}");
        }
    }
}
