//! 部件装进工具胚、护甲胚时上报 `gear:install/<类别>` 和 `gear:install/<部件名>`。
//!
//! 只认“胚上多了这件、散件也少了这件”：从箱子里拿回装好的工具或护甲不算。

use crate::authority::state::AuthorityState;
use mw_items::{ItemRegistry, PlayerInv};
use mw_session::PlayerId;
use std::collections::BTreeMap;

/// 身上已装进胚的部件和散着的物品各有多少。
#[derive(Default)]
pub(in crate::authority) struct Parts {
    installed: BTreeMap<String, u32>,
    loose: BTreeMap<String, u32>,
}

/// 玩家现在的样子。
pub(super) fn snapshot(st: &AuthorityState, player: PlayerId) -> Parts {
    let core = st.players.core(player);
    core.map(|c| count(c.active(), st.players.registry()))
        .unwrap_or_default()
}

fn count(inv: &PlayerInv, reg: &ItemRegistry) -> Parts {
    let mut out = Parts::default();
    let slots = [&inv.inv, &inv.pack, &inv.off, &inv.grid, &inv.armor];
    let stacks = slots.iter().flat_map(|i| i.slots().iter().flatten());
    for stack in stacks.chain(inv.cursor.0.iter()) {
        *out.loose
            .entry(reg.get(stack.item).key.clone())
            .or_insert(0) += stack.count;
        let tool = reg.modular_tool(*stack).map(|h| h.parts());
        let armor = reg.modular_armor(*stack).map(|w| w.parts());
        for part in tool.into_iter().chain(armor).flatten() {
            *out.installed.entry(part).or_insert(0) += stack.count;
        }
    }
    out
}

/// 部件属于哪一类。
fn category(part: &str) -> Option<&'static str> {
    const KINDS: [(&str, &str); 6] = [
        ("blade_mattock_", "mattock_blade"),
        ("blade_cleaver_", "cleaver_blade"),
        ("plate_", "plate"),
        ("lining_", "lining"),
        ("fastener_", "fastener"),
        ("armor_mod_", "mod"),
    ];
    let found = KINDS.iter().find(|(prefix, _)| part.starts_with(prefix));
    found.map(|(_, kind)| *kind)
}

/// 这次新装上的部件该记的计数，每装一件各记一次。
pub(super) fn signals(before: &Parts, after: &Parts) -> Vec<String> {
    let of = |map: &BTreeMap<String, u32>, key: &str| map.get(key).copied().unwrap_or(0);
    let mut out = Vec::new();
    for (part, &now) in &after.installed {
        let gained = now.saturating_sub(of(&before.installed, part));
        let used = of(&before.loose, part).saturating_sub(of(&after.loose, part));
        let Some(kind) = category(part) else {
            continue;
        };
        for _ in 0..gained.min(used) {
            out.push(format!("gear:install/{kind}"));
            out.push(format!("gear:install/{part}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{signals, Parts};

    fn parts(installed: &[(&str, u32)], loose: &[(&str, u32)]) -> Parts {
        let map = |list: &[(&str, u32)]| list.iter().map(|(k, n)| ((*k).to_owned(), *n)).collect();
        Parts {
            installed: map(installed),
            loose: map(loose),
        }
    }

    #[test]
    fn only_parts_taken_from_loose_stock_count() {
        let had = parts(&[], &[("armor_mod_step", 1)]);
        let done = parts(&[("armor_mod_step", 1)], &[]);
        let want = ["gear:install/mod", "gear:install/armor_mod_step"];
        assert_eq!(signals(&had, &done), want);
        // 装好的胚从箱子里拿回来，散件没有变少。
        assert!(signals(&parts(&[], &[]), &done).is_empty());
        // 扔掉散件不算装上。
        assert!(signals(&had, &parts(&[], &[])).is_empty());
    }

    #[test]
    fn a_click_on_worn_armour_reports_the_plate() {
        use mw_items::{ItemStack, PlayerInv};
        let mut ordered = mw_packs::builtin().manifests();
        ordered.extend(mw_packs::Edition::Light.manifest());
        let plan = mw_runtime::PackPlan { ordered };
        let (reg, _) = crate::authority::pack_wire::build(&plan).unwrap();
        let stack = |key: &str| ItemStack::new(reg.id(key).unwrap(), 1);
        let mut inv = PlayerInv::new();
        inv.armor.set(1, Some(stack("armor_chest")));
        inv.cursor.0 = Some(stack("plate_chest_leather").with_count(4));

        let had = super::count(&inv, &reg);
        inv.click_armor(&reg, 1);
        let want = ["gear:install/plate", "gear:install/plate_chest_leather"];
        assert_eq!(signals(&had, &super::count(&inv, &reg)), want);
    }
}
