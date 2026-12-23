//! 联机库网 BOM 工单派发闭环集成测试：预演确认、`OrderStart` 落地与已有存货幂等扣减。

use super::craft::vault_stock_u64;
use super::*;
use mw_items::bom::{
    deduct_live_stock, partition_bom, solve_targets, BomOptions, BomTarget, IngredientPool,
    StockSource,
};
use mw_items::flow::FlowBook;
use mw_items::PreferredRecipe;
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn bom_order_dispatch_creates_vault_order_and_skips_already_stocked_items() {
    let (_dir, mut st) = server();
    let reg = Arc::clone(&st.players.reg);
    let recipes = Arc::clone(&st.players.recipes);

    // server() 已内置木棍工艺卡（2 木板 -> 4 木棍）与 8 块木板库存。
    let view = st.factory.as_mut().unwrap().vault_view(TERM, None).unwrap();
    let patterns: BTreeSet<String> = view
        .lines
        .iter()
        .filter(|l| !l.fluid && l.craftable)
        .map(|l| l.key.clone())
        .collect();
    assert!(
        patterns.contains("stick"),
        "测试服务端应已注册 stick 工艺卡"
    );

    // 派单前按库网实时库存扣减并经权威端 plan_order 预演（mw-vault::plan::expand + confirmable）。
    let live = vault_stock_u64(&mut st);
    let net_targets = deduct_live_stock(&[("stick".into(), 4)], &live);
    assert_eq!(net_targets, vec![("stick".into(), 4)]);

    let ask = mw_vault_host::PlanAsk {
        item: "stick".into(),
        qty: 4,
    };
    let plan_view = st
        .factory
        .as_mut()
        .unwrap()
        .vault_view(TERM, Some(ask))
        .unwrap()
        .plan
        .unwrap();
    assert!(plan_view.ready, "8 木板应可确认开工 4 木棍工单");

    // 提交 OrderStart 启动工单。
    for (item, qty) in &net_targets {
        send(
            &mut st,
            1,
            VaultOp::OrderStart {
                item: item.clone(),
                qty: *qty,
            },
        )
        .unwrap();
    }
    let after_view = st.factory.as_mut().unwrap().vault_view(TERM, None).unwrap();
    assert_eq!(
        (after_view.orders.len(), after_view.orders[0].item.as_str()),
        (1, "stick")
    );

    // 若库网已有 4 根木棍现货，再次派单前 deduct_live_stock 归零，绝不重复下单。
    st.players.give(ME, "stick", 4, 0).unwrap();
    send(
        &mut st,
        2,
        VaultOp::Put {
            slot: 0,
            item: "stick".into(),
            qty: 4,
        },
    )
    .unwrap();
    assert!(deduct_live_stock(&[("stick".into(), 4)], &vault_stock_u64(&mut st)).is_empty());

    // 同时验证 FlowBook + partition_bom 对当前工艺树能正确切分本地工作台步骤。
    let book = FlowBook::new(&reg, &recipes, &[]);
    let mut pool = IngredientPool::new();
    pool.add_item(StockSource::VaultStock, "plank", 8);
    let bom = solve_targets(
        &book,
        &reg,
        &[BomTarget::new("stick", 4)],
        &PreferredRecipe::new(),
        &pool,
        BomOptions::default(),
    );
    let dispatch = partition_bom(&bom, Some(&book), &patterns, &BTreeMap::new());
    assert!(
        dispatch.has_local_steps(),
        "stick 本身也可由终端本地工作台合成"
    );
}
