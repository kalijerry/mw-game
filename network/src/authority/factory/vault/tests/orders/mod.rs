//! 从写卡、下单到机器出货的整条链：装配订单、机器订单、排队、常备库存、读档续做和撤单。

mod power;
mod rig;

use super::*;
use mw_items::ItemRegistry;
use mw_vault_host::OrderState;
use rig::{at, Line, MACHINE};

/// 两块木板出四根木棍。
fn stick(items: &ItemRegistry) -> PatternDraft {
    let plank = items.id("plank").unwrap().0;
    let mut inputs = [None; 9];
    (inputs[0], inputs[3]) = (Some((plank, 1)), Some((plank, 1)));
    PatternDraft {
        inputs,
        ..Default::default()
    }
}

#[test]
fn an_assembly_order_waits_for_materials_then_makes_the_goods() {
    let mut line = Line::new(stick);
    let lines = line.view(None).lines;
    assert!(lines.iter().any(|l| l.key == "stick" && l.craftable));
    let ask = PlanAsk {
        item: "stick".into(),
        qty: 8,
    };
    let plan = line.view(Some(ask.clone())).plan.unwrap();
    assert!(!plan.ready, "仓里没料");
    assert!(plan.rows.iter().any(|r| r.missing > 0));
    assert!(!line.start("stick", 8));

    line.put("plank", 4);
    assert!(line.view(Some(ask)).plan.unwrap().ready);
    assert!(line.start("stick", 8));
    line.run(50);
    let list = line.orders();
    assert_eq!(list[0].state, OrderState::Done);
    // 任务书靠这张清单认出做完的订单，只交出一次。
    assert_eq!(line.host.take_finished_orders(), vec![list[0].id]);
    assert!(line.host.take_finished_orders().is_empty());
    assert_eq!((line.stored("stick"), line.stored("plank")), (8, 0));
    line.cancel(list[0].id);
    assert!(line.orders().is_empty(), "结束的订单能清掉");
}

#[test]
fn a_machine_order_feeds_collects_and_survives_reopening() {
    let mut line = Line::new(|items| {
        let mut draft = PatternDraft {
            processing: true,
            ..Default::default()
        };
        draft.inputs[0] = Some((items.id("vault_resonite_dust").unwrap().0, 2));
        draft.outputs[0] = Some((items.id("vault_rcard_blank").unwrap().0, 3));
        draft
    });
    line.put("vault_resonite_dust", 10);
    assert!(line.start("vault_rcard_blank", 6));
    line.run(3);
    let machine = at(MACHINE);
    let industry = &mut line.host.state.industry;
    let loaded = industry.with_machine(machine, |m| m.input.items()).unwrap();
    assert_eq!(loaded.iter().map(|i| i.1).sum::<u32>(), 2, "先送一批");
    assert_eq!(line.stored("vault_resonite_dust"), 6, "两批的料已扣下");

    line.reopen();
    assert_eq!(line.orders()[0].done, 0);
    let out = line.id("vault_rcard_blank");
    let industry = &mut line.host.state.industry;
    industry
        .with_machine(machine, |m| m.output.insert(out, 3))
        .unwrap();
    line.run(10);
    let order = line.orders()[0].clone();
    assert_eq!((order.done, order.total), (1, 2));
    assert_eq!(line.stored("vault_rcard_blank"), 0, "成品整单做完才入库");

    // 撤单：没开的批次退料，机器里的那批再点一次放弃。
    line.cancel(order.id);
    line.run(3);
    let now = line.orders()[0].state;
    assert!(
        matches!(now, OrderState::Cancelled | OrderState::Cancelling),
        "{now:?}"
    );
    if now == OrderState::Cancelling {
        line.cancel(order.id);
    }
    let order = line.orders()[0].clone();
    assert_eq!(order.state, OrderState::Cancelled);
    assert_eq!((order.done, order.total), (1, 2), "撤掉的批次不算做完");
    assert_eq!(line.stored("vault_resonite_dust"), 6);
    assert_eq!(line.stored("vault_rcard_blank"), 3, "做出来的不丢");
}

#[test]
fn new_orders_queue_first_and_all_finish() {
    let mut line = Line::new(stick);
    line.put("plank", 6);
    for _ in 0..3 {
        assert!(line.start("stick", 4));
    }
    // 下单的那一刻还没拿到开工许可，都在排队；几刻之后依次开工。
    let states: Vec<_> = line.orders().iter().map(|o| o.state).collect();
    assert_eq!(states, [OrderState::Queued; 3]);
    line.run(50);
    assert!(line.orders().iter().all(|o| o.state == OrderState::Done));
    assert_eq!(line.stored("stick"), 12);
}

#[test]
fn a_kept_stock_refills_itself_until_stopped() {
    let mut line = Line::new(stick);
    let keep = |target| VaultOp::Keep {
        item: "stick".into(),
        target,
    };
    assert!(line.op(keep(8)));
    line.run(20);
    let list = line.orders();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].state, OrderState::KeepShort, "没料时只挂着规则");

    line.put("plank", 16);
    line.run(50);
    assert_eq!(line.stored("stick"), 8);
    assert_eq!(line.orders().len(), 1, "做完的自动订单当场清掉");

    // 取走一批，自己补回来。
    let take = |line: &mut Line| {
        let item = "stick".into();
        assert!(line.op(VaultOp::Take { item, qty: 4 }));
    };
    take(&mut line);
    line.run(50);
    assert_eq!(line.stored("stick"), 8);

    // 同一种只有一条规则，再下一次是改目标。
    assert!(line.op(keep(12)));
    line.run(50);
    assert_eq!(line.stored("stick"), 12);

    // 规则随档保存。
    line.reopen();
    let orders = line.orders();
    let rule = orders.iter().find(|o| o.state == OrderState::Keeping);
    line.cancel(rule.expect("规则还在").id);
    take(&mut line);
    line.run(50);
    assert_eq!(line.stored("stick"), 8);
}

#[test]
fn a_query_can_ask_for_a_plan_without_taking_stock() {
    let (_dir, mut st) = server();
    let ask = PlanAsk {
        item: "stick".into(),
        qty: 4,
    };
    let factory = st.factory.as_mut().unwrap();
    let view = factory.vault_view(TERM, Some(ask.clone())).unwrap();
    let plan = view.plan.expect("有计划");
    assert!(plan.ready && plan.ask == ask);
    assert!(plan.rows.iter().any(|r| r.item == "plank" && r.used > 0));
    assert!(view.orders.is_empty());
    let back = TerminalView::decode(&factory.vault_view(TERM, Some(ask)).unwrap().encode());
    assert!(back.unwrap().plan.is_some());
}

mod batch_feed;
mod dispatch;
