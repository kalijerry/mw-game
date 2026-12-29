//! 村庄状态的测试（含五级经验解锁、旧存档别名兼容、治愈/英雄折扣与原子并发校验）。

use super::*;
use crate::{OFFERS_JSON, OPTIONAL_OFFERS_JSON};

#[test]
fn settle_sell_buy_level_up_and_reload() {
    let book = OfferBook::from_json(OFFERS_JSON).unwrap();
    let mut v = VillageState::default();
    assert!(v.is_empty());
    v.settle(7, [1, 2, 3]);
    v.settle(8, [4, 5, 6]);
    v.settle(9, [7, 8, 9]);
    assert_eq!(v.member(7).unwrap().resident.profession, Profession::Farmer);
    assert_eq!(v.member(8).unwrap().resident.profession, Profession::Mason);
    assert_eq!(
        v.member(9).unwrap().resident.profession,
        Profession::Toolsmith
    );

    // 没工分买不了浆果干；卖一手浆果得 4，卖两手共得 8，足够买浆果干（5 工分）。
    assert_eq!(
        v.quote(&book, 7, "farmer_dried_berry", 0, 0),
        Err(TradeError::Poor { need: 5 })
    );
    // 1 级农夫无法直接购买 2 级沃壤。
    assert_eq!(
        v.quote(&book, 7, "farmer_loam", 0, 0),
        Err(TradeError::TierLocked { need: 2 })
    );
    let sell = v.quote(&book, 7, "farmer_berry", 0, 0).unwrap();
    v.try_commit(&book, 7, &sell).unwrap();
    assert_eq!(v.coins, 4);
    let sell2 = v.quote(&book, 7, "farmer_berry", 0, 0).unwrap();
    v.try_commit(&book, 7, &sell2).unwrap();
    assert_eq!(v.coins, 8);
    let buy = v.quote(&book, 7, "farmer_dried_berry", 0, 0).unwrap();
    v.try_commit(&book, 7, &buy).unwrap();
    assert_eq!(v.coins, 3);
    // 3 笔 × 2 = 6 经验（未达 10），再卖两手浆果升级至 2 级学徒。
    for _ in 0..2 {
        let s = v.quote(&book, 7, "farmer_berry", 0, 0).unwrap();
        v.try_commit(&book, 7, &s).unwrap();
    }
    assert_eq!(v.member(7).unwrap().tier(), TradeTier::Apprentice);
    assert!(v.quote(&book, 7, "farmer_loam", 0, 0).is_ok());

    // 石匠不做农夫的买卖。
    assert_eq!(
        v.quote(&book, 8, "farmer_berry", 0, 0),
        Err(TradeError::Unknown)
    );
    assert_eq!(VillageState::decode(&v.encode()), Ok(v.clone()));
    v.leave(7);
    assert!(v.member(7).is_none());
}

#[test]
fn cured_and_hero_discounts_and_legacy_aliases_work() {
    let book = OfferBook::with_optional(OFFERS_JSON, OPTIONAL_OFFERS_JSON).unwrap();
    let mut v = VillageState::default();
    v.settle(1, [0, 0, 0]);
    v.coins = 100;
    let base = v
        .quote_at(&book, 1, "farmer_dried_berry", 1, 0, 0, 0, 0)
        .unwrap();
    assert_eq!(base.coins, 5);
    assert!(v.mark_cured(1));
    let cured = v
        .quote_at(&book, 1, "farmer_dried_berry", 1, 0, 0, 0, 0)
        .unwrap();
    assert!(cured.coins < base.coins && cured.coins >= 1);
    assert_eq!(cured.discount_permille, -200);
    v.grant_hero(2, 10_000);
    let hero = v
        .quote_at(&book, 1, "farmer_dried_berry", 1, 0, 0, 0, 5_000)
        .unwrap();
    assert!(hero.coins <= cured.coins && hero.coins >= 1);
    assert_eq!(hero.discount_permille, -400);
    // 过期的村落英雄增益不再生效。
    let expired = v
        .quote_at(&book, 1, "farmer_dried_berry", 1, 0, 0, 0, 10_000)
        .unwrap();
    assert_eq!(expired.coins, cured.coins);

    // 兼容旧存档中的 smith / peddler 字符串。
    let legacy = br#"{"coins":7,"arrived":2,"members":{"5":{"resident":{"id":5,"name":"A","profession":"smith"},"home":[0,0,0],"ledger":{"day":0,"traded":{}}},"6":{"resident":{"id":6,"name":"B","profession":"peddler"},"home":[1,0,0],"ledger":{"day":0,"traded":{}}}}}"#;
    let decoded = VillageState::decode(legacy).unwrap();
    assert_eq!(
        decoded.member(5).unwrap().resident.profession,
        Profession::Toolsmith
    );
    assert_eq!(
        decoded.member(6).unwrap().resident.profession,
        Profession::Shepherd
    );
}
