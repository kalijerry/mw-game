//! 野外装备、工具、防护与自动修补在 `mw-play` 层的接线集成测试：
//! 覆盖穿戴效果接线、耐久/能量消耗与修复、非法/越界/锁定拒收、步长无关确定性及 64 位 `Coord` 远坐标。

use mw_items::armor::{ArmorStats, ARMOR_KINDS, ARMOR_SLOTS};
use mw_items::player_trinkets::TRINKET_SLOTS;
use mw_items::survival_qol::auto_repair::{
    apply_auto_repair, plan_auto_repair, repair_armor_stack, ConsumableSource, RepairPolicy,
    RepairSourceKind, RepairTier,
};
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_play::{default_items, Mode, PackConfig, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{coord, BlockPos, Chunk, ChunkPos, ChunkSource, Coord};
use std::sync::Arc;

const FAR_X: Coord = coord(1_000_000_003);
const FAR_Z: Coord = coord(-1_000_000_005);
fn far_pos(dx: Coord, y: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(FAR_X + dx, y, FAR_Z + dz)
}
fn st(items: &ItemRegistry, key: &str, count: u32) -> ItemStack {
    ItemStack::new(items.id(key).unwrap(), count)
}

struct Empty;
impl ChunkSource for Empty {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

fn open_far_remote(pos: BlockPos) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..Default::default()
    };
    let models = Default::default();
    let mut g = VoxelGame::open_remote(
        &models,
        Arc::new(Empty),
        glam::Vec3::ZERO,
        cfg,
        PackConfig::default(),
    )
    .unwrap();
    g.apply_remote_spawn_with_vel([pos.x as f64, pos.y as f64, pos.z as f64], [0.0; 3]);
    let c = pos.chunk();
    for i in 0..27i64 {
        let p = ChunkPos::new(c.x + i % 3 - 1, c.y + (i / 3) % 3 - 1, c.z + i / 9 - 1);
        g.apply_remote_chunk(p, Chunk::default());
    }
    assert!(g.remote_ready());
    g
}

fn step_survival(game: &mut VoxelGame, inv: &mut PlayerInv, reg: &ItemRegistry, dt: f32) {
    let mut s = Survival {
        inv,
        items: reg,
        mode: Mode::Survival,
    };
    let _ = game.frame_with(&FrameInput::default(), dt, &mut s);
}

#[cfg(feature = "factory")]
#[test]
fn powered_suit_modules_and_field_accessories_wire_into_play_effects() {
    let (reg, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&reg);

    inv.cursor.0 = Some(st(&reg, "suit_shield_chest_t4", 1));
    inv.click_armor(&reg, 1);
    assert!(inv.cursor.0.is_none());
    // 未装电池前拒绝安装钻头模块，光标物品须保留。
    inv.cursor.0 = Some(st(&reg, "suit_drill_t3", 1));
    inv.click_armor(&reg, 1);
    assert!(inv.cursor.0.is_some());

    for key in ["suit_battery_t3", "suit_drill_t3", "suit_medkit_t4"] {
        inv.cursor.0 = Some(st(&reg, key, 1));
        inv.click_armor(&reg, 1);
        assert!(inv.cursor.0.is_none(), "{key} 应当能装入动力胸甲");
    }
    let active = inv.loadout(&reg);
    assert!(active.shielded() && active.nourished());
    assert_eq!(active.dig_efficiency(100), 130);

    inv.off.set(0, Some(st(&reg, "field_bedroll", 1)));
    assert_eq!(inv.loadout(&reg).fall_damage(10), 5);
    let chest_bonus = inv.loadout(&reg).reach_bonus();
    inv.off.set(0, Some(st(&reg, "holo_glasses", 1)));
    assert_eq!(inv.loadout(&reg).reach_bonus(), chest_bonus.max(1));
    inv.off.set(0, Some(st(&reg, "pack_hose", 1)));
    assert_eq!(inv.loadout(&reg).breath_ms(1_000), 1_000);
    inv.back.set(0, Some(st(&reg, "pack_expedition", 1)));
    assert_eq!(inv.loadout(&reg).breath_ms(1_000), 3_000);

    let mut game = open_far_remote(far_pos(0, 64, 0));
    let (base_reach, base_mine) = (game.player().cfg.reach, game.player().cfg.mine_scale);
    step_survival(&mut game, &mut inv, &reg, 0.05);
    let expected_reach = base_reach + inv.loadout(&reg).reach_bonus() as f32;
    assert!((game.player().cfg.reach - expected_reach).abs() < 1e-4);
    assert!(game.player().cfg.mine_scale > base_mine);

    // 卸下胸甲后护盾失效，但已安装模块须随胸甲保留。
    inv.click_armor(&reg, 1);
    assert!(!inv.loadout(&reg).shielded());
    assert_eq!(reg.work_modules(inv.cursor.0.unwrap()).len(), 3);
    inv.off.set(0, Some(st(&reg, "holo_glasses", 1)));
    assert_eq!(inv.loadout(&reg).reach_bonus(), 1);
}

#[cfg(feature = "factory")]
#[test]
fn armor_and_trinket_slots_reject_invalid_oob_and_duplicate_gear() {
    let (reg, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&reg);
    let (chest, helm) = (
        st(&reg, "harmony_chest_t1", 1),
        st(&reg, "harmony_helmet_t1", 1),
    );
    let (stone, charm) = (st(&reg, "stone", 2), st(&reg, "charm_magnet", 1));

    // 越界护甲槽拒收。
    inv.cursor.0 = Some(chest);
    inv.click_armor(&reg, ARMOR_SLOTS);
    inv.click_armor(&reg, 99);
    assert_eq!(inv.cursor.0, Some(chest));
    // 部位不匹配拒收。
    assert!(!inv.armor_allows(&reg, 1, helm.item));
    inv.cursor.0 = Some(helm);
    inv.click_armor(&reg, 1);
    assert_eq!((inv.cursor.0, inv.armor.get(1)), (Some(helm), None));
    // 非护甲或堆叠数 > 1 的快速穿戴拒收。
    inv.inv.set(0, Some(stone));
    inv.inv.set(1, Some(st(&reg, "harmony_chest_t1", 2)));
    assert!(!inv.wear_armor(&reg, 0) && !inv.wear_armor(&reg, 1));
    assert!(inv.armor.get(1).is_none());
    // 非动力服/工装拒收改装模块。
    inv.cursor.0 = Some(chest);
    inv.click_armor(&reg, 1);
    inv.cursor.0 = Some(st(&reg, "suit_battery_t3", 1));
    inv.click_armor(&reg, 1);
    assert!(inv.cursor.0.is_some() && reg.work_modules(inv.armor.get(1).unwrap()).is_empty());

    // 越界饰品槽、槽类不符与同类重复佩戴拒收。
    inv.cursor.0 = Some(charm);
    inv.click_trinket(&reg, TRINKET_SLOTS);
    assert!(!inv.trinket_allows(&reg, 2, charm.item));
    inv.click_trinket(&reg, 2);
    assert_eq!(inv.cursor.0, Some(charm));
    assert!(inv.trinket_allows(&reg, 5, charm.item));
    inv.click_trinket(&reg, 5);
    assert!(inv.cursor.0.is_none() && !inv.trinket_allows(&reg, 2, charm.item));
}

#[test]
fn tool_and_armor_durability_wear_break_and_repair_rules() {
    let (reg, _) = default_items().unwrap();
    let (stone, pick) = (st(&reg, "stone", 1), st(&reg, "wooden_pick", 1));
    let max_tool = reg.tool_durability(pick).unwrap().1;
    assert_eq!(reg.damage_tool(stone, 5), Some(stone));
    assert_eq!(reg.repair_tool(stone, 5), stone);
    let worn = reg.damage_tool(pick, 7).unwrap();
    assert_eq!(reg.tool_wear(worn), 7);
    assert_eq!(reg.tool_durability(worn), Some((max_tool - 7, max_tool)));
    assert_eq!(reg.tool_wear(reg.repair_tool(worn, 3)), 4);
    assert_eq!(reg.tool_wear(reg.repair_tool(worn, 99)), 0);
    assert!(reg.damage_tool(pick, max_tool).is_none());

    let aid = reg.ids().find(|&id| reg.get(id).armor.is_some()).unwrap();
    let armor = ItemStack::new(aid, 1);
    let spec = reg.armor_spec(armor).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&reg);
    inv.inv.set(0, Some(armor));
    assert!(inv.wear_armor(&reg, 0));
    let stats = inv.armor_stats(&reg);
    assert_eq!(stats.defense, spec.defense);
    assert!(stats.reduce_damage(20) <= 20);
    let slot = ARMOR_KINDS.iter().position(|&k| k == spec.slot).unwrap();
    assert_eq!(inv.damage_worn_armor(&reg, 20), 0);
    let after = inv.armor.get(slot).unwrap();
    assert_eq!(reg.armor_wear(after), ArmorStats::durability_wear(20));
    assert_eq!(reg.armor_wear(repair_armor_stack(&reg, after, 999)), 0);
    assert_eq!(repair_armor_stack(&reg, after, 0), after);
    assert_eq!(repair_armor_stack(&reg, stone, 10), stone);
    let lethal = spec.max_durability.saturating_mul(4) + 8;
    assert_eq!(inv.damage_worn_armor(&reg, lethal), 1);
    assert!(inv.armor.get(slot).is_none());
}

#[test]
fn auto_repair_consumable_energy_fallback_and_locked_slot_rejection() {
    let (reg, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&reg);
    assert!(!RepairTier::Patch.should_repair(49, 100) && RepairTier::Patch.should_repair(50, 100));
    assert!(
        !RepairTier::Maintain.should_repair(24, 100) && RepairTier::Maintain.should_repair(25, 100)
    );
    assert!(RepairTier::Full.should_repair(1, 100));

    let pick = st(&reg, "wooden_pick", 1);
    let wear = reg.tool_durability(pick).unwrap().1 / 2 + 1;
    inv.inv.set(0, Some(reg.damage_tool(pick, wear).unwrap()));
    inv.selected = 0;

    let mat = reg.id("stone").unwrap();
    // 锁定格位内的耗材须被忽略。
    inv.inv.set(10, Some(ItemStack::new(mat, 5)));
    inv.locked.push(10);
    let no_energy = RepairPolicy {
        tier: RepairTier::Patch,
        consumable_item: Some(mat),
        repair_per_consumable: 10,
        energy_per_durability: 4,
        available_energy: 0,
    };
    assert!(plan_auto_repair(&inv, &reg, &no_energy).is_none());

    // 耗材不可用时回退到能量预算修补。
    let energy_policy = RepairPolicy {
        available_energy: 12,
        ..no_energy
    };
    let e_plan = plan_auto_repair(&inv, &reg, &energy_policy).unwrap();
    assert_eq!(e_plan.target, RepairSourceKind::Held(0));
    assert_eq!(
        (
            e_plan.consumable_used,
            e_plan.repair_amount,
            e_plan.energy_cost
        ),
        (None, 3, 12)
    );
    assert!(apply_auto_repair(&mut inv, &e_plan));
    assert_eq!(reg.tool_wear(inv.held().unwrap()), wear - 3);

    // 主背包未锁定格位有耗材时优先消耗耗材，跳过已锁定的第 10 格。
    inv.inv.set(11, Some(ItemStack::new(mat, 2)));
    let p_policy = RepairPolicy {
        tier: RepairTier::Full,
        ..energy_policy
    };
    let p_plan = plan_auto_repair(&inv, &reg, &p_policy).unwrap();
    assert_eq!(
        p_plan.consumable_used,
        Some((ConsumableSource::Inv(11), mat, 2))
    );
    assert_eq!(p_plan.energy_cost, 0);
    assert!(apply_auto_repair(&mut inv, &p_plan) && inv.inv.get(11).is_none());
    assert!(inv.inv.get(10).is_some());
}

#[cfg(feature = "factory")]
#[test]
fn wear_repair_and_play_frame_are_step_size_independent_at_far_coords() {
    let (reg, _) = default_items().unwrap();
    let origin = far_pos(0, 64, 0);
    assert_eq!((origin.x, origin.z), (FAR_X, FAR_Z));
    let setup = || {
        let mut inv = PlayerInv::new();
        inv.sync(&reg);
        for key in ["suit_shield_chest_t4", "suit_battery_t3", "suit_drill_t3"] {
            inv.cursor.0 = Some(st(&reg, key, 1));
            inv.click_armor(&reg, 1);
        }
        inv.off.set(0, Some(st(&reg, "holo_glasses", 1)));
        inv.back.set(0, Some(st(&reg, "pack_expedition", 1)));
        inv.inv.set(0, Some(st(&reg, "wooden_pick", 1)));
        inv
    };
    let (mut fine_inv, mut coarse_inv) = (setup(), setup());
    let (mut fine_g, mut coarse_g) = (open_far_remote(origin), open_far_remote(origin));
    let run = |g: &mut VoxelGame, inv: &mut PlayerInv, steps: usize, wear: u32, dt: f32| {
        for _ in 0..steps {
            inv.inv
                .set(0, reg.damage_tool(inv.inv.get(0).unwrap(), wear));
            step_survival(g, inv, &reg, dt);
        }
        let lo = inv.loadout(&reg);
        (
            reg.tool_durability(inv.inv.get(0).unwrap()),
            lo.dig_efficiency(100),
            lo.breath_ms(1_000),
        )
    };
    let fine = run(&mut fine_g, &mut fine_inv, 20, 1, 0.05);
    let coarse = run(&mut coarse_g, &mut coarse_inv, 4, 5, 0.25);
    assert_eq!(fine, coarse);
    assert!((fine_g.player().cfg.reach - coarse_g.player().cfg.reach).abs() < 1e-6);
    assert!((fine_g.player().cfg.mine_scale - coarse_g.player().cfg.mine_scale).abs() < 1e-6);
}
