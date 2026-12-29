//! 交易账的测试。期望值按规则手算。

use super::*;
use crate::{Profession, OFFERS_JSON, OPTIONAL_OFFERS_JSON, WANDERING_OFFERS_JSON};

fn book() -> OfferBook {
    OfferBook::from_json(
        r#"{"offers":[
        {"id":"wheat","profession":"farmer","side":"sell","item":"produce_wheat","count":16,"price":4,"daily_limit":5,"gate":{"from":0}},
        {"id":"bread","profession":"farmer","side":"buy","item":"bread","count":2,"price":3,"daily_limit":2,"gate":{"from":0}},
        {"id":"ingot","profession":"smith","side":"buy","item":"copper_ingot","count":4,"price":6,"daily_limit":3,"gate":{"material":1}}
    ]}"#,
    )
    .unwrap()
}

#[test]
fn selling_more_in_one_day_pays_less_down_to_half() {
    let (book, mut ledger) = (book(), Ledger::default());
    // 原价 4、限 5 手：五手依次是 4、4、3、3、2。
    let all = ledger.quote(&book, "wheat", 5, 0, 7).unwrap();
    assert_eq!((all.coins, all.items), (16, 80));
    let first = ledger.quote(&book, "wheat", 2, 0, 7).unwrap();
    assert_eq!(first.coins, 8);
    ledger.commit(&first);
    assert_eq!(ledger.quote(&book, "wheat", 3, 0, 7).unwrap().coins, 8);
}

#[test]
fn daily_limit_restocks_twice_per_day_and_never_rewinds() {
    let (book, mut ledger) = (book(), Ledger::default());
    let morning = ledger
        .quote_at(&book, "bread", 2, 5, 0, 1, 0, PriceCtx::default())
        .unwrap();
    assert_eq!((morning.coins, morning.items), (6, 4));
    ledger.try_commit(Some(&book), &morning, 2).unwrap();
    assert_eq!(
        ledger.quote_at(&book, "bread", 1, 5, 0, 1, 0, PriceCtx::default()),
        Err(TradeError::SoldOut { left: 0 })
    );
    // 同一天午间补货（槽位 1）：库存恢复且因上午售罄涨价 10%（3 -> 3.3 四舍五入为 3，价格保持 ≥1）。
    let afternoon = ledger
        .quote_at(&book, "bread", 2, 5, 0, 1, 1, PriceCtx::default())
        .unwrap();
    assert_eq!(afternoon.items, 4);
    ledger.try_commit(Some(&book), &afternoon, 2).unwrap();
    assert_eq!(ledger.demand_of("bread"), 1);
    // 倒回槽位 0 不得刷新库存。
    assert_eq!(
        ledger.quote_at(&book, "bread", 1, 5, 0, 1, 0, PriceCtx::default()),
        Err(TradeError::SoldOut { left: 0 })
    );
    // 次日早间再次补货。
    assert!(ledger
        .quote_at(&book, "bread", 1, 5, 0, 2, 0, PriceCtx::default())
        .is_ok());
}

#[test]
fn try_commit_rejects_stale_double_commit_and_overflow() {
    let (book, mut ledger) = (book(), Ledger::default());
    let q = ledger
        .quote_at(&book, "bread", 2, 5, 0, 0, 0, PriceCtx::default())
        .unwrap();
    ledger.try_commit(Some(&book), &q, 2).unwrap();
    // 并发重提同一份报价会被拒绝，不产生负库存或超发。
    assert_eq!(
        ledger.try_commit(Some(&book), &q, 2),
        Err(TradeError::SoldOut { left: 0 })
    );
    assert_eq!(ledger.traded_at("bread", 0, 0), 2);
    // 超大手数触发溢出错误而非截断回绕。
    assert_eq!(
        ledger.quote_at(&book, "bread", u32::MAX, 5, 0, 1, 0, PriceCtx::default()),
        Err(TradeError::SoldOut { left: 2 })
    );
}

#[test]
fn a_material_opens_only_after_its_era() {
    let (book, ledger) = (book(), Ledger::default());
    assert_eq!(
        ledger.quote(&book, "ingot", 1, 1, 0),
        Err(TradeError::Locked)
    );
    assert!(ledger.quote(&book, "ingot", 1, 2, 0).is_ok());
    assert_eq!(book.open_for(Profession::Toolsmith, 1).count(), 0);
    assert_eq!(
        ledger.quote(&book, "ingot", 0, 2, 0),
        Err(TradeError::Unknown)
    );
}

#[test]
fn builtin_offers_cover_all_13_professions_and_have_no_farm_hard_refs() {
    assert_eq!(Profession::ALL.len(), 13);
    let book = OfferBook::from_json(OFFERS_JSON).unwrap();
    let forbidden = [
        "produce_wheat",
        "egg",
        "raw_meat",
        "seed_wheat",
        "sapling_oak",
        "bread",
    ];
    for offer in book.all() {
        assert!(
            !forbidden.contains(&offer.item.as_str()),
            "pure base offer {} hard-references optional item {}",
            offer.id,
            offer.item
        );
    }
    for profession in Profession::ALL {
        for side in [Side::Sell, Side::Buy] {
            let open = book
                .offers_for(profession, 1, 0, 42)
                .into_iter()
                .any(|o| o.side == side && o.predictable);
            assert!(open, "{profession:?} missing predictable tier-1 {side:?}");
        }
        for tier in 1..=5 {
            assert!(
                book.all()
                    .iter()
                    .any(|o| o.profession == profession && o.tier == tier),
                "{profession:?} missing tier {tier}"
            );
        }
    }
    // 可预测锚点：图书管理员售铭文卷轴，制图师售神庙/府邸/试炼/露营探险图。
    let lib = book.offers_for(Profession::Librarian, 5, 2, 9);
    assert!(lib
        .iter()
        .any(|o| o.item == "inscribed_scroll" && o.predictable));
    let carto = book.offers_for(Profession::Cartographer, 5, 2, 9);
    for tag in ["map:temple", "map:mansion", "map:trial", "map:camp"] {
        assert!(
            carto
                .iter()
                .any(|o| o.meta_tag.as_deref() == Some(tag) && o.predictable),
            "missing predictable cartographer offer {tag}"
        );
    }
}

#[test]
fn buying_back_what_was_sold_never_makes_coins_across_all_books() {
    let merged = OfferBook::with_optional(OFFERS_JSON, OPTIONAL_OFFERS_JSON).unwrap();
    let wander = OfferBook::from_json(WANDERING_OFFERS_JSON).unwrap();
    let all: Vec<_> = merged.all().iter().chain(wander.all().iter()).collect();
    for buy in all.iter().filter(|o| o.side == Side::Buy) {
        let min_buy = buy_unit_price(
            buy.price,
            PriceCtx {
                demand: crate::MIN_DEMAND,
                cured_stacks: crate::MAX_CURED_STACKS,
                hero_level: crate::MAX_HERO_LEVEL,
            },
        );
        for sell in all.iter().filter(|o| o.side == Side::Sell) {
            if buy.item == sell.item {
                assert!(
                    u128::from(sell.price) * u128::from(buy.count)
                        < u128::from(min_buy) * u128::from(sell.count),
                    "{} arbitrage risk",
                    buy.item
                );
            }
        }
    }
}

#[test]
fn overflow_items_returns_error() {
    let big = OfferBook::from_json(
        r#"{"offers":[{"id":"x","profession":"mason","side":"buy","item":"cobble","count":1000000,"price":1,"daily_limit":1000000,"gate":{"from":0}}]}"#,
    )
    .unwrap();
    let ledger = Ledger::default();
    assert_eq!(
        ledger.quote_at(&big, "x", 5000, 5, 0, 0, 0, PriceCtx::default()),
        Err(TradeError::Overflow)
    );
}
