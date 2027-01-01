//! 服务端村庄命令回归测试：批量校验、失败回滚零污染、纯底座零悬空与流浪商人原子性。

use super::super::command_village::parse_batch_offer;
use super::*;

#[test]
fn parse_batch_offer_enforces_strict_bounds() {
    assert_eq!(
        parse_batch_offer("mason_cobble:4").unwrap(),
        ("mason_cobble", 4)
    );
    assert!(parse_batch_offer("mason_cobble:0").is_err());
    assert!(parse_batch_offer("mason_cobble:65").is_err());
    assert!(parse_batch_offer(":2").is_err());
    assert!(parse_batch_offer("bad-id:2").is_err());
    assert!(parse_batch_offer("mason_cobble").is_err());
}

#[test]
fn server_command_village_batch_roundtrips_and_rejects_bad_payload() {
    let cmd = AuthorityCommand::Village {
        op: TRADE_BATCH,
        id: 42,
        pos_mm: [0, 0, 0],
        offer: "mason_cobble:3".to_owned(),
    };
    let enc = cmd.encode_village().unwrap();
    assert_eq!(enc[0], 26);
    let dec = AuthorityCommand::decode_village(&enc[1..]).unwrap();
    assert_eq!(dec, cmd);

    let bad = AuthorityCommand::Village {
        op: TRADE_BATCH,
        id: 42,
        pos_mm: [0, 0, 0],
        offer: "mason_cobble:0".to_owned(),
    };
    assert!(bad.encode_village().is_err());
}

#[test]
fn server_build_book_has_zero_dangling_items_in_base_sandbox() {
    let (items, _) = mw_sandbox::builtin().unwrap();
    let base = build_book(false, |k| items.id(k).is_some()).unwrap();
    let raw_base = OfferBook::from_json(OFFERS_JSON).unwrap();
    // 纯底座自带农耕与基础生态后，可选表里小麦、麦种、橡树苗、面包，以及生肉（`farmer_meat`）与鸡蛋（`farmer_egg`）六条在底座里也有物品可换。
    assert_eq!(base.all().len(), raw_base.all().len() + 6);
    let wander = build_book(true, |k| items.id(k).is_some()).unwrap();
    let raw_wander = OfferBook::from_json(WANDERING_OFFERS_JSON).unwrap();
    assert_eq!(wander.all().len(), raw_wander.all().len());
}
