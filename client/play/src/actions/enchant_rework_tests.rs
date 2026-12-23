//! 阶段 3 返工端到端回归测试：
//! - `silk_shape` / `auto_smelt`（含 `MoltenMagnet`）改传 `BREAK_NO_DROP` 替换基础掉落，绝不双份产出；
//! - `Furnace::drop_data_items` 保留 `ench.v1` 且 `creative::discard_items` 清空 `data_items`。

use crate::actions::{Action, ACTIONS_ID};
use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_actions::BREAK_NO_DROP;
use mw_items::enchant::{EnchantData, EnchantEntry};
use mw_items::{ItemStack, Kind, PlayerInv, Recipe, RecipeRegistry};
use mw_world::{BlockPos, BlockRegistry, Chunk};
use std::sync::Arc;

fn ench(entries: &[(&str, u8)]) -> EnchantData {
    let mut d = EnchantData {
        version: 1,
        imprints_used: 0,
        entries: entries
            .iter()
            .map(|(id, lv)| EnchantEntry::new(*id, *lv))
            .collect(),
        trailing: Vec::new(),
    };
    d.sort_entries();
    d
}

#[test]
fn silk_shape_and_auto_smelt_replace_base_drop_without_duplication() {
    let mut game = VoxelGame::new(23, Default::default()).unwrap();
    let (items, _) = game.shared_catalog();
    let iron_ore = game.registry().lookup("base:ore_iron").unwrap();
    let pos = BlockPos::new(1, 65, 1);
    game.dim
        .streamer
        .world_mut()
        .insert_chunk(pos.chunk(), Chunk::default());
    game.set_block(pos, iron_ore).unwrap();

    let pick_id = items.id("iron_pick").unwrap();
    let silk_pick = items
        .with_enchant(
            ItemStack::new(pick_id, 1),
            Some(&ench(&[("silk_shape", 1)])),
        )
        .unwrap();
    let mut reqs = Vec::new();
    game.push_enchant_break_requests(
        pos,
        iron_ore,
        Some(silk_pick),
        false,
        false,
        false,
        None,
        Some(&items),
        true,
        &mut reqs,
    );
    assert_eq!(reqs.len(), 1);
    assert!(matches!(
        reqs[0].action,
        Action::Break {
            face: BREAK_NO_DROP,
            ..
        }
    ));
    assert!(game
        .dim
        .simulation
        .state()
        .actions
        .ench
        .replace_drops
        .contains(&pos));
    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(silk_pick));
    inv.selected = 0;
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let mut notices = Vec::new();
    game.settle_enchant_break(pos, iron_ore, Some(silk_pick), Some(&mut s), &mut notices);
    let drop_count: u32 = game
        .dim
        .simulation
        .state()
        .base
        .loose
        .all()
        .iter()
        .map(|d| d.count)
        .sum();
    assert_eq!(drop_count, 1, "silk_shape 应仅产出一份原方块");

    let raw_key = game
        .bindings
        .drop_of(iron_ore)
        .map(|id| items.get(id).key.clone())
        .unwrap_or_else(|| "iron_ore".into());
    let smelt_out = items.id("iron_ingot").unwrap();
    let mut recipes = RecipeRegistry::default();
    recipes
        .add(Recipe {
            id: "test_iron_smelt".into(),
            station: "furnace".into(),
            kind: Kind::Process {
                inputs: vec![ItemStack::new(items.id(&raw_key).unwrap(), 1)],
                time_ms: 1_000,
                energy: 0,
            },
            output: ItemStack::new(smelt_out, 1),
        })
        .unwrap();
    game.dim.simulation.edit(ACTIONS_ID).unwrap().base.recipes = Arc::new(recipes);

    let molten_pick = items
        .with_enchant(
            ItemStack::new(pick_id, 1),
            Some(&ench(&[("auto_smelt", 1), ("magnet_pull", 1)])),
        )
        .unwrap();
    let pos2 = BlockPos::new(2, 65, 1);
    game.set_block(pos2, iron_ore).unwrap();
    let mut reqs2 = Vec::new();
    game.push_enchant_break_requests(
        pos2,
        iron_ore,
        Some(molten_pick),
        false,
        false,
        false,
        None,
        Some(&items),
        true,
        &mut reqs2,
    );
    assert!(matches!(
        reqs2[0].action,
        Action::Break {
            face: BREAK_NO_DROP,
            ..
        }
    ));
    let mut inv2 = PlayerInv::new();
    inv2.inv.set(0, Some(molten_pick));
    inv2.selected = 0;
    let mut s2 = Survival {
        inv: &mut inv2,
        items: &items,
        mode: Mode::Survival,
    };
    game.settle_enchant_break(
        pos2,
        iron_ore,
        Some(molten_pick),
        Some(&mut s2),
        &mut notices,
    );
    let in_bag: u32 = s2
        .inv
        .inv
        .slots()
        .iter()
        .flatten()
        .filter(|st| st.item == smelt_out)
        .map(|st| st.count)
        .sum();
    assert_eq!(in_bag, 1, "MoltenMagnet 应直接入包 1 份熔炼成品");
    let drop_count_after: u32 = game
        .dim
        .simulation
        .state()
        .base
        .loose
        .all()
        .iter()
        .map(|d| d.count)
        .sum();
    assert_eq!(drop_count_after, 1, "MoltenMagnet 不应额外生成地面掉落");
}

#[test]
fn furnace_drop_data_items_and_creative_discard_clear_data_items() {
    let game = VoxelGame::new(31, Default::default()).unwrap();
    let (items, _) = game.shared_catalog();
    let pick_id = items.id("iron_pick").unwrap();
    let expected = ench(&[("quick_hand", 3)]);
    let enchanted = items
        .with_enchant(ItemStack::new(pick_id, 1), Some(&expected))
        .unwrap();
    let handle = enchanted.data.unwrap().0 + 1;
    let mut furnace = crate::furnaces::Furnace::new();
    furnace.inputs[0] = Some(enchanted);
    assert!(furnace.drop_items().is_empty());
    assert_eq!(furnace.drop_data_items(), vec![(pick_id.0, 1, handle)]);

    let kept = crate::creative::discard_items(vec![crate::dropped::Dropped {
        pos: BlockPos::new(0, 64, 0),
        items: vec![(1, 2)],
        data_items: vec![(pick_id.0, 1, handle)],
        fluids: vec![(3, 500)],
    }]);
    assert_eq!(kept.len(), 1);
    assert!(kept[0].items.is_empty());
    assert!(kept[0].data_items.is_empty());
    assert_eq!(kept[0].fluids, vec![(3, 500)]);
}
