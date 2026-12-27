//! 界鸣片在工作台上分流为采矿和防护装备。
use mw_items::{Grid, ItemStack};

#[test]
fn forge_both_equipment_branches_from_drops() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    let stack = |key: &str| ItemStack::new(items.id(key).unwrap(), 1);
    let craft = |inputs: &[ItemStack]| {
        let mut grid = Grid::new(3, 3);
        for (i, input) in inputs.iter().enumerate() {
            grid.cells.set(i, Some(*input));
        }
        let out = grid.craft_once(&items, &recipes).unwrap();
        assert!(grid.craft_once(&items, &recipes).is_none());
        out
    };
    let iron = stack("iron_ingot");
    let plate = || craft(&[stack("echo_shard"), iron, stack("rift_dust")]);
    assert_eq!(plate(), stack("echo_plate"));
    let stick = stack("stick");
    let pick = craft(&[plate(), plate(), stack("deep_crystal"), stick, stick]);
    assert_eq!(pick, stack("echo_pick"));
    assert_eq!(items.get(pick.item).tool.unwrap().speed_pct, 1100);
    let chest = craft(&[plate(), plate(), plate(), plate(), iron, iron]);
    assert_eq!(chest, stack("echo_chestplate"));
    assert_eq!(
        items
            .get(chest.item)
            .armor
            .unwrap()
            .knockback_resistance_permille,
        250
    );
}
