//! #4389 独立验收单测（配电与工程单）：
//! - 第 30 秒断电 / 50 秒恢复 / 110 秒开通水位算例与配电优先级取舍；
//! - 排出端满罐停泵不耗能；
//! - 并发最后一件只竣工一次且不吞超额物资（含贡献记名与请求去重）。

use crate::orders::{OrderReject, OrderState};
use crate::power::{
    allocate, DrainageAccount, PowerPriority, PowerRequest, BRANCH_CAPACITY_W, LAMP_LOAD_W,
    LIFT_LOAD_W, PUMP_LOAD_W,
};
use crate::rules::{DRY_ML, FLOODED_ML, FREIGHT_LIFT, LIGHTING};

/// 例一：第 30 秒断电 / 50 秒恢复 / 110 秒开通，累计转走 900L、泵耗能 1800。
#[test]
fn blackout_at_30s_recover_at_50s_open_at_110s() {
    let mut d = DrainageAccount {
        grid_powered: true,
        lift_requested: true,
        ..DrainageAccount::default()
    };

    for _ in 0..30 {
        let a = d.step_ms(1_000);
        assert!(a.lamp_on && a.pump_on && !a.lift_on);
        assert_eq!(a.remaining, 5);
        assert_eq!(a.lift_shortfall, 10);
    }
    assert_eq!(d.water_ml, 900_000);
    assert_eq!(d.pump_energy(), 600);
    assert_eq!(d.lamp_energy(), 150);
    assert_eq!(d.lift_energy(), 0);

    d.grid_powered = false;
    for _ in 0..20 {
        let a = d.step_ms(1_000);
        assert!(!a.lamp_on && !a.pump_on && !a.lift_on);
    }
    assert_eq!(d.water_ml, 900_000);
    assert_eq!(d.pump_energy(), 600);

    d.grid_powered = true;
    for _ in 0..60 {
        let a = d.step_ms(1_000);
        assert!(a.pump_on && !a.lift_on);
    }
    assert_eq!(d.water_ml, DRY_ML);
    assert_eq!(d.pumped_ml, 900_000);
    assert_eq!(d.pump_energy(), 1_800);
    assert_eq!(d.lamp_energy(), 450);

    let a = d.step_ms(1_000);
    assert!(a.lamp_on && !a.pump_on && a.lift_on);
    assert_eq!(a.remaining, 10);
    assert_eq!(d.water_ml, DRY_ML);
    assert_eq!(d.pump_energy(), 1_800);
    assert_eq!(d.lift_energy(), LIFT_LOAD_W as u64);
}

/// 切换优先级：支路 30W 不足时可在泵与货梯间切换，缺口精确可见。
#[test]
fn power_priority_switches_between_pump_and_lift() {
    let req = PowerRequest {
        lamp: true,
        pump: true,
        lift: true,
    };
    let pump_first = allocate(BRANCH_CAPACITY_W, req, PowerPriority::PumpFirst);
    assert!(pump_first.lamp_on && pump_first.pump_on && !pump_first.lift_on);
    assert_eq!(pump_first.lamp_used, LAMP_LOAD_W);
    assert_eq!(pump_first.pump_used, PUMP_LOAD_W);
    assert_eq!(pump_first.remaining, 5);
    assert_eq!(pump_first.lift_shortfall, 10);
    assert_eq!(pump_first.pump_shortfall, 0);

    let lift_first = allocate(BRANCH_CAPACITY_W, req, PowerPriority::LiftFirst);
    assert!(lift_first.lamp_on && !lift_first.pump_on && lift_first.lift_on);
    assert_eq!(lift_first.lift_used, LIFT_LOAD_W);
    assert_eq!(lift_first.remaining, 10);
    assert_eq!(lift_first.pump_shortfall, 10);
    assert_eq!(lift_first.lift_shortfall, 0);
}

/// 排出端只有 400L 空位：工作 40 秒停在 800L，禁止继续耗能或提前开门。
#[test]
fn full_discharge_tank_stops_pumping_without_wasting_energy() {
    let mut d = DrainageAccount {
        water_ml: FLOODED_ML,
        output_free_ml: Some(400_000),
        grid_powered: true,
        ..DrainageAccount::default()
    };
    for _ in 0..40 {
        d.step_ms(1_000);
    }
    assert_eq!(d.water_ml, 800_000);
    assert!(d.tank_full());
    assert_eq!(d.remaining_to_open_ml(), 500_000);
    let energy_at_40s = d.pump_energy();
    assert_eq!(energy_at_40s, 800);

    for _ in 0..10 {
        let a = d.step_ms(1_000);
        assert!(!a.pump_on);
    }
    assert_eq!(d.water_ml, 800_000);
    assert_eq!(d.pump_energy(), energy_at_40s);
}

/// 并发最后一件只竣工一次，不吞超额物资，并准确记录贡献者与修订号。
#[test]
fn concurrent_last_item_completes_once_without_swallowing_excess() {
    let mut order = OrderState::new(&LIGHTING);
    let r1 = order.try_deliver(101, "gear", 2, 1_000).unwrap();
    assert_eq!((r1.accepted, r1.returned, r1.completed_now), (2, 0, false));
    let r2 = order.try_deliver(102, "cable", 4, 2_000).unwrap();
    assert!(!r2.completed_now);
    let r3 = order.try_deliver(101, "circuit", 1, 3_000).unwrap();
    assert!(!r3.completed_now);

    let rev_before = order.revision();
    let a = order.try_deliver(201, "gear", 2, 4_000).unwrap();
    assert_eq!(a.accepted, 1);
    assert_eq!(a.returned, 1, "超额 1 件必须原样退回");
    assert!(a.completed_now, "最后一件触发唯一一次竣工");

    let b = order.try_deliver(202, "gear", 2, 4_000).unwrap();
    assert_eq!(b.accepted, 0);
    assert_eq!(b.returned, 2, "并发晚到 2 件不得被吞");
    assert!(!b.completed_now, "不得重复竣工");
    assert_eq!(b.revision, a.revision);

    let stale = order.try_deliver_checked(203, rev_before, "gear", 1, 4_001);
    assert_eq!(
        stale,
        Err(OrderReject::Stale {
            current_rev: a.revision,
            gap: 0,
        })
    );

    assert_eq!(order.contribution_of(101), 3);
    assert_eq!(order.contribution_of(102), 4);
    assert_eq!(order.contribution_of(201), 1);
    assert_eq!(order.contribution_of(202), 0);
    assert_eq!(order.completed_at_ms(), Some(4_000));

    let mut lift = OrderState::new(&FREIGHT_LIFT);
    let first = lift.submit_once(301, 7, "circuit", 1, 5_000).unwrap();
    assert_eq!((first.accepted, first.duplicate), (1, false));
    let dup = lift.submit_once(301, 7, "circuit", 1, 5_001).unwrap();
    assert_eq!((dup.accepted, dup.returned, dup.duplicate), (0, 0, true));
    assert_eq!(lift.contribution_of(301), 1);
}
