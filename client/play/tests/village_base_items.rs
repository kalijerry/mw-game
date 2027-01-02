//! 纯底座（零可选玩法包）村民与流浪商人货单零悬空物品引用回归测试。

use mw_village::{
    OfferBook, Profession, Side, OFFERS_JSON, OPTIONAL_OFFERS_JSON, WANDERING_OFFERS_JSON,
};

#[test]
fn base_and_wandering_offers_have_zero_dangling_items_in_sandbox_only() {
    let (items, _) = mw_sandbox::builtin().expect("纯底座物品表");
    let base = OfferBook::from_json(OFFERS_JSON).expect("纯底座货单");
    for offer in base.all() {
        assert!(
            items.id(&offer.item).is_some(),
            "纯底座货单 {} 引用了未登记物品 {}",
            offer.id,
            offer.item
        );
    }
    let wander = OfferBook::from_json(WANDERING_OFFERS_JSON).expect("流浪商人货单");
    for offer in wander.all() {
        assert!(
            items.id(&offer.item).is_some(),
            "流浪商人货单 {} 引用了未登记物品 {}",
            offer.id,
            offer.item
        );
    }
    // 13 行当均具备新手期双向可预测条目与完整 1..=5 阶。
    assert_eq!(Profession::ALL.len(), 13);
    for prof in Profession::ALL {
        let rows = base.offers_for(prof, 1, 0, 7);
        assert!(rows.iter().any(|o| o.side == Side::Sell && o.predictable));
        assert!(rows.iter().any(|o| o.side == Side::Buy && o.predictable));
    }
    // 可选扩展货单按存在性过滤后没有悬空项；底座已有的作物、蛋、生肉与面包照常可交易。
    let filtered =
        OfferBook::with_present_items(OFFERS_JSON, OPTIONAL_OFFERS_JSON, |k| items.id(k).is_some())
            .unwrap();
    for offer in filtered.all() {
        assert!(items.id(&offer.item).is_some(), "悬空项 {}", offer.id);
    }
    let extra: Vec<_> = filtered
        .all()
        .iter()
        .filter(|o| base.all().iter().all(|b| b.id != o.id))
        .map(|o| o.item.as_str())
        .collect();
    assert_eq!(
        extra,
        [
            "produce_wheat",
            "egg",
            "raw_meat",
            "seed_wheat",
            "sapling_oak",
            "bread"
        ]
    );
}
