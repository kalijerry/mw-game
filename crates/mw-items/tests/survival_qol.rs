//! 生存便利装备与背包升级纯规则测试：
//! 自动喂食、自动修补、免死传送护符、遗物箱一键回装与渐进机动阶梯。

use mw_items::pack_upgrades::UpgradeKind;
use mw_items::player::HOTBAR;
use mw_items::survival_qol::{
    apply_auto_repair, apply_relic_rebind, food_efficiency_milli, mobility_for_era, plan_auto_feed,
    plan_auto_repair, plan_relic_rebind, ConsumableSource, DeathWard, DeathWardState, FeedCooldown,
    FeedPolicy, FeedSource, MobilityEra, RelicItem, RelicSlot, RepairPolicy, RepairSourceKind,
    RepairTier, WardPos,
};
use mw_items::{ItemId, ItemRegistry, ItemStack, PlayerInv};

fn reg() -> ItemRegistry {
    let mut items = vec![
        r#"{"key":"base:pack_cloth","name":"布包","category":"tool","max_stack":1,"expand":{"kind":"pack","slots":9}}"#.to_string(),
        r#"{"key":"berry","name":"浆果","category":"material","food":{"satiety":2,"groups":["produce"]}}"#.to_string(),
        r#"{"key":"bread","name":"面包","category":"material","food":{"satiety":4,"groups":["grain"]}}"#.to_string(),
        r#"{"key":"feast","name":"大餐","category":"material","food":{"satiety":10,"groups":["meat_egg"]}}"#.to_string(),
        r#"{"key":"repair_kit","name":"修补片","category":"material"}"#.to_string(),
        r#"{"key":"iron_pick","name":"铁镐","category":"tool","max_stack":1,"tool":{"kind":"pickaxe","tier":2,"speed_pct":200,"max_durability":100}}"#.to_string(),
        r#"{"key":"iron_helm","name":"铁盔","category":"tool","max_stack":1,"armor":{"slot":"head","defense":2,"toughness":0,"knockback_resistance_permille":0,"max_durability":100}}"#.to_string(),
        r#"{"key":"steel_helm","name":"钢盔","category":"tool","max_stack":1,"armor":{"slot":"head","defense":4,"toughness":1,"knockback_resistance_permille":100,"max_durability":160}}"#.to_string(),
        r#"{"key":"base:ring_focus","name":"聚能戒","category":"tool","max_stack":1}"#.to_string(),
        r#"{"key":"sand","name":"沙","category":"material"}"#.to_string(),
    ];
    for k in UpgradeKind::ALL {
        items.push(format!(
            r#"{{"key":"{}","name":"升级","category":"tool"}}"#,
            k.key()
        ));
    }
    ItemRegistry::from_json(&format!(r#"{{"items":[{}]}}"#, items.join(","))).unwrap()
}

fn id(reg: &ItemRegistry, key: &str) -> ItemId {
    reg.id(key).unwrap()
}

fn stack(reg: &ItemRegistry, key: &str, n: u32) -> ItemStack {
    ItemStack::new(id(reg, key), n)
}

fn wearing_feed(reg: &ItemRegistry) -> PlayerInv {
    let mut p = PlayerInv::new();
    p.back.set(0, Some(stack(reg, "base:pack_cloth", 1)));
    p.fit(reg);
    p.cursor.0 = Some(stack(reg, UpgradeKind::Feed.key(), 1));
    assert!(p.click_upgrade(reg, 0));
    p
}

#[test]
fn auto_feed_skips_locked_and_low_efficiency_and_respects_cooldown() {
    let reg = reg();
    let mut p = wearing_feed(&reg);
    // 浆果效率 600‰，面包效率 1200‰；将面包放到主背包并锁定，另一份面包放到未锁定格。
    p.pack.set(0, Some(stack(&reg, "berry", 5)));
    p.inv.set(HOTBAR, Some(stack(&reg, "bread", 3)));
    p.locked.push(HOTBAR);
    p.inv.set(HOTBAR + 1, Some(stack(&reg, "feast", 1)));

    let bread_food = reg.get(id(&reg, "bread")).food.as_ref().unwrap();
    let berry_food = reg.get(id(&reg, "berry")).food.as_ref().unwrap();
    assert_eq!(food_efficiency_milli(bread_food), 1_200);
    assert_eq!(food_efficiency_milli(berry_food), 600);

    let policy = FeedPolicy {
        min_missing: 2,
        min_satiety: 1,
        min_efficiency_milli: 1_000,
        cooldown_ms: 3_000,
        allow_hotbar: true,
    };
    let mut cd = FeedCooldown::new();

    // 面包被锁定，浆果低于效率阈值，大餐超出 missing=6 -> 无可选项。
    assert_eq!(plan_auto_feed(&p, &reg, 6, 1_000, &cd, &policy), None);

    // 放开锁后应选中面包；触发冷却后在冷却期内返回 None。
    p.locked.clear();
    let plan = plan_auto_feed(&p, &reg, 6, 1_000, &cd, &policy).expect("should pick bread");
    assert_eq!(plan.source, FeedSource::Inv(HOTBAR));
    assert_eq!(plan.satiety, 4);
    assert_eq!(plan.efficiency_milli, 1_200);

    cd.trigger(1_000, policy.cooldown_ms);
    assert_eq!(cd.remaining_ms(2_500), 1_500);
    assert_eq!(plan_auto_feed(&p, &reg, 6, 2_500, &cd, &policy), None);
    assert!(plan_auto_feed(&p, &reg, 6, 4_000, &cd, &policy).is_some());

    // 缺口足够大时，同效率优先选饱足更高的大餐。
    let feast_plan = plan_auto_feed(&p, &reg, 12, 4_000, &cd, &policy).expect("should pick feast");
    assert_eq!(feast_plan.source, FeedSource::Inv(HOTBAR + 1));
    assert_eq!(feast_plan.satiety, 10);
}

#[test]
fn auto_repair_prefers_consumable_then_falls_back_to_energy() {
    let reg = reg();
    let mut p = PlayerInv::new();
    p.back.set(0, Some(stack(&reg, "base:pack_cloth", 1)));
    p.fit(&reg);

    let helm = reg.damage_armor(stack(&reg, "iron_helm", 1), 60).unwrap();
    p.armor.set(0, Some(helm));
    p.pack.set(0, Some(stack(&reg, "repair_kit", 2)));

    let kit_id = id(&reg, "repair_kit");
    let policy = RepairPolicy {
        tier: RepairTier::Patch,
        consumable_item: Some(kit_id),
        repair_per_consumable: 25,
        energy_per_durability: 10,
        available_energy: 500,
    };

    // 损耗 60/100 >= 50%，应先消耗 2 个修补片恢复 50 耐久。
    let plan = plan_auto_repair(&p, &reg, &policy).expect("should plan consumable repair");
    assert_eq!(plan.target, RepairSourceKind::Armor(0));
    assert_eq!(plan.repair_amount, 50);
    assert_eq!(plan.energy_cost, 0);
    assert_eq!(
        plan.consumable_used,
        Some((ConsumableSource::Pack(0), kit_id, 2))
    );
    assert!(apply_auto_repair(&mut p, &plan));
    assert_eq!(p.pack.count(kit_id), 0);
    assert_eq!(
        reg.armor_durability(p.armor.get(0).unwrap()),
        Some((90, 100))
    );

    // 仅剩 10 磨损，Patch 档不触发；Maintain 档仍不触发；Full 档触发并走能量修补。
    assert!(plan_auto_repair(&p, &reg, &policy).is_none());
    let maintain = RepairPolicy {
        tier: RepairTier::Maintain,
        ..policy
    };
    assert!(plan_auto_repair(&p, &reg, &maintain).is_none());
    let full = RepairPolicy {
        tier: RepairTier::Full,
        ..policy
    };
    let e_plan = plan_auto_repair(&p, &reg, &full).expect("should fallback to energy");
    assert_eq!(e_plan.consumable_used, None);
    assert_eq!(e_plan.repair_amount, 10);
    assert_eq!(e_plan.energy_cost, 100);
    assert!(apply_auto_repair(&mut p, &e_plan));
    assert_eq!(
        reg.armor_durability(p.armor.get(0).unwrap()),
        Some((100, 100))
    );

    // 主手工具也可以走自动修补。
    let pick = reg.damage_tool(stack(&reg, "iron_pick", 1), 30).unwrap();
    p.inv.set(0, Some(pick));
    let t_plan = plan_auto_repair(&p, &reg, &maintain).expect("should repair held tool");
    assert_eq!(t_plan.target, RepairSourceKind::Held(0));
    assert_eq!(t_plan.repair_amount, 30);
    assert_eq!(t_plan.energy_cost, 300);
    assert!(apply_auto_repair(&mut p, &t_plan));
    assert_eq!(reg.tool_durability(p.inv.get(0).unwrap()), Some((100, 100)));
}

#[test]
fn death_ward_triggers_only_on_lethal_and_tracks_cooldown_and_charges() {
    let anchor = WardPos::new(1024, 64, -2048);
    let mut ward = DeathWard::new(2, 5_000, Some(anchor));
    assert_eq!(ward.state, DeathWardState::Ready);

    // 非致命伤害不触发。
    assert_eq!(ward.try_prevent_lethal(20, 19, 1_000, 4), None);
    assert_eq!(ward.charges, 2);

    // 致命伤害触发保命并进入冷却。
    let t1 = ward
        .try_prevent_lethal(20, 25, 1_000, 6)
        .expect("should prevent lethal");
    assert_eq!(t1.remaining_hp, 6);
    assert_eq!(t1.teleport_to, Some(anchor));
    assert_eq!(t1.next_ready_at_ms, 6_000);
    assert_eq!(t1.charges_left, 1);
    assert_eq!(ward.remaining_cooldown_ms(3_000), 3_000);

    // 冷却期内不能再次触发。
    assert_eq!(ward.try_prevent_lethal(6, 10, 5_999, 6), None);

    // 冷却结束触发最后一次充能后进入 Depleted。
    let t2 = ward
        .try_prevent_lethal(6, 6, 6_000, 0)
        .expect("should trigger second charge");
    assert_eq!(t2.remaining_hp, 1, "revive_hp 至少为 1");
    assert_eq!(ward.state, DeathWardState::Depleted);
    assert_eq!(ward.try_prevent_lethal(1, 5, 20_000, 6), None);

    // 充能后恢复 Ready。
    ward.recharge(1, 20_000);
    assert_eq!(ward.charges, 1);
    assert_eq!(ward.state, DeathWardState::Ready);
}

#[test]
fn relic_rebind_never_overwrites_current_gear_and_returns_leftovers() {
    let reg = reg();
    let mut p = PlayerInv::new();
    // 玩家当前已经戴了新钢盔、副手拿着沙子。
    p.armor.set(0, Some(stack(&reg, "steel_helm", 1)));
    p.off.set(0, Some(stack(&reg, "sand", 12)));

    let relic = vec![
        RelicItem {
            slot: RelicSlot::Armor(0),
            stack: stack(&reg, "iron_helm", 1),
        },
        RelicItem {
            slot: RelicSlot::Offhand,
            stack: stack(&reg, "bread", 3),
        },
        RelicItem {
            slot: RelicSlot::Back,
            stack: stack(&reg, "base:pack_cloth", 1),
        },
        RelicItem {
            slot: RelicSlot::Hotbar(2),
            stack: stack(&reg, "iron_pick", 1),
        },
        // 同槽位第二件遗物应保留。
        RelicItem {
            slot: RelicSlot::Hotbar(2),
            stack: stack(&reg, "sand", 4),
        },
    ];

    let report = plan_relic_rebind(&p, &reg, &relic);
    assert_eq!(report.equipped.len(), 2);
    assert_eq!(report.kept_in_relic.len(), 3);

    let leftovers = apply_relic_rebind(&mut p, &reg, &relic);
    assert_eq!(leftovers, report.kept_in_relic);
    // 现有新装备未被覆写。
    assert_eq!(p.armor.get(0), Some(stack(&reg, "steel_helm", 1)));
    assert_eq!(p.off.get(0), Some(stack(&reg, "sand", 12)));
    // 空槽位已安全回装且背包容量已同步。
    assert_eq!(p.back.get(0), Some(stack(&reg, "base:pack_cloth", 1)));
    assert_eq!(p.pack.len(), 9);
    assert_eq!(p.inv.get(2), Some(stack(&reg, "iron_pick", 1)));
}

#[test]
fn mobility_era_progression_is_strictly_monotonic() {
    let base = mobility_for_era(MobilityEra::Baseline);
    let enh = mobility_for_era(MobilityEra::Enhanced);
    let glide = mobility_for_era(MobilityEra::Glider);
    let flight = mobility_for_era(MobilityEra::Flight);

    assert_eq!(MobilityEra::from_tier(0), MobilityEra::Baseline);
    assert_eq!(MobilityEra::from_tier(1), MobilityEra::Enhanced);
    assert_eq!(MobilityEra::from_tier(2), MobilityEra::Glider);
    assert_eq!(MobilityEra::from_tier(9), MobilityEra::Flight);
    assert_eq!(MobilityEra::Baseline.next(), Some(MobilityEra::Enhanced));
    assert_eq!(MobilityEra::Enhanced.next(), Some(MobilityEra::Glider));
    assert_eq!(MobilityEra::Glider.next(), Some(MobilityEra::Flight));
    assert_eq!(MobilityEra::Flight.next(), None);

    assert!(base.speed_pct < enh.speed_pct && enh.speed_pct < glide.speed_pct);
    assert!(glide.speed_pct < flight.speed_pct);
    assert!(base.jump_pct < enh.jump_pct && enh.jump_pct < glide.jump_pct);
    assert!(glide.jump_pct < flight.jump_pct);
    assert!(!enh.can_glide && glide.can_glide && glide.hover_ms > 0);
    assert!(!glide.can_stable_flight && flight.can_stable_flight);
    assert!(!glide.night_vision && flight.night_vision);
    assert!(!glide.hazard_immune && flight.hazard_immune);
    assert_eq!(flight.fall_damage_reduce_pct, 100);
}
