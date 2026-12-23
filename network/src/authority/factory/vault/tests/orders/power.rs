//! 订单接通电的真实机器：按配方出货回库网；中途断电、机器输入格堵住时停下，恢复后做完。

use super::rig::{at, Line, GENERATOR, MACHINE};
use super::*;
use mw_vault_host::OrderState;

/// 两个铜矿进粉碎机出三份铜粉，库里备 16 个矿。
fn crushing() -> Line {
    let mut line = Line::new(|items| {
        let mut draft = PatternDraft {
            processing: true,
            ..Default::default()
        };
        draft.inputs[0] = Some((items.id("copper_ore").unwrap().0, 2));
        draft.outputs[0] = Some((items.id("copper_dust").unwrap().0, 3));
        draft
    });
    line.put("copper_ore", 16);
    line
}

fn power(line: &mut Line) {
    line.set(GENERATOR, "base:generator");
    let industry = &mut line.host.state.industry;
    assert!(industry.add_fuel(at(GENERATOR), "coal", 20) > 0);
}

/// 推进到订单进入 `want`，超过两分钟游戏时间算失败。
fn until(line: &mut Line, want: OrderState) {
    for _ in 0..1200 {
        if line.orders()[0].state == want {
            return;
        }
        line.run(1);
    }
    panic!("没等到 {want:?}，当前 {:?}", line.orders()[0]);
}

fn goods(line: &mut Line) -> (u64, u64) {
    (line.stored("copper_dust"), line.stored("copper_ore"))
}

#[test]
fn a_powered_machine_fills_the_order_by_itself() {
    let mut line = crushing();
    power(&mut line);
    assert!(line.start("copper_dust", 12));
    until(&mut line, OrderState::Done);
    assert_eq!(goods(&mut line), (12, 8));
}

#[test]
fn an_order_stops_without_power_and_finishes_when_it_returns() {
    let mut line = crushing();
    power(&mut line);
    assert!(line.start("copper_dust", 12));
    line.run(3);
    line.set(GENERATOR, "base:air");
    line.run(100);
    let order = line.orders()[0].clone();
    assert!(order.done < order.total);
    assert!(
        matches!(order.state, OrderState::NoPower | OrderState::Overdue),
        "{order:?}"
    );
    power(&mut line);
    until(&mut line, OrderState::Done);
    assert_eq!(goods(&mut line), (12, 8));
}

#[test]
fn a_full_machine_holds_the_batch_back_until_there_is_room() {
    let mut line = crushing();
    let ore = line.id("copper_ore");
    let machine = at(MACHINE);
    let industry = &mut line.host.state.industry;
    let filled = industry
        .with_machine(machine, |m| m.input.insert(ore, u32::MAX))
        .unwrap();
    assert!(line.start("copper_dust", 6));
    line.run(5);
    assert_eq!(line.orders()[0].state, OrderState::OutputFull);
    assert_eq!(line.stored("copper_ore"), 12, "料扣在订单里");
    let industry = &mut line.host.state.industry;
    industry
        .with_machine(machine, |m| m.input.extract(ore, filled))
        .unwrap();
    power(&mut line);
    until(&mut line, OrderState::Done);
    assert_eq!(line.stored("copper_dust"), 6);
}
