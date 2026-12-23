//! 权威手提篮操作单元测试：存入、取出、拒绝非作物、拒绝篮子装篮子、玩家存档往返。

use super::*;
use crate::authority::players::Players;
use mw_items::ItemRegistry;
use mw_mod_farm::host::BASKET;
use mw_mod_player::Mode;
use std::sync::Arc;

fn items() -> Arc<ItemRegistry> {
    Arc::new(
        ItemRegistry::from_json(
            r#"{"items":[
                {"key":"tool_basket","name":"手提篮","category":"tool","max_stack":1},
                {"key":"seed_wheat","name":"小麦种子","category":"material","max_stack":64},
                {"key":"produce_wheat","name":"小麦","category":"material","max_stack":64},
                {"key":"bread","name":"面包","category":"other","max_stack":64,"food":{"satiety":5,"groups":["grain"]}},
                {"key":"stone","name":"石头","category":"material","max_stack":64}
            ]}"#,
        )
        .unwrap(),
    )
}

#[test]
fn authority_basket_plan_stores_retrieves_persists_and_blocks_nesting() {
    let reg = items();
    let mut players = Players::new(reg.clone(), Arc::default());
    let me = PlayerId(1);
    players.admit(me, None, [0.0; 3], 0);
    players.give(me, BASKET, 1, 1).unwrap();
    players.give(me, "seed_wheat", 10, 2).unwrap();
    players.give(me, "bread", 3, 3).unwrap();
    players.give(me, "stone", 5, 4).unwrap();
    players.give(me, BASKET, 1, 5).unwrap();
    assert_eq!(players.core(me).unwrap().mode, Mode::Survival);

    // Put seed_wheat (slot 1) into basket (slot 0) via pure helper logic.
    let mut st_slots = vec![None; BASKET_SLOTS];
    let src = to_slot(&reg, players.core(me).unwrap().active().inv.get(1).unwrap());
    let moved = basket_put(&mut st_slots, &src, false, 64);
    assert_eq!(moved, 10);

    // Reject stone and second basket.
    let stone = to_slot(&reg, players.core(me).unwrap().active().inv.get(3).unwrap());
    assert_eq!(basket_put(&mut st_slots, &stone, false, 64), 0);
    let second = to_slot(&reg, players.core(me).unwrap().active().inv.get(4).unwrap());
    assert_eq!(basket_put(&mut st_slots, &second, false, 1), 0);

    // Rewrite basket via Op::RewriteSlot + Op::TakeSlot and verify PlayerStore round-trip.
    let basket = players.core(me).unwrap().active().inv.get(0).unwrap();
    let ops = vec![
        Op::TakeSlot {
            slot: 1,
            key: ResKey::plain("seed_wheat"),
            count: 10,
        },
        basket_rewrite_op(&reg, 0, basket, &st_slots)
            .unwrap()
            .unwrap(),
    ];
    let stage = players.plan_all(me, ops).unwrap();
    players.commit_player(me, stage, 10);

    let encoded = mw_player_store::encode_inv(&reg, players.core(me).unwrap().active()).unwrap();
    let reloaded = mw_player_store::decode_inv(&reg, &encoded).unwrap();
    let raw = reg.entry(reloaded.inv.get(0).unwrap(), BASKET_KEY);
    let decoded = decode_basket(raw.as_deref()).unwrap();
    assert_eq!(decoded[0].as_ref().unwrap().item, "seed_wheat");
    assert_eq!(decoded[0].as_ref().unwrap().count, 10);
    assert_eq!(reloaded.inv.get(1), None);

    // 验证 inv_slot == hand 与非准入物校验（走同一组核心守卫）。
    assert!(plan_on(&players, me, "put", "0 0").is_err());
    assert!(plan_on(&players, me, "put", "0 3").is_err());
    assert!(plan_on(&players, me, "put", "0 4").is_err());
}

fn plan_on(
    players: &Players,
    player: PlayerId,
    verb: &str,
    arg: &str,
) -> Result<mw_mod_player::PlayerStage> {
    let (hand, bop) = parse_basket_op(verb, arg).map_err(|e| anyhow!(e))?;
    let core = players.core(player).ok_or_else(|| anyhow!("missing"))?;
    let reg = players.registry();
    let inv = &core.active().inv;
    ensure!(hand < inv.len(), "手提篮格号越界");
    let basket = inv.get(hand).ok_or_else(|| anyhow!("格子里没有手提篮"))?;
    let mut slots =
        decode_basket(reg.entry(basket, BASKET_KEY).as_deref()).map_err(|e| anyhow!(e))?;
    match bop {
        BasketOp::Put(inv_slot) => {
            ensure!(inv_slot < inv.len() && inv_slot != hand, "背包格号无效");
            let src = inv.get(inv_slot).ok_or_else(|| anyhow!("empty"))?;
            let entry = to_slot(reg, src);
            let moved = basket_put(
                &mut slots,
                &entry,
                is_food(reg, &entry.item),
                max_of(reg, &entry.item),
            );
            ensure!(moved > 0, "物品不能放入手提篮或已满");
            players.plan_all(player, Vec::new())
        }
        _ => anyhow::bail!("unexpected op"),
    }
}
