//! 模块护甲：穿上护甲胚后，拿甲片、衬里、扣件、改装件点它装进去；装齐前没有防护。
//! 能装什么、数值多少按 `mw_gear::tools_modular_armor_later`，这里只管物品数据与背包。
//!
//! 装齐后拿同材料的一片甲片点它是修补。部件装上后不拆。

use crate::{ArmorSlot, ArmorSpec, ArmorStats, ItemRegistry, ItemStack, PlayerInv, ARMOR_WEAR_KEY};
use mw_gear::tools_accessory_slots::{
    Loadout, SlotKind, Trinket, CLASS_BREATH, CLASS_FALL, CLASS_FIRE, CLASS_SPEED,
};
use mw_gear::tools_modular_armor_later::{
    frame_slot, ArmorMod, Worn, SET_BONUS_WEAR_REDUCTION_PERCENT,
};

/// 物品数据里已装部件的键，内容是逗号分隔的物品名。
pub const ARMOR_PARTS_KEY: &str = "armor.parts";

impl ItemRegistry {
    /// 这一堆是护甲胚时，它装了哪些部件。
    pub fn modular_armor(&self, stack: ItemStack) -> Option<Worn> {
        let slot = frame_slot(&self.get(stack.item).key)?;
        let data = self
            .entry(stack, ARMOR_PARTS_KEY)
            .and_then(|b| String::from_utf8(b).ok())
            .unwrap_or_default();
        Some(Worn::from_parts(slot, data.split(',')))
    }

    /// 这一堆实际的护甲规格：护甲胚按装的部件算，没装齐返回 `None`；其他物品取定义。
    pub fn armor_spec(&self, stack: ItemStack) -> Option<ArmorSpec> {
        let base = self.get(stack.item).armor?;
        let Some(worn) = self.modular_armor(stack) else {
            return Some(base);
        };
        let guard = worn.guard()?;
        Some(ArmorSpec {
            slot: base.slot,
            defense: guard.defense,
            toughness: guard.toughness,
            knockback_resistance_permille: guard.knockback_permille,
            max_durability: guard.durability,
        })
    }
}

impl PlayerInv {
    fn worn_modular<'a>(&'a self, reg: &'a ItemRegistry) -> impl Iterator<Item = Worn> + 'a {
        self.armor
            .slots()
            .iter()
            .flatten()
            .filter_map(|s| reg.modular_armor(*s))
    }

    /// 光标上是能装到第 `slot` 护甲格上的部件（或修补用的甲片）时处理掉并返回 `true`。
    pub(crate) fn install_armor_part(&mut self, reg: &ItemRegistry, slot: usize) -> bool {
        let (Some(held), Some(stack)) = (self.cursor.0, self.armor.get(slot)) else {
            return false;
        };
        let Some(mut worn) = reg.modular_armor(stack) else {
            return false;
        };
        let part = &reg.get(held.item).key;
        let (next, used) = match worn.install(part, held.count) {
            Some(used) => {
                let data = worn.parts().join(",").into_bytes();
                (reg.with_entry(stack, ARMOR_PARTS_KEY, Some(data)), used)
            }
            None => match mended(reg, stack, &worn, part) {
                Some(next) => (next, 1),
                None => return false,
            },
        };
        self.armor.set(slot, Some(next));
        self.cursor.0 = (held.count > used).then(|| held.with_count(held.count - used));
        true
    }

    /// 身上护甲挨一下该扣的耐久：凑齐四件同一种甲片时少扣两成。
    pub fn armor_hit_wear(&self, reg: &ItemRegistry, raw_damage: u32) -> u32 {
        let wear = ArmorStats::durability_wear(raw_damage);
        let plates: Vec<_> = self
            .worn_modular(reg)
            .filter(|w| w.guard().is_some())
            .filter_map(|w| w.plate)
            .collect();
        if plates.len() == ArmorSlot::Boots as usize + 1 && plates.iter().all(|p| *p == plates[0]) {
            (wear * (100 - SET_BONUS_WEAR_REDUCTION_PERCENT)).div_ceil(100)
        } else {
            wear
        }
    }

    /// 身上有没有装了助跳改装件的护甲。
    pub fn armor_steps_up(&self, reg: &ItemRegistry) -> bool {
        self.worn_modular(reg)
            .any(|w| w.mods.contains(&ArmorMod::Step))
    }

    /// 模块护甲的移速与改装件效果并进 `out`。
    pub(crate) fn add_armor_effects(&self, reg: &ItemRegistry, out: &mut Loadout) {
        let mut add = |class: &str, value: u32| {
            out.build_in(Trinket {
                id: format!("armor:{class}"),
                slot: SlotKind::Charm,
                class: class.to_owned(),
                value,
            });
        };
        let mut speed = 0;
        for worn in self.worn_modular(reg) {
            speed += worn.guard().map_or(0, |g| g.speed_pct);
            for m in &worn.mods {
                match m {
                    ArmorMod::Step => {}
                    ArmorMod::Fireproof => add(CLASS_FIRE, 60),
                    ArmorMod::Featherfall => add(CLASS_FALL, 50),
                    ArmorMod::Breath => add(CLASS_BREATH, 300),
                }
            }
        }
        if speed > 0 {
            add(CLASS_SPEED, speed);
        }
    }
}

/// 拿装着的那种甲片点装齐的护甲：修回一片甲片分到的耐久。
fn mended(reg: &ItemRegistry, stack: ItemStack, worn: &Worn, part: &str) -> Option<ItemStack> {
    let guard = worn.guard()?;
    let short = |k: &str| k.strip_prefix("base:").unwrap_or(k).to_owned();
    let plate = short(&worn.plate?.plate_id(worn.slot));
    let wear = reg.armor_wear(stack);
    if short(part) != plate || wear == 0 {
        return None;
    }
    let left = wear.saturating_sub(guard.durability.div_ceil(worn.slot.plate_count()));
    let value = (left > 0).then(|| left.to_le_bytes().to_vec());
    Some(reg.with_entry(stack, ARMOR_WEAR_KEY, value))
}
