//! Integration tests covering mw-expedition core invariants across its public API.

use mw_expedition::map::{offset, passage, FREIGHT_LIFT_AT_COORD, GROUND, SECOND_BASE_AT_COORD};
use mw_expedition::orders::{OrderReject, OrderState, MAX_CONTRIBUTORS, MAX_SEEN_REQUESTS};
use mw_expedition::power::{allocate, DrainageAccount, PowerPriority, PowerRequest};
use mw_expedition::report::{BatchEvent, BatchEventKind, ReportLog, StopReason, MAX_REPORT_EVENTS};
use mw_expedition::rules::{pump, Ledger, DRAINAGE, DRY_ML, FLOODED_ML, FREIGHT_LIFT, LIGHTING};
use mw_expedition::service::{
    FilterService, OrderStatus, ReplenishOrder, MAX_ACTIVE_ORDERS, SERVICE_WINDOW_MS,
    STABLE_SERVICE_CYCLES, WATER_PER_FILTER_ML,
};
use mw_expedition::victory::{VictoryInputs, VictoryState};
use mw_expedition::{DistrictBlocks, EXPEDITION_PRESET, STAGE_BLOCKS};
use mw_world::{BlockDef, BlockId, BlockRegistry, Coord};
use std::collections::{BTreeMap, BTreeSet};

struct StubRegistry(BTreeMap<String, BlockId>);

impl StubRegistry {
    fn from_names(names: &[&str]) -> Self {
        Self(
            names
                .iter()
                .enumerate()
                .map(|(i, n)| ((*n).to_string(), BlockId((i + 1) as u32)))
                .collect(),
        )
    }
}

impl BlockRegistry for StubRegistry {
    fn lookup(&self, name: &str) -> Option<BlockId> {
        self.0.get(name).copied()
    }

    fn def(&self, _: BlockId) -> Option<&BlockDef> {
        None
    }

    fn len(&self) -> usize {
        self.0.len()
    }
}

fn try_restore_svc(
    reserved: u32,
    rem_ml: u64,
    next_id: u64,
    orders: Vec<ReplenishOrder>,
) -> Result<FilterService, &'static str> {
    FilterService::restore(
        1,
        reserved,
        0,
        0,
        rem_ml,
        0,
        next_id,
        orders,
        BTreeSet::new(),
        BTreeSet::new(),
        false,
        0,
        None,
        false,
        0,
    )
}

#[test]
fn ledger_and_order_state_reject_invalid_inputs_and_restore_bounds() {
    let mut ledger = Ledger::new(&LIGHTING);
    assert!(ledger.deliver("gear", 0).is_err());
    assert!(ledger.deliver("unknown", 1).is_err());
    assert!(ledger.deliver("gear", 4).is_err());
    assert_eq!(ledger.delivered(), &[0, 0, 0]);
    assert!(Ledger::restore(&LIGHTING, &[0, 0]).is_err());
    assert!(Ledger::restore(&LIGHTING, &[4, 0, 0]).is_err());

    let mut order = OrderState::new(&LIGHTING);
    assert_eq!(
        order.try_deliver(1, "gear", 0, 100),
        Err(OrderReject::ZeroAmount)
    );
    assert_eq!(
        order.try_deliver(1, "sand", 1, 100),
        Err(OrderReject::UnknownItem)
    );
    assert_eq!(
        order.try_deliver_checked(1, 5, "gear", 1, 100),
        Err(OrderReject::Stale {
            current_rev: 0,
            gap: 3
        })
    );

    for req_id in 0..(MAX_SEEN_REQUESTS + 2) as u64 {
        assert!(
            !order
                .submit_once(10, req_id, "gear", 1, req_id)
                .unwrap()
                .duplicate
        );
    }
    assert_eq!(order.seen_requests().len(), MAX_SEEN_REQUESTS);

    let done = Ledger::restore(&LIGHTING, &[3, 4, 1]).unwrap();
    let upgraded = OrderState::from_ledger(done.clone());
    assert!(upgraded.complete() && upgraded.completed_at_ms() == Some(0));

    let (ec, es) = (BTreeMap::new(), BTreeSet::new());
    let l = || Ledger::new(&LIGHTING);
    assert!(OrderState::restore(l(), 0, true, None, ec.clone(), es.clone()).is_err());
    assert!(OrderState::restore(done, 1, false, None, ec.clone(), es.clone()).is_err());
    let too_seen: BTreeSet<(u64, u64)> = (0..=MAX_SEEN_REQUESTS as u64).map(|i| (1, i)).collect();
    assert!(OrderState::restore(l(), 0, false, None, ec, too_seen).is_err());
    let too_contrib: BTreeMap<u64, u32> = (0..=MAX_CONTRIBUTORS as u64).map(|i| (i, 1)).collect();
    assert!(OrderState::restore(l(), 0, false, None, too_contrib, es).is_err());
}

#[test]
fn drainage_conservation_and_step_independence() {
    let run = |step_ms: u64| {
        let mut acc = DrainageAccount {
            water_ml: FLOODED_ML,
            output_free_ml: Some(1_000_000),
            grid_powered: true,
            ..DrainageAccount::default()
        };
        let mut t = 0u64;
        while t < 100_000 {
            let dt = step_ms.min(100_000 - t);
            acc.step_ms(dt);
            assert_eq!(acc.water_ml + acc.pumped_ml, FLOODED_ML);
            assert_eq!(acc.pumped_ml + acc.output_free_ml.unwrap(), 1_000_000);
            t += dt;
        }
        acc
    };
    let (by_1s, by_5s, by_250ms) = (run(1_000), run(5_000), run(250));
    assert_eq!(by_1s.water_ml, DRY_ML);
    assert_eq!(by_1s.water_ml, by_5s.water_ml);
    assert_eq!(by_1s.pumped_ml, by_250ms.pumped_ml);
    assert_eq!(by_1s.pump_run_ms, by_5s.pump_run_ms);
    assert_eq!(pump(FLOODED_ML, 100_000), DRY_ML);

    let req = PowerRequest {
        lamp: true,
        pump: true,
        lift: true,
    };
    let zero = allocate(0, req, PowerPriority::LiftFirst);
    assert!(!zero.lamp_on && !zero.pump_on && !zero.lift_on && zero.remaining == 0);
}

#[test]
fn filter_service_lifecycle_cancel_and_restore_invariants() {
    assert!(FilterService::with_stock(1, 2, 0, 0).is_err());
    let mut svc = FilterService::with_stock(1, 0, 0, 0).unwrap();
    assert!(svc.set_reserved(2).is_err());
    assert!(svc.accept_order(99).is_err() && svc.ship_order(99).is_err());
    assert!(svc.arrive_order(99, 1).is_err() && svc.cancel_order(99).is_err());

    let opened = svc.request_replenish(1_000, 1).unwrap();
    assert_eq!((opened.qty, opened.state), (5, OrderStatus::Open));
    assert_eq!((svc.summary().open_requested, svc.summary().gap), (5, 0));
    assert!(svc.ship_order(opened.id).is_err() && svc.arrive_order(opened.id, 1).is_err());
    assert_eq!(svc.cancel_order(opened.id).unwrap(), 5);
    assert_eq!((svc.summary().open_requested, svc.summary().gap), (0, 5));

    let second = svc.request_replenish(2_000, 2).unwrap();
    svc.accept_order(second.id).unwrap();
    assert!(svc.accept_order(second.id).is_err() && svc.cancel_order(second.id).is_err());
    svc.ship_order(second.id).unwrap();
    assert_eq!(svc.in_transit(), 5);
    assert!(svc.arrive_order(second.id, 501).unwrap());
    assert_eq!((svc.on_hand(), svc.in_transit()), (6, 0));

    assert!(!svc.advance_window(0, 1_000));
    svc.process_water(1_000);
    assert!(svc.advance_window(SERVICE_WINDOW_MS, 1_000));
    assert_eq!(svc.stable_cycles(), 1);
    assert!(!svc.advance_window(2 * SERVICE_WINDOW_MS, 1_000));
    assert_eq!(svc.stable_cycles(), 0);

    assert!(try_restore_svc(2, 0, 1, vec![]).is_err());
    assert!(try_restore_svc(0, WATER_PER_FILTER_ML + 1, 1, vec![]).is_err());
    assert!(try_restore_svc(0, 0, 0, vec![]).is_err());
    assert!(try_restore_svc(0, 0, 1, vec![opened; MAX_ACTIVE_ORDERS + 1]).is_err());
}

#[test]
fn report_log_eviction_and_end_to_end_victory_wiring() {
    let mut log = ReportLog::new();
    for i in 0..(MAX_REPORT_EVENTS + 5) {
        log.push(BatchEvent {
            at_ms: i as u64,
            kind: BatchEventKind::Delivered,
            actor: 1,
            qty: 1,
            reason: StopReason::None,
        });
    }
    assert_eq!(
        (log.events().len(), log.events()[0].at_ms),
        (MAX_REPORT_EVENTS, 5)
    );
    let overflow = vec![log.events()[0]; MAX_REPORT_EVENTS + 1];
    assert!(ReportLog::restore(StopReason::None, None, overflow).is_err());

    log.set_stop(StopReason::MissingParts, 100);
    let len_after_pause = log.events().len();
    log.set_stop(StopReason::MissingParts, 150);
    assert_eq!(log.events().len(), len_after_pause);
    let before = log.clone();
    let summary = log.summary(100, 300, 3, 1, 2);
    assert_eq!(
        (summary.longest_stop, summary.longest_stop_ms),
        (StopReason::MissingParts, 200)
    );
    assert_eq!(log, before);

    assert!(VictoryState::restore(true, None, 0).is_err());
    assert!(VictoryState::restore(false, Some(10), 0).is_err());

    let complete_order = |needs| {
        let mut o = OrderState::new(needs);
        for &(item, need) in needs {
            o.deliver_exact(1, item, need, 10).unwrap();
        }
        o
    };
    let (lighting, drainage, lift) = (
        complete_order(&LIGHTING),
        complete_order(&DRAINAGE),
        complete_order(&FREIGHT_LIFT),
    );
    let mut victory = VictoryState::new();
    for (l, d, f) in [
        (false, true, true),
        (true, false, true),
        (true, true, false),
    ] {
        let missing = VictoryInputs {
            lighting_done: l,
            drainage_done: d,
            lift_done: f,
            stable_service_cycles: STABLE_SERVICE_CYCLES,
        };
        assert!(!victory.check(missing, 500));
    }
    let done = VictoryInputs {
        lighting_done: lighting.complete(),
        drainage_done: drainage.complete(),
        lift_done: lift.complete(),
        stable_service_cycles: STABLE_SERVICE_CYCLES,
    };
    assert!(victory.check(done, 1_000));
    assert!(!victory.check(done, 2_000));
    assert_eq!(victory.achieved_at_ms(), Some(1_000));
}

#[test]
fn map_coords_and_stage_block_resolution() {
    assert_eq!(EXPEDITION_PRESET, "expedition");
    let expected_y: Coord = i64::from(GROUND) + 1;
    assert_eq!(
        (SECOND_BASE_AT_COORD[1], FREIGHT_LIFT_AT_COORD[1]),
        (expected_y, expected_y)
    );
    assert_eq!(offset([1, 2, 3], [4, 0, 5]), [3, -2, 2]);
    assert!(!passage().is_empty());
    assert_eq!(passage(), passage());

    let incomplete = StubRegistry::from_names(&STAGE_BLOCKS[..STAGE_BLOCKS.len() - 1]);
    assert!(DistrictBlocks::resolve(&incomplete).is_err());
    let complete = StubRegistry::from_names(&STAGE_BLOCKS);
    assert!(DistrictBlocks::resolve(&complete).is_ok());
}
