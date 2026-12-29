use mw_controller::orchestrator::{
    CargoKind, Orchestrator, RuleSet, TargetSpec, TargetState, TransferPort, TransferRule,
    DEFAULT_IDLE_THRESHOLD, DEFAULT_MAX_BACKOFF_MULT,
};
use mw_filter::{Card, Cond, Join, Mode, Rule};
use std::collections::BTreeMap;

#[derive(Default)]
struct Endpoint {
    stock: u32,
    occupied_slots: u32,
    units_per_slot: u32,
    hard_cap: u32,
}

impl Endpoint {
    fn new(stock: u32, occupied_slots: u32, units_per_slot: u32, hard_cap: u32) -> Self {
        Self {
            stock,
            occupied_slots,
            units_per_slot,
            hard_cap,
        }
    }
}

#[derive(Default)]
struct MockPort {
    endpoints: BTreeMap<String, Endpoint>,
    moves: Vec<(String, String, u32)>,
}

impl MockPort {
    fn insert(&mut self, label: &str, ep: Endpoint) {
        self.endpoints.insert(label.to_owned(), ep);
    }

    fn stock(&self, label: &str) -> u32 {
        self.endpoints[label].stock
    }
}

impl TransferPort for MockPort {
    fn source_available(&self, label: &str, _cargo: CargoKind, _filter: Option<&Rule>) -> u32 {
        self.endpoints.get(label).map_or(0, |e| e.stock)
    }

    fn target_state(&self, label: &str, _cargo: CargoKind, _filter: Option<&Rule>) -> TargetState {
        let ep = &self.endpoints[label];
        TargetState {
            current_stock: ep.stock,
            occupied_slots: ep.occupied_slots,
            units_per_slot: ep.units_per_slot,
        }
    }

    fn transfer(
        &mut self,
        from: &str,
        to: &str,
        _cargo: CargoKind,
        _filter: Option<&Rule>,
        amount: u32,
    ) -> u32 {
        let avail = self.endpoints[from].stock;
        let to_ep = &self.endpoints[to];
        let room = to_ep.hard_cap.saturating_sub(to_ep.stock);
        let moved = amount.min(avail).min(room);
        if moved > 0 {
            self.endpoints.get_mut(from).unwrap().stock -= moved;
            self.endpoints.get_mut(to).unwrap().stock += moved;
            self.moves.push((from.to_owned(), to.to_owned(), moved));
        }
        moved
    }
}

fn iron_rule() -> Rule {
    Rule {
        mode: Mode::White,
        join: Join::All,
        cards: vec![Card {
            not: false,
            cond: Cond::Item("iron_ore".into()),
        }],
    }
}

fn base_rule(id: &str, from: &str, targets: Vec<TargetSpec>) -> TransferRule {
    TransferRule {
        id: id.into(),
        enabled: true,
        source_label: from.into(),
        cargo: CargoKind::Item,
        filter: Some(iron_rule()),
        batch_limit: 50,
        source_keep: 0,
        targets,
        interval_ticks: 10,
        idle_threshold: DEFAULT_IDLE_THRESHOLD,
        max_backoff_mult: DEFAULT_MAX_BACKOFF_MULT,
    }
}

#[test]
fn priority_dispatch_fills_highest_first_and_tiebreaks_by_label() {
    let mut rule = base_rule(
        "feed",
        "src",
        vec![
            TargetSpec {
                label: "low".into(),
                priority: 1,
                slot_cap: None,
                max_stock: Some(100),
            },
            TargetSpec {
                label: "high_b".into(),
                priority: 10,
                slot_cap: None,
                max_stock: Some(20),
            },
            TargetSpec {
                label: "high_a".into(),
                priority: 10,
                slot_cap: None,
                max_stock: Some(20),
            },
        ],
    );
    rule.batch_limit = 45;
    let mut orch = Orchestrator::new(RuleSet { rules: vec![rule] }).unwrap();
    let mut port = MockPort::default();
    port.insert("src", Endpoint::new(100, 0, 64, 1000));
    port.insert("high_a", Endpoint::new(0, 0, 64, 1000));
    port.insert("high_b", Endpoint::new(0, 0, 64, 1000));
    port.insert("low", Endpoint::new(0, 0, 64, 1000));

    let report = orch.advance_to(0, &mut port, 16);
    assert_eq!(report.executed_rules, 1);
    assert_eq!(report.moved_units, 45);
    assert_eq!(port.stock("high_a"), 20);
    assert_eq!(port.stock("high_b"), 20);
    assert_eq!(port.stock("low"), 5);
    assert_eq!(port.stock("src"), 55);
}

#[test]
fn slot_cap_and_source_keep_prevent_overfilling() {
    let mut rule = base_rule(
        "cap_test",
        "src",
        vec![TargetSpec {
            label: "dst".into(),
            priority: 5,
            slot_cap: Some(2),
            max_stock: Some(500),
        }],
    );
    rule.batch_limit = 200;
    rule.source_keep = 20;
    let mut orch = Orchestrator::new(RuleSet { rules: vec![rule] }).unwrap();
    let mut port = MockPort::default();
    port.insert("src", Endpoint::new(150, 0, 64, 1000));
    // 已占 1 格，slot_cap=2 => 最多只允许再放 1 格（64 件）
    port.insert("dst", Endpoint::new(10, 1, 64, 1000));

    let r1 = orch.advance_to(0, &mut port, 16);
    assert_eq!(r1.moved_units, 64);
    assert_eq!(port.stock("dst"), 74);
    assert_eq!(port.stock("src"), 86);
    assert_eq!(orch.stats("cap_test").unwrap().congested_runs, 1);

    // 占满 2 格后不再塞入任何货物，并记录拥塞而非空转
    port.endpoints.get_mut("dst").unwrap().occupied_slots = 2;
    let r2 = orch.advance_to(10, &mut port, 16);
    assert_eq!(r2.moved_units, 0);
    let stats = orch.stats("cap_test").unwrap();
    assert_eq!(stats.congested_runs, 2);
    assert_eq!(stats.idle_runs, 0);
}

#[test]
fn idle_backoff_doubles_and_resets_when_work_arrives() {
    let mut rule = base_rule(
        "idler",
        "src",
        vec![TargetSpec {
            label: "dst".into(),
            priority: 1,
            slot_cap: None,
            max_stock: None,
        }],
    );
    rule.interval_ticks = 10;
    rule.idle_threshold = 2;
    rule.max_backoff_mult = 4;
    let mut orch = Orchestrator::new(RuleSet { rules: vec![rule] }).unwrap();
    let mut port = MockPort::default();
    port.insert("src", Endpoint::new(0, 0, 64, 1000));
    port.insert("dst", Endpoint::new(0, 0, 64, 1000));

    orch.advance_to(0, &mut port, 16);
    assert_eq!(orch.effective_interval("idler"), Some(10));
    orch.advance_to(10, &mut port, 16);
    assert_eq!(orch.effective_interval("idler"), Some(20));
    orch.advance_to(30, &mut port, 16);
    assert_eq!(orch.effective_interval("idler"), Some(20));
    orch.advance_to(50, &mut port, 16);
    assert_eq!(orch.effective_interval("idler"), Some(40));
    let stats = orch.stats("idler").unwrap();
    assert_eq!(stats.idle_runs, 4);
    assert_eq!(stats.current_backoff, 4);

    // 来货后立刻恢复基础周期 1x
    port.endpoints.get_mut("src").unwrap().stock = 12;
    orch.advance_to(90, &mut port, 16);
    assert_eq!(port.stock("dst"), 12);
    assert_eq!(orch.effective_interval("idler"), Some(10));
    assert_eq!(orch.stats("idler").unwrap().current_backoff, 1);
}

#[test]
fn global_budget_caps_rules_executed_per_tick() {
    let make = |id: &str, src: &str, dst: &str| {
        base_rule(
            id,
            src,
            vec![TargetSpec {
                label: dst.into(),
                priority: 1,
                slot_cap: None,
                max_stock: None,
            }],
        )
    };
    let ruleset = RuleSet {
        rules: vec![make("r1", "s1", "d1"), make("r2", "s2", "d2")],
    };
    let mut orch = Orchestrator::new(ruleset).unwrap();
    let mut port = MockPort::default();
    for name in ["s1", "s2"] {
        port.insert(name, Endpoint::new(10, 0, 64, 100));
    }
    for name in ["d1", "d2"] {
        port.insert(name, Endpoint::new(0, 0, 64, 100));
    }

    let r1 = orch.advance_to(0, &mut port, 1);
    assert_eq!(r1.executed_rules, 1);
    assert!(r1.budget_exhausted);
    assert_eq!(port.stock("d1"), 10);
    assert_eq!(port.stock("d2"), 0);

    let r2 = orch.advance_to(1, &mut port, 1);
    assert_eq!(r2.executed_rules, 1);
    assert!(!r2.budget_exhausted);
    assert_eq!(port.stock("d2"), 10);
}
