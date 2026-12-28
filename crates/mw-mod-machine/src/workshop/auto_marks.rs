//! 自动选料的标记：默认配方优先做，手动配方从不自动做，有的工位整台都要先选配方。
use std::collections::BTreeSet;

/// 整台都不按料自动选配方的工位：玩家（或下单的自动化）指定做什么才开工。锻砧、装配机和
/// 装配线上的配方大多共用料。别的机器只在投的料能做出几种东西时要先选，见 `choices/rivals`。
pub(super) const PICK_FIRST: &[&str] = &[
    "base:anvil",
    "base:assembler",
    "base:assembler_t2",
    "base:assembler_t3",
    "base:assembler_t4",
    "base:assembler_t5",
    "base:assembler_t6",
    "base:assembler_t7",
    "base:assembler_t8",
    "base:assembly_line_controller_t3",
    "base:assembly_line_controller_t4",
    "base:assembly_line_controller_t5",
    "base:assembly_line_controller_t6",
    "base:assembly_line_controller_t7",
];

/// 默认配方的编号：输出物品命中 `mw_content::DefaultRecipes` 的配方，编号即配方表序号。
pub(super) fn default_ids(
    items: &mw_items::ItemRegistry,
    recipes: &mw_items::RecipeRegistry,
) -> Result<BTreeSet<u32>, String> {
    let marks = mw_content::DefaultRecipes::builtin()?;
    Ok(recipes
        .all()
        .iter()
        .enumerate()
        .filter(|(_, r)| marks.is_default_output(&items.get(r.output.item).key))
        .map(|(i, _)| i as u32)
        .collect())
}

/// 只在手动指定时才做的配方。熔星炉部件的配料是铁板、玻璃、石头这些常用料，参与自动选择
/// 会在别的配方配料到齐之前把料吃掉。
pub(super) fn manual_ids(recipes: &mw_items::RecipeRegistry) -> BTreeSet<u32> {
    let forge: BTreeSet<String> = mw_content::endgame_forge_recipes::forge_recipes()
        .iter()
        .filter_map(|r| r["id"].as_str().map(str::to_owned))
        .collect();
    recipes
        .all()
        .iter()
        .enumerate()
        .filter(|(_, r)| forge.contains(&r.id))
        .map(|(i, _)| i as u32)
        .collect()
}
