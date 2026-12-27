//! 公开的单套背包编码：往返、跨物品表重排、拒绝坏输入。

use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_player_store::{decode_inv, encode_inv, MAX_INV_BYTES};

fn items(reverse: bool) -> ItemRegistry {
    let mut defs = [
        r#"{"key":"stone","name":"石","category":"material"}"#,
        r#"{"key":"dirt","name":"土","category":"material"}"#,
    ];
    if reverse {
        defs.reverse();
    }
    ItemRegistry::from_json(&format!(r#"{{"items":[{}]}}"#, defs.join(","))).unwrap()
}

fn stack(reg: &ItemRegistry, key: &str, count: u32) -> ItemStack {
    ItemStack::new(reg.id(key).unwrap(), count)
}

#[test]
fn round_trips_across_reordered_registries() {
    let (a, b) = (items(false), items(true));
    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(stack(&a, "stone", 7)));
    inv.inv.set(3, Some(stack(&a, "dirt", 2)));
    inv.select(3);
    let bytes = encode_inv(&a, &inv).unwrap();
    let back = decode_inv(&b, &bytes).unwrap();
    assert_eq!(back.selected, 3);
    assert_eq!(back.inv.get(0), Some(stack(&b, "stone", 7)));
    assert_eq!(back.inv.get(3), Some(stack(&b, "dirt", 2)));
    // 回写后与原编码逐字节一致。
    assert_eq!(encode_inv(&b, &back).unwrap(), bytes);
}

#[test]
fn rejects_truncated_trailing_unknown_and_oversized_input() {
    let reg = items(false);
    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(stack(&reg, "stone", 1)));
    let bytes = encode_inv(&reg, &inv).unwrap();
    assert!(decode_inv(&reg, &bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(decode_inv(&reg, &extra).is_err());
    let other =
        ItemRegistry::from_json(r#"{"items":[{"key":"gold","name":"金","category":"material"}]}"#)
            .unwrap();
    assert!(decode_inv(&other, &bytes).is_err());
    assert!(decode_inv(&reg, &vec![0; MAX_INV_BYTES + 1]).is_err());
}

#[test]
fn filled_grid_rides_as_a_tail_and_empty_grid_adds_no_bytes() {
    let (a, b) = (items(false), items(true));
    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(stack(&a, "stone", 7)));
    let plain = encode_inv(&a, &inv).unwrap();
    inv.grid.set(4, Some(stack(&a, "dirt", 3)));
    let with_grid = encode_inv(&a, &inv).unwrap();
    // 尾巴：u32 格数 9，随后 9 个物品堆；空格是 4 字节的空键长度，dirt 堆是键长 4 + 键 4 + 件数 4 + 附加项数 4。
    let tail = with_grid.len() - plain.len();
    assert_eq!(tail, 4 + 8 * 4 + (4 + 4 + 4 + 4));
    assert_eq!(&with_grid[..plain.len()], &plain[..]);
    let back = decode_inv(&b, &with_grid).unwrap();
    assert_eq!(back.grid.get(4), Some(stack(&b, "dirt", 3)));
    assert_eq!(back.inv.get(0), Some(stack(&b, "stone", 7)));
    assert!(decode_inv(&a, &with_grid[..with_grid.len() - 1]).is_err());
    assert!(decode_inv(&a, &plain)
        .unwrap()
        .grid
        .slots()
        .iter()
        .all(Option::is_none));
}

#[test]
fn old_expedition_stacks_survive_but_only_one_can_be_worn() {
    use mw_items::save::{player_from_json, player_to_json};
    use mw_items::transfer::{click_left, click_right};

    let load = |pack| {
        ItemRegistry::from_json(&format!(
            r#"{{"items":[
             {{"key":"pack_expedition","name":"远行背囊",{pack}}},
             {{"key":"pouch","name":"布袋","category":"tool","max_stack":1,
               "expand":{{"kind":"pack","slots":9}}}}
            ]}}"#
        ))
        .unwrap()
    };
    let old = load(r#""category":"material","max_stack":64"#);
    let new = load(r#""category":"tool","max_stack":1,"expand":{"kind":"pack","slots":24}"#);
    let mut inv = PlayerInv::new();
    inv.back.set(0, Some(stack(&old, "pouch", 1)));
    assert!(inv.fit(&old).is_empty());
    let many = stack(&old, "pack_expedition", 64);
    inv.pack.set(0, Some(many));
    for slot in 0..inv.inv.len() {
        inv.inv.set(slot, Some(many));
    }
    let json = player_to_json(&old, &inv);
    assert_eq!(
        player_from_json(&new, &json).unwrap().pack.get(0),
        Some(many)
    );
    let bytes = encode_inv(&old, &inv).unwrap();
    let mut saved = decode_inv(&new, &bytes).unwrap();
    assert_eq!(encode_inv(&new, &saved).unwrap(), bytes);
    assert!(!saved.pack_allows(&new, many.item));
    click_left(&new, saved.pack.slot_mut(0), &mut saved.cursor);
    assert_eq!(saved.pack.get(0).unwrap().count, 63);
    assert_eq!(saved.cursor.held().unwrap().count, 1);
    assert!(decode_inv(&new, &encode_inv(&new, &saved).unwrap()).is_ok());
    saved.inv.set(0, Some(many.with_count(65)));
    assert!(encode_inv(&new, &saved).is_err());

    let mut worn = PlayerInv::new();
    worn.cursor.0 = Some(many);
    click_left(&new, worn.back.slot_mut(0), &mut worn.cursor);
    click_right(&new, worn.back.slot_mut(0), &mut worn.cursor);
    assert_eq!(worn.cursor.held().unwrap().count, 63);
    assert_eq!(worn.back.get(0).unwrap().count, 1);
    worn.back.set(0, Some(many));
    assert!(worn.fit(&new).is_empty());
    assert!(encode_inv(&new, &worn).is_err());
}

#[test]
fn old_cursor_uses_the_players_capacity_not_the_shared_registry() {
    use mw_items::expand::STRAP_SLOTS;
    use mw_items::transfer::click_left;

    let items = r#"{"items":[
        {"key":"pack_expedition","name":"远行背囊","category":"tool","max_stack":1,
         "expand":{"kind":"pack","slots":24}},
        {"key":"core","name":"增容核","category":"tool","max_stack":1,
         "expand":{"kind":"core","factor":2}}
    ]}"#;
    let r = ItemRegistry::from_json(items).unwrap();
    let mut old = PlayerInv::new();
    old.upgrades.set(STRAP_SLOTS, Some(stack(&r, "core", 1)));
    old.cursor.0 = Some(stack(&r, "pack_expedition", 128));
    let mut p = decode_inv(&r, &encode_inv(&r, &old).unwrap()).unwrap();
    assert_eq!(r.stack_factor(), 1);
    click_left(&r, p.back.slot_mut(0), &mut p.cursor);
    assert_eq!(p.back.get(0).unwrap().count, 1);
    assert_eq!(p.cursor.held().unwrap().count, 127);
    assert!(p.fit(&r).is_empty());
    assert!(encode_inv(&r, &p).is_ok());
    p.upgrades.set(STRAP_SLOTS, None);
    assert!(encode_inv(&r, &p).is_err());
}
