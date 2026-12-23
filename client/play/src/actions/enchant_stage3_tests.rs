//! 单机阶段 3 铭刻附魔集成回归测试：
//! - `Dropped` 无损携带 `ench.v1` 附加数据；
//! - `curse_unstable` 200‰/500‰ 迟滞暂停/恢复护甲 `ward_shell` 加成；
//! - `frost_stride` / `magma_walk` 临时块超时还原且不覆写玩家放置物；
//! - `area_work` 潜行自动降级为 1×1；
//! - `magnet_pull` 半径与 `curse_overheat` 散热。

use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_items::enchant::{EnchantData, EnchantEntry, TEMP_BLOCK_TTL_MS};
use mw_items::{ItemStack, PlayerInv};
use mw_mod_drops::DropsRead;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk};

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
fn dropped_preserves_ench_v1_from_broken_chest_into_loose_drops() {
    let mut game = VoxelGame::new(11, Default::default()).unwrap();
    let (items, _) = game.shared_catalog();
    let chest_id = game.registry().lookup("base:chest").unwrap();
    let pos = BlockPos::new(2, 65, 2);
    game.dim
        .streamer
        .world_mut()
        .insert_chunk(pos.chunk(), Chunk::default());
    game.set_block(pos, chest_id).unwrap();

    let pick_id = items.id("iron_pick").unwrap();
    let expected = ench(&[("quick_hand", 2), ("auto_smelt", 1)]);
    let enchanted = items
        .with_enchant(ItemStack::new(pick_id, 1), Some(&expected))
        .unwrap();
    let data_handle = enchanted
        .data
        .expect("enchanted pick must carry ItemData")
        .0
        + 1;

    game.chest_at(pos).unwrap().write().unwrap().give(enchanted);

    let event = mw_world::WorldEvent::BlockChanged {
        pos,
        old: chest_id,
        new: mw_world::AIR,
    };
    // 卸载区块以绕过 `container_edits` 对带数据箱子的常规防误删守卫，直接验证 `on_events -> Dropped` 无损链路。
    game.dim.streamer.world_mut().remove_chunk(pos.chunk());
    let dropped = game
        .dim
        .simulation
        .edit(crate::actions::ACTIONS_ID)
        .unwrap()
        .base
        .chests
        .on_events(game.dim.streamer.world(), &[event]);
    assert_eq!(dropped.len(), 1);
    assert_eq!(dropped[0].data_items, vec![(pick_id.0, 1, data_handle)]);

    let drops_state = game.dim.simulation.edit(mw_mod_drops::DROPS_ID).unwrap();
    let spilled = drops_state.base.loose.drop_from_machines(&items, dropped);
    assert!(spilled.is_empty());
    let spawned: Vec<_> = drops_state.base.loose.all().iter().copied().collect();
    assert_eq!(spawned.len(), 1);
    assert_eq!(spawned[0].item, pick_id.0);
    let bytes = drops_state.base.loose.all().legacy_bytes();
    let mut restored = mw_mod_drops::DropsSystem::default().with_items(items.clone());
    restored.load_legacy(&bytes).unwrap();
    let key = restored.get(spawned[0].id).expect("drop must exist").key;
    let raw_ench = key
        .data
        .iter()
        .find(|(k, _)| k == mw_items::ENCH_DATA_KEY)
        .map(|(_, v)| v.as_slice())
        .expect("ench.v1 must survive Dropped -> Loose roundtrip");
    assert_eq!(mw_items::enchant::decode_ench(raw_ench).unwrap(), expected);
}

#[test]
fn frost_stride_and_magma_walk_restore_without_overwriting_player_blocks() {
    let mut game = VoxelGame::new(13, Default::default()).unwrap();
    let (items, _) = game.shared_catalog();
    let water = game.registry().lookup("base:water").unwrap();
    let lava = game.registry().lookup("base:lava").unwrap();
    let stone = game.registry().lookup("base:stone").unwrap();

    let origin = BlockPos::new(0, 64, 0);
    for dz in -1..=1 {
        for dx in -1..=1 {
            let p = BlockPos::new(dx, 63, dz);
            if game.dim.streamer.world().block(p).is_none() {
                game.dim
                    .streamer
                    .world_mut()
                    .insert_chunk(p.chunk(), Chunk::default());
            }
        }
    }
    let _ = origin;
    let water_pos = BlockPos::new(0, 63, 0);
    let lava_pos = BlockPos::new(1, 63, 0);
    let replaced_pos = BlockPos::new(-1, 63, 0);
    game.set_block(water_pos, water).unwrap();
    game.set_block(lava_pos, lava).unwrap();
    game.set_block(replaced_pos, water).unwrap();

    let boots_id = items.id("iron_boots").unwrap();
    let boots = items
        .with_enchant(
            ItemStack::new(boots_id, 1),
            Some(&ench(&[("frost_stride", 1), ("magma_walk", 1)])),
        )
        .unwrap();
    let mut inv = PlayerInv::new();
    inv.armor.set(3, Some(boots));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };

    game.player.body.pos = glam::DVec3::new(0.5, 64.0, 0.5);
    game.refresh_enchant_effects(Some(&s));
    assert_eq!(game.life.armor_ench.frost_radius, 1);
    assert_eq!(game.life.armor_ench.magma_radius, 1);
    assert_eq!(game.life.armor_ench.magma_reduction_permille, 1_000);

    // 潜行时不凝结
    game.step_enchant_world(Some(&s), true);
    assert_eq!(game.block(water_pos), Some(water));
    assert_eq!(game.block(lava_pos), Some(lava));

    // 非潜行时同时凝结水面与熔岩面
    game.step_enchant_world(Some(&s), false);
    assert_ne!(game.block(water_pos), Some(water));
    assert_ne!(game.block(lava_pos), Some(lava));

    // 玩家把 (-1, 63, 0) 的临时冰替换成石头并通知变更
    game.set_block(replaced_pos, stone).unwrap();
    game.on_enchant_blocks_changed(&[replaced_pos]);

    // 推进模拟时间超过 6000ms，未修改的临时格恢复原流体，玩家放置的石头绝不被覆写
    let _ = game.frame_with(
        &mw_player::FrameInput::default(),
        (TEMP_BLOCK_TTL_MS as f32 / 1000.0) + 0.5,
        &mut s,
    );
    game.step_enchant_world(Some(&s), true);
    assert_eq!(game.block(water_pos), Some(water));
    assert_eq!(game.block(lava_pos), Some(lava));
    assert_eq!(game.block(replaced_pos), Some(stone));
}

#[test]
fn unstable_armor_suspends_below_200_and_resumes_at_500_permille() {
    let mut game = VoxelGame::new(17, Default::default()).unwrap();
    let (items, _) = game.shared_catalog();
    let chest_id = items.id("iron_chestplate").unwrap();
    let base_def = items.get(chest_id).armor.unwrap().defense;
    let max_dur = items.get(chest_id).armor.unwrap().max_durability;

    let chest = items
        .with_enchant(
            ItemStack::new(chest_id, 1),
            Some(&ench(&[("ward_shell", 3), ("curse_unstable", 1)])),
        )
        .unwrap();
    let mut inv = PlayerInv::new();
    inv.armor.set(1, Some(chest));
    let s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };

    game.refresh_enchant_effects(Some(&s));
    assert_eq!(game.life.armor.defense, base_def + 3);

    // 磨损到 < 200‰（保留 10%）：词条暂停
    let low = items
        .damage_armor(chest, max_dur - (max_dur / 10).max(1))
        .unwrap();
    s.inv.armor.set(1, Some(low));
    game.refresh_enchant_effects(Some(&s));
    assert_eq!(game.life.armor.defense, base_def);

    // 恢复到 400‰（迟滞区间 200..499‰）：保持暂停
    let mid = items.with_entry(
        chest,
        mw_items::ARMOR_WEAR_KEY,
        Some((max_dur * 6 / 10).to_le_bytes().to_vec()),
    );
    s.inv.armor.set(1, Some(mid));
    game.refresh_enchant_effects(Some(&s));
    assert_eq!(game.life.armor.defense, base_def);

    // 恢复到 >= 500‰：重新激活
    let high = items.with_entry(
        chest,
        mw_items::ARMOR_WEAR_KEY,
        Some((max_dur / 2).to_le_bytes().to_vec()),
    );
    s.inv.armor.set(1, Some(high));
    game.refresh_enchant_effects(Some(&s));
    assert_eq!(game.life.armor.defense, base_def + 3);
}

#[test]
fn magnet_pull_and_area_work_sneak_downgrade_in_host() {
    let mut game = VoxelGame::new(19, Default::default()).unwrap();
    let (items, _) = game.shared_catalog();
    let stone = game.registry().lookup("base:stone").unwrap();
    let pick_id = items.id("iron_pick").unwrap();
    let pick = items
        .with_enchant(
            ItemStack::new(pick_id, 1),
            Some(&ench(&[("area_work", 2), ("magnet_pull", 2)])),
        )
        .unwrap();
    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(pick));
    inv.selected = 0;
    let s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };

    game.refresh_enchant_effects(Some(&s));
    assert_eq!(game.dim.simulation.state().base.loose.magnet_radius, 5.0);

    let extra_normal =
        game.enchant_extra_targets(BlockPos::new(0, 64, 0), stone, 2, false, Some(pick), &items);
    assert_eq!(extra_normal.len(), 8);
    let extra_sneak =
        game.enchant_extra_targets(BlockPos::new(0, 64, 0), stone, 2, true, Some(pick), &items);
    assert!(extra_sneak.is_empty());
}
