//! 机器窗口的配方选项：把配方的输入输出摆成按钮上的短名与悬停说明。

use mw_items::{Inventory, ItemId, ItemRegistry};
use mw_ui::i18n::{item_def_name, tr};
use mw_ui::machine_recipe::{RecipeOption, RecipePick};

/// 当前选定配方是否接收 `item`；未选定配方时返回 `None`。
pub fn recipe_allows(pick: Option<&RecipePick>, item: ItemId) -> Option<bool> {
    let pick = pick?;
    let opt = pick
        .current
        .and_then(|id| pick.options.iter().find(|o| o.id == id))?;
    Some(opt.inputs.iter().any(|&(id, _)| id == item))
}

/// 选定配方后，空的第 `slot` 个输入格应画的淡影物品。
///
/// 按配方原料顺序跳过输入格里已有的物品，再依次摆进空着的输入格，避免放错格位时重复提示。
pub fn input_ghost(
    slots: &Inventory,
    input_count: usize,
    pick: Option<&RecipePick>,
    slot: usize,
) -> Option<ItemId> {
    if slot >= input_count || slots.get(slot).is_some() {
        return None;
    }
    let pick = pick?;
    let opt = pick
        .current
        .and_then(|id| pick.options.iter().find(|o| o.id == id))?;
    let mut missing: Vec<ItemId> = Vec::new();
    for &(item, _) in &opt.inputs {
        let already = (0..input_count).any(|i| slots.get(i).is_some_and(|s| s.item == item));
        if !already && !missing.contains(&item) {
            missing.push(item);
        }
    }
    let empty_rank = (0..slot).filter(|&i| slots.get(i).is_none()).count();
    missing.get(empty_rank).copied()
}

/// 一批的流体进出：(流体键, 毫升)。
pub type RecipeFluids = (Vec<(String, u32)>, Vec<(String, u32)>);

/// 一条配方：编号、输入与产出（物品编号与件数）、流体进出。
pub type RecipeRow = (u32, Vec<(ItemId, u32)>, Vec<(ItemId, u32)>, RecipeFluids);

fn fluid_name(key: &str) -> String {
    let lang = format!("play.fluid.{key}");
    let name = tr(&lang);
    if name == lang {
        key.to_owned()
    } else {
        name
    }
}

fn list(items: &ItemRegistry, stacks: &[(ItemId, u32)], fluids: &[(String, u32)]) -> String {
    let named = |&(id, n): &(ItemId, u32)| format!("{} ×{n}", item_def_name(items.get(id)));
    let poured = |(key, n): &(String, u32)| format!("{} {n}", fluid_name(key));
    let all = stacks.iter().map(named).chain(fluids.iter().map(poured));
    all.collect::<Vec<_>>().join(" + ")
}

/// 由配方行建立选项；没有配方时为 `None`，窗口上就没有配方按钮。
///
/// 短名是主产物；只出流体的配方用流体名。几条配方主产物相同时，后面补上各自的流体出料。
pub fn recipe_pick(
    items: &ItemRegistry,
    rows: impl IntoIterator<Item = RecipeRow>,
    current: Option<u32>,
) -> Option<RecipePick> {
    let known = |v: &[(ItemId, u32)]| v.iter().all(|(id, _)| (id.0 as usize) < items.len());
    let mut fluid_tail = Vec::new();
    let mut options: Vec<_> = rows
        .into_iter()
        .filter(|(_, inputs, outputs, _)| known(inputs) && known(outputs))
        .map(|(id, inputs, outputs, (fluid_in, fluid_out))| {
            let item = outputs.first().map(|(o, _)| item_def_name(items.get(*o)));
            let fluid = fluid_out.first().map(|(key, _)| fluid_name(key));
            fluid_tail.push(fluid.clone().filter(|_| item.is_some()));
            RecipeOption {
                id,
                label: item.or(fluid).unwrap_or_else(|| format!("#{id}")),
                tip: format!(
                    "{} → {}",
                    list(items, &inputs, &fluid_in),
                    list(items, &outputs, &fluid_out)
                ),
                inputs,
                outputs,
                fluid_inputs: fluid_in,
                fluid_outputs: fluid_out,
            }
        })
        .collect();
    let labels: Vec<_> = options.iter().map(|o| o.label.clone()).collect();
    for (option, tail) in options.iter_mut().zip(fluid_tail) {
        if let Some(tail) = tail {
            if labels.iter().filter(|l| **l == option.label).count() > 1 {
                option.label = format!("{} · {tail}", option.label);
            }
        }
    }
    (!options.is_empty()).then_some(RecipePick {
        options,
        current,
        must_pick: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_the_main_product_and_tips_show_the_whole_recipe() {
        let items = ItemRegistry::from_json(
            r#"{"items":[{"key":"ingot","name":"锭","category":"other"},{"key":"gear","name":"齿轮","category":"other"}]}"#,
        )
        .unwrap();
        let (ingot, gear) = (items.id("ingot").unwrap(), items.id("gear").unwrap());
        let row = |id, i, o| (id, i, o, RecipeFluids::default());
        let one = row(3, vec![(ingot, 2)], vec![(gear, 1)]);
        let pick = recipe_pick(&items, [one], Some(3)).unwrap();
        assert_eq!(pick.options[0].label, "齿轮");
        assert_eq!(pick.options[0].tip, "锭 ×2 → 齿轮 ×1");
        assert_eq!(pick.current, Some(3));
        assert!(recipe_pick(&items, [], None).is_none());
        let unknown = row(1, vec![(ItemId(99), 1)], vec![]);
        assert!(recipe_pick(&items, [unknown], None).is_none());
    }

    #[test]
    fn fluid_recipes_are_named_after_what_they_pour_out() {
        let items =
            ItemRegistry::from_json(r#"{"items":[{"key":"slag","name":"渣","category":"other"}]}"#)
                .unwrap();
        let slag = items.id("slag").unwrap();
        let pour = |k: &str| vec![(k.to_owned(), 250)];
        let rows = [
            (100000, vec![], vec![], (pour("x_salt"), pour("x_acid"))),
            (2, vec![], vec![(slag, 1)], (vec![], pour("x_acid"))),
            (3, vec![], vec![(slag, 1)], (vec![], pour("x_gas"))),
        ];
        let pick = recipe_pick(&items, rows, None).unwrap();
        // 语言表里没有的流体键原样显示。
        assert_eq!(pick.options[0].label, "x_acid");
        assert_eq!(pick.options[0].tip, "x_salt 250 → x_acid 250");
        assert_eq!(pick.options[1].label, "渣 · x_acid");
        assert_eq!(pick.options[2].label, "渣 · x_gas");
    }
}
