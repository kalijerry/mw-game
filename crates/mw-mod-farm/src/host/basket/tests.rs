//! 手提篮规则、编解码与槽位操作的单元测试。

use super::*;
use crate::host::basket_ops::{
    basket_left, basket_op_text, basket_place, basket_put, basket_right, parse_basket_op, BasketOp,
};

fn slot(item: &str, count: u32) -> BasketSlot {
    BasketSlot {
        item: item.to_owned(),
        count,
        data: Vec::new(),
    }
}

#[test]
fn basket_accepts_crops_seeds_ingredients_and_refuses_basket_and_tools() {
    assert!(basket_allows("seed_wheat", false));
    assert!(basket_allows("produce_wheat", false));
    assert!(basket_allows("produce_carrot", false));
    assert!(basket_allows("berry", false));
    assert!(basket_allows("flour_wheat", false));
    assert!(basket_allows("fodder", false));
    assert!(basket_allows("bread", true));
    assert!(basket_allows("dish_custom", true));
    assert!(!basket_allows("tool_basket", false));
    assert!(!basket_allows("base:tool_basket", true));
    assert!(!basket_allows("stone", false));
    assert!(!basket_allows("wooden_pick", false));
    assert!(!basket_allows("chest", false));
}

#[test]
fn basket_codec_round_trips_drops_empty_and_rejects_nesting_or_corruption() {
    let empty = vec![None; BASKET_SLOTS];
    assert_eq!(encode_basket(&empty).unwrap(), None);
    assert_eq!(decode_basket(None).unwrap(), empty);

    let mut slots = empty.clone();
    slots[0] = Some(BasketSlot {
        item: "seed_wheat".into(),
        count: 12,
        data: vec![("farm.traits".into(), vec![1, 2, 3])],
    });
    slots[11] = Some(slot("bread", 4));
    let bytes = encode_basket(&slots).unwrap().unwrap();
    assert_eq!(decode_basket(Some(&bytes)).unwrap(), slots);

    let mut bad = empty.clone();
    bad[2] = Some(slot(BASKET, 1));
    assert!(encode_basket(&bad).is_err());

    let mut nested_key = empty;
    nested_key[0] = Some(BasketSlot {
        item: "seed_wheat".into(),
        count: 1,
        data: vec![(BASKET_KEY.into(), vec![1])],
    });
    assert!(encode_basket(&nested_key).is_err());

    let mut corrupted = bytes.clone();
    corrupted[0] ^= 0xFF;
    assert!(decode_basket(Some(&corrupted)).is_err());
    assert!(decode_basket(Some(&bytes[..bytes.len() - 1])).is_err());
}

#[test]
fn basket_slot_ops_enforce_rules_stacking_splitting_and_swapping() {
    let allow = |k: &str| basket_allows(k, k == "bread");
    let max = |_: &str| 64;
    let mut slots = vec![None; BASKET_SLOTS];

    let mut cur = Some(slot(BASKET, 1));
    assert!(!basket_left(&mut slots, 0, &mut cur, &allow, &max).unwrap());
    assert_eq!(cur, Some(slot(BASKET, 1)));

    let mut cur = Some(slot("stone", 5));
    assert!(!basket_left(&mut slots, 0, &mut cur, &allow, &max).unwrap());

    let mut cur = Some(slot("seed_wheat", 10));
    assert!(basket_left(&mut slots, 0, &mut cur, &allow, &max).unwrap());
    assert_eq!(slots[0], Some(slot("seed_wheat", 10)));
    assert_eq!(cur, None);

    // 右键空光标取一半。
    assert!(basket_right(&mut slots, 0, &mut cur, &allow, &max).unwrap());
    assert_eq!(slots[0], Some(slot("seed_wheat", 5)));
    assert_eq!(cur, Some(slot("seed_wheat", 5)));

    // 拖放 2 件到空格。
    assert!(basket_place(&mut slots, 1, &mut cur, 2, &allow, &max).unwrap());
    assert_eq!(slots[1], Some(slot("seed_wheat", 2)));
    assert_eq!(cur, Some(slot("seed_wheat", 3)));

    // 整堆存入先补已有同种未满格。
    let moved = basket_put(&mut slots, &slot("seed_wheat", 60), false, 64);
    assert_eq!(moved, 60);
    assert_eq!(slots[0], Some(slot("seed_wheat", 64)));
    assert_eq!(slots[1], Some(slot("seed_wheat", 3)));
    assert_eq!(basket_put(&mut slots, &slot(BASKET, 1), true, 1), 0);
}

#[test]
fn basket_op_text_round_trips_and_rejects_bad_input() {
    for op in [
        BasketOp::Left(0),
        BasketOp::Right(11),
        BasketOp::Place { slot: 3, count: 5 },
        BasketOp::Take(2),
        BasketOp::Put(9),
    ] {
        let (verb, arg) = basket_op_text(4, op);
        assert_eq!(parse_basket_op(verb, &arg).unwrap(), (4, op));
    }
    assert!(parse_basket_op("place", "0 1 0").is_err());
    assert!(parse_basket_op("bad", "0 1").is_err());
    assert!(parse_basket_op("left", "0 1 2").is_err());
}
