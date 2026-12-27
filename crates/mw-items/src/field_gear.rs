//! 野外装备走现有背包、饰品和护甲读数。手持效果换手即止，动力服改装件随甲存档。

use crate::{ItemRegistry, PlayerInv};
use mw_gear::field_gear::{BATTERY, DRILL, MEDKIT, SUIT};
use mw_gear::tools_accessory_slots::{
    Loadout, SlotKind, Trinket, CLASS_BREATH, CLASS_DIG, CLASS_FALL, CLASS_NIGHT, CLASS_NOURISH,
    CLASS_REACH, CLASS_SHIELD,
};

impl PlayerInv {
    pub(crate) fn add_field_gear(&self, reg: &ItemRegistry, out: &mut Loadout) {
        let mut add = |key: &str, class: &str, value| {
            out.build_in(Trinket {
                id: format!("base:{key}"),
                slot: SlotKind::Charm,
                class: class.into(),
                value,
            });
        };
        if let Some(stack) = self.off_held() {
            let key = reg.get(stack.item).key.as_str();
            match key {
                "field_bedroll" => add(key, CLASS_FALL, 50),
                "pack_hose" if self.back.get(0).is_some() => add(key, CLASS_BREATH, 300),
                "holo_glasses" => {
                    add(key, CLASS_NIGHT, 8);
                    add(key, CLASS_REACH, 1);
                }
                _ => {}
            }
        }
        let Some(chest) = self.armor.get(1).filter(|s| reg.get(s.item).key == SUIT) else {
            return;
        };
        let parts = reg.work_modules(chest);
        let has = |part: &str| parts.iter().any(|p| p == part);
        if has(BATTERY) {
            add(SUIT, CLASS_SHIELD, 1);
            if has(DRILL) {
                add(DRILL, CLASS_DIG, 30);
                add(DRILL, CLASS_REACH, 2);
            }
            if has(MEDKIT) {
                add(MEDKIT, CLASS_NOURISH, 1);
            }
        }
    }
}
