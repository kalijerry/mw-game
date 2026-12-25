//! #4389 独立验收单测（持续服务、报告摘要与竣工通关）：
//! - 持续服务订单去重（重复刷新、迟到回执、双终端同时打开）与 599L/600L/到货边界；
//! - 返回报告只读摘要（最长停工原因、批次事件流）；
//! - 竣工通关仅触发一次且读档保留。

use crate::report::{BatchEvent, BatchEventKind, ReportLog, StopReason};
use crate::rules::DRAINAGE;
use crate::service::{
    FilterService, OrderStatus, SERVICE_REORDER_BELOW, SERVICE_TARGET_FILTERS, SERVICE_WINDOW_MS,
    STABLE_SERVICE_CYCLES, WATER_PER_FILTER_ML,
};
use crate::victory::{VictoryInputs, VictoryState};

/// 例二：订单去重（重复刷新、双终端同时打开、迟到回执）与库存互斥对账。
#[test]
fn replenishment_deduplicates_refreshes_dual_terminals_and_late_receipts() {
    let mut svc = FilterService::with_stock(1, 0, 1, 2).unwrap();
    let s = svc.summary();
    assert_eq!(s.target, SERVICE_TARGET_FILTERS);
    assert!(s.usable < SERVICE_REORDER_BELOW);
    assert_eq!(s.committed, 4);
    assert_eq!(s.gap, 2);

    let o1 = svc.request_replenish(10_000, 1).expect("低库存应开单");
    assert_eq!(o1.qty, 2);
    assert_eq!(o1.state, OrderStatus::Open);

    assert!(svc.request_replenish(11_000, 1).is_none());
    assert!(svc.request_replenish(10_000, 2).is_none());

    svc.accept_order(o1.id).unwrap();
    assert!(svc.cancel_order(o1.id).is_err());
    svc.ship_order(o1.id).unwrap();
    assert_eq!(svc.in_transit(), 4);
    assert_eq!(svc.summary().gap, 0);

    assert!(svc.arrive_order(o1.id, 9001).unwrap());
    assert_eq!(svc.on_hand(), 3);
    assert_eq!(svc.in_transit(), 2);

    assert!(!svc.arrive_order(o1.id, 9001).unwrap());
    assert!(!svc.arrive_order(o1.id, 9002).unwrap());
    assert_eq!(svc.on_hand(), 3);
    assert!(svc.request_replenish(15_000, 2).is_none());
}

/// 599L / 600L / 下一份滤材到货三个边界，逐个模拟存读档还原。
#[test]
fn filter_599l_600l_and_arrival_boundaries_survive_restore() {
    let mut svc = FilterService::with_stock(1, 0, 0, 0).unwrap();

    assert_eq!(svc.process_water(599_000), 599_000);
    assert_eq!(svc.current_filter_remaining_ml(), 1_000);
    assert!(!svc.out_of_filter());

    let roundtrip = |s: &FilterService| {
        FilterService::restore(
            s.on_hand(),
            s.reserved(),
            s.in_production(),
            s.in_transit(),
            s.current_filter_remaining_ml(),
            s.total_processed_ml(),
            s.next_order_id(),
            s.active_orders().to_vec(),
            s.settled_orders().clone(),
            s.handled_receipts().clone(),
            s.out_of_filter(),
            s.stable_cycles(),
            s.window_start_ms(),
            s.window_faulted(),
            s.window_processed_ml(),
        )
        .unwrap()
    };

    let mut svc = roundtrip(&svc);
    assert_eq!(svc.current_filter_remaining_ml(), 1_000);

    assert_eq!(svc.process_water(1_000), 1_000);
    assert_eq!(svc.total_processed_ml(), WATER_PER_FILTER_ML);
    assert_eq!(svc.current_filter_remaining_ml(), 0);
    assert!(svc.out_of_filter());
    assert_eq!(svc.process_water(1_000), 0);

    let mut svc = roundtrip(&svc);
    assert!(svc.out_of_filter());
    assert_eq!(svc.total_processed_ml(), WATER_PER_FILTER_ML);

    svc.receive_direct(1);
    assert!(!svc.out_of_filter());
    let mut svc = roundtrip(&svc);
    assert_eq!(svc.process_water(1_000), 1_000);
    assert_eq!(svc.current_filter_remaining_ml(), 599_000);
    assert_eq!(svc.total_processed_ml(), WATER_PER_FILTER_ML + 1_000);
}

/// 返回报告只读摘要：两名玩家各自出发时刻读取，不改状态且能定位最长停工原因。
#[test]
fn return_report_is_read_only_and_finds_longest_stop() {
    let mut log = ReportLog::new();
    log.set_stop(StopReason::NoPower, 10_000);
    log.set_stop(StopReason::None, 30_000);
    log.push(BatchEvent {
        at_ms: 35_000,
        kind: BatchEventKind::PriorityChanged,
        actor: 7,
        qty: 1,
        reason: StopReason::PowerShortage,
    });
    log.set_stop(StopReason::OutOfFilter, 40_000);
    log.set_stop(StopReason::None, 90_000);

    let snap_before = log.clone();
    let r_full = log.summary(0, 100_000, 12, 2, 1);
    assert_eq!(r_full.longest_stop, StopReason::OutOfFilter);
    assert_eq!(r_full.longest_stop_ms, 50_000);

    let r_early = log.summary(0, 36_000, 12, 2, 1);
    assert_eq!(r_early.longest_stop, StopReason::NoPower);
    assert_eq!(r_early.longest_stop_ms, 20_000);
    assert_eq!(log, snap_before, "读取返回报告不得改变状态");
}

/// 竣工通关仅触发一次，且读档后保持锁定不再重发。
#[test]
fn victory_triggers_once_and_persists_across_restore() {
    let mut v = VictoryState::new();
    let not_yet = VictoryInputs {
        lighting_done: true,
        drainage_done: true,
        lift_done: true,
        stable_service_cycles: STABLE_SERVICE_CYCLES - 1,
    };
    assert!(!v.check(not_yet, 180_000));
    assert!(!v.achieved());

    let ready = VictoryInputs {
        lighting_done: true,
        drainage_done: true,
        lift_done: true,
        stable_service_cycles: STABLE_SERVICE_CYCLES,
    };
    assert!(v.check(ready, 240_000), "首次满足条件触发通关");
    assert!(!v.check(ready, 300_000), "二次检查不得重复触发");
    assert_eq!(v.achieved_at_ms(), Some(240_000));

    let mut restored =
        VictoryState::restore(v.achieved(), v.achieved_at_ms(), v.stable_cycles()).unwrap();
    assert!(restored.achieved());
    assert_eq!(restored.achieved_at_ms(), Some(240_000));
    assert!(!restored.check(ready, 360_000));

    let mut svc = FilterService::with_stock(6, 0, 0, 0).unwrap();
    assert!(!svc.advance_window(0, 10_000));
    for i in 1..=STABLE_SERVICE_CYCLES {
        svc.process_water(10_000);
        assert!(svc.advance_window(u64::from(i) * SERVICE_WINDOW_MS, 10_000));
    }
    assert_eq!(svc.stable_cycles(), STABLE_SERVICE_CYCLES);
    assert_eq!(DRAINAGE.len(), 3);
}
