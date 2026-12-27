//! 工装的改装件：拿着改装件点身上的工装装进去，效果并进饰品栏的查询。
//! 装什么、装几个按 `mw-gear::magic_fiber_weaving_equipment`；装上后不能拆。

use crate::{ItemRegistry, ItemStack, PlayerInv};
use mw_gear::magic_fiber_weaving_equipment::{can_install, WORK_MODULES};
use mw_gear::tools_accessory_slots::{Loadout, SlotKind, Trinket};

/// 物品数据里已装改装件的键，内容是逗号分隔的物品名。
pub const WORK_MODS_KEY: &str = "work.mods";

fn short(key: &str) -> &str {
    key.strip_prefix("base:").unwrap_or(key)
}

impl ItemRegistry {
    /// 这件东西上已装的改装件物品名。
    pub fn work_modules(&self, stack: ItemStack) -> Vec<String> {
        self.entry(stack, WORK_MODS_KEY)
            .and_then(|b| String::from_utf8(b).ok())
            .map(|s| s.split(',').map(str::to_owned).collect())
            .unwrap_or_default()
    }
}

impl PlayerInv {
    /// 光标上是改装件、第 `slot` 护甲格是还装得下的工装时装上一个并返回 `true`。
    pub(crate) fn install_work_module(&mut self, reg: &ItemRegistry, slot: usize) -> bool {
        let (Some(held), Some(worn)) = (self.cursor.0, self.armor.get(slot)) else {
            return false;
        };
        let key = short(&reg.get(worn.item).key);
        let suit = key == mw_gear::field_gear::SUIT;
        if !suit && !key.starts_with("work_") {
            return false;
        }
        let module = short(&reg.get(held.item).key).to_owned();
        let mut installed = reg.work_modules(worn);
        let names: Vec<&str> = installed.iter().map(String::as_str).collect();
        let fits = if suit {
            mw_gear::field_gear::accepts(&names, &module)
        } else {
            can_install(&names, &module)
        };
        if !fits {
            return false;
        }
        installed.push(module);
        let data = installed.join(",").into_bytes();
        self.armor
            .set(slot, Some(reg.with_entry(worn, WORK_MODS_KEY, Some(data))));
        self.cursor.0 = (held.count > 1).then(|| held.with_count(held.count - 1));
        true
    }

    /// 身上工装里改装件的效果并进 `out`。
    pub(crate) fn add_work_modules(&self, reg: &ItemRegistry, out: &mut Loadout) {
        for stack in self.armor.slots().iter().flatten() {
            for name in reg.work_modules(*stack) {
                if let Some(&(_, class, value)) = WORK_MODULES.iter().find(|m| m.0 == name) {
                    out.build_in(Trinket {
                        id: format!("base:{name}"),
                        slot: SlotKind::Charm,
                        class: class.to_owned(),
                        value,
                    });
                }
            }
        }
    }
}
