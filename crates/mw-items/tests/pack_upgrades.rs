//! 背包升级的规则：装取、设置、各效果，以及搬运守恒。

use mw_items::pack_upgrades::{compaction_pairs, upgrades_of, UpgradeKind, MAGNET_RADIUS};
use mw_items::player::HOTBAR;
use mw_items::{ItemId, ItemRegistry, ItemStack, PlayerInv, RecipeRegistry};

fn reg() -> ItemRegistry {
    let mut items = vec![
        r#"{"key":"base:pack_cloth","name":"布包","category":"tool","max_stack":1,"expand":{"kind":"pack","slots":9}}"#.to_string(),
        r#"{"key":"base:pack_reinforced","name":"固包","category":"tool","max_stack":1,"expand":{"kind":"pack","slots":36}}"#.to_string(),
        r#"{"key":"nugget","name":"粒","category":"material"}"#.to_string(),
        r#"{"key":"ingot","name":"锭","category":"material"}"#.to_string(),
        r#"{"key":"sand","name":"沙","category":"material"}"#.to_string(),
        r#"{"key":"bread","name":"面包","category":"material","food":{"satiety":5}}"#.to_string(),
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

/// 背着 `pack`、装好 `kinds` 的玩家。
fn wearing(reg: &ItemRegistry, pack: &str, kinds: &[UpgradeKind]) -> PlayerInv {
    let mut p = PlayerInv::new();
    p.back.set(0, Some(stack(reg, pack, 1)));
    p.fit(reg);
    for (i, k) in kinds.iter().enumerate() {
        p.cursor.0 = Some(stack(reg, k.key(), 1));
        assert!(p.click_upgrade(reg, i), "装不上 {k:?}");
    }
    p
}

/// 身上每种物品的总件数，含装在背包上的升级件。
fn total(reg: &ItemRegistry, p: &PlayerInv, key: &str) -> u32 {
    let item = id(reg, key);
    let loose: u32 = [&p.inv, &p.pack, &p.back]
        .iter()
        .map(|i| i.count(item))
        .sum();
    let fitted = p.pack_upgrades(reg);
    let fitted = fitted.iter().filter(|u| u.kind.key() == key).count() as u32;
    let held = p.cursor.0.filter(|s| s.item == item).map_or(0, |s| s.count);
    loose + fitted + held
}

#[test]
fn install_remove_and_no_duplicates() {
    let reg = reg();
    let mut p = wearing(&reg, "base:pack_cloth", &[UpgradeKind::Magnet]);
    let magnet = UpgradeKind::Magnet.key();
    assert_eq!(p.cursor.0, None);
    assert_eq!(total(&reg, &p, magnet), 1);

    // 同种装不上第二件，手上那件不动。
    p.cursor.0 = Some(stack(&reg, magnet, 1));
    assert!(!p.click_upgrade(&reg, 1));
    assert_eq!(total(&reg, &p, magnet), 2);

    // 布包只有两格。
    p.cursor.0 = Some(stack(&reg, UpgradeKind::Feed.key(), 1));
    assert!(!p.click_upgrade(&reg, 2));
    assert!(p.click_upgrade(&reg, 1));

    // 空手取下。
    assert!(p.click_upgrade(&reg, 0));
    assert_eq!(p.cursor.0, Some(stack(&reg, magnet, 1)));
    assert_eq!(p.pack_upgrades(&reg).len(), 1);
}

#[test]
fn upgrades_travel_with_the_backpack() {
    let reg = reg();
    let mut p = wearing(&reg, "base:pack_cloth", &[UpgradeKind::Pickup]);
    p.cursor.0 = Some(stack(&reg, "sand", 1));
    assert!(p.config_upgrade(&reg, 0, 0, 0));
    assert!(p.config_upgrade(&reg, 0, 0, 1));
    assert_eq!(p.cursor.0, Some(stack(&reg, "sand", 1)), "记名单不消耗物品");

    let bag = p.back.slot_mut(0).take().unwrap();
    assert!(p.pack_upgrades(&reg).is_empty());
    let list = upgrades_of(&reg, bag);
    assert_eq!(list[0].filter, ["sand"]);
    assert!(list[0].except);
    let text = mw_items::save::player_to_json(&reg, &{
        let mut q = PlayerInv::new();
        q.back.set(0, Some(bag));
        q.fit(&reg);
        q
    });
    let back = mw_items::save::player_from_json(&reg, &text).unwrap();
    assert_eq!(back.pack_upgrades(&reg), list);
}

#[test]
fn filter_and_magnet() {
    let reg = reg();
    let kinds = [UpgradeKind::Pickup, UpgradeKind::Magnet];
    let mut p = wearing(&reg, "base:pack_cloth", &kinds);
    let sand = id(&reg, "sand");
    assert!(p.pickup_allows(&reg, sand), "空名单放行");
    p.cursor.0 = Some(stack(&reg, "sand", 1));
    assert!(p.config_upgrade(&reg, 0, 0, 0));
    assert!(p.config_upgrade(&reg, 0, 0, 1));
    assert!(!p.pickup_allows(&reg, sand));
    assert!(p.pickup_allows(&reg, id(&reg, "ingot")));
    assert_eq!(p.pack_magnet(&reg, Some(sand)), MAGNET_RADIUS);
    assert!(p.config_upgrade(&reg, 1, 0, 2), "关掉磁吸");
    assert_eq!(p.pack_magnet(&reg, None), 0);
}

#[test]
fn feed_only_when_the_whole_meal_fits() {
    let reg = reg();
    let mut p = wearing(&reg, "base:pack_cloth", &[UpgradeKind::Feed]);
    p.pack.set(0, Some(stack(&reg, "bread", 2)));
    assert_eq!(p.feed_choice(&reg, 4), None);
    assert_eq!(p.feed_choice(&reg, 5), Some(stack(&reg, "bread", 2)));
    p.back.set(0, None);
    assert_eq!(p.feed_choice(&reg, 20), None);
}

#[test]
fn refill_moves_a_stack_into_the_emptied_hand() {
    let reg = reg();
    let mut p = wearing(&reg, "base:pack_cloth", &[UpgradeKind::Refill]);
    p.pack.set(0, Some(stack(&reg, "sand", 7)));
    assert!(p.refill_held(&reg, stack(&reg, "sand", 1)));
    assert_eq!(p.held(), Some(stack(&reg, "sand", 7)));
    assert_eq!(total(&reg, &p, "sand"), 7);
    assert!(!p.refill_held(&reg, stack(&reg, "sand", 1)), "手上还有");
}

#[test]
fn deposit_picks_matching_cells_outside_the_hotbar() {
    let reg = reg();
    let mut p = wearing(&reg, "base:pack_cloth", &[UpgradeKind::Deposit]);
    p.inv.set(0, Some(stack(&reg, "sand", 1)));
    p.inv.set(HOTBAR, Some(stack(&reg, "sand", 2)));
    p.inv.set(HOTBAR + 1, Some(stack(&reg, "sand", 3)));
    p.inv.set(HOTBAR + 2, Some(stack(&reg, "ingot", 3)));
    p.pack.set(0, Some(stack(&reg, "sand", 4)));
    p.locked.push(HOTBAR + 1);
    let cells = p.deposit_cells(&reg, &[id(&reg, "sand")]);
    assert_eq!(cells, [(false, HOTBAR), (true, 0)]);
}

#[test]
fn compaction_needs_a_reversible_nine_and_room() {
    let reg = reg();
    let recipes = RecipeRegistry::from_json(
        &reg,
        r####"{"recipes":[
        {"id":"pack9","station":"workbench","output":{"item":"ingot"},"shape":["###","###","###"],"key":{"#":"nugget"}},
        {"id":"unpack9","output":{"item":"nugget","count":9},"shapeless":["ingot"]},
        {"id":"oneway","station":"workbench","output":{"item":"bread"},"shape":["###","###","###"],"key":{"#":"sand"}}
    ]}"####,
    )
    .unwrap();
    let pairs = compaction_pairs(&recipes);
    assert_eq!(pairs, [(id(&reg, "nugget"), id(&reg, "ingot"))]);

    let mut p = wearing(&reg, "base:pack_cloth", &[UpgradeKind::Compact]);
    p.inv.set(0, Some(stack(&reg, "nugget", 9)));
    p.inv.set(HOTBAR, Some(stack(&reg, "nugget", 12)));
    p.pack.set(0, Some(stack(&reg, "nugget", 10)));
    assert_eq!(p.compact(&reg, &pairs).len(), 1);
    assert_eq!(total(&reg, &p, "ingot"), 2);
    assert_eq!(total(&reg, &p, "nugget"), 9 + 22 - 18, "快捷栏不动");

    // 满包放不下成品就原样不动。
    let mut full = wearing(&reg, "base:pack_cloth", &[UpgradeKind::Compact]);
    for i in 0..full.inv.len() {
        full.inv.set(i, Some(stack(&reg, "sand", 64)));
    }
    for i in 1..full.pack.len() {
        full.pack.set(i, Some(stack(&reg, "sand", 64)));
    }
    full.pack.set(0, Some(stack(&reg, "nugget", 10)));
    assert!(full.compact(&reg, &pairs).is_empty());
    assert_eq!(total(&reg, &full, "nugget"), 10);
}
