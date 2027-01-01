//! `mw-controller` 跨模块接线集成测试：`exec`、`orchestrator`、`save` 与 `site`。

use mw_controller::orchestrator::{
    compute_target_room, export_template, import_template, validate_rule, validate_ruleset,
    CargoKind, Orchestrator, RuleSet, TargetSpec, TargetState, TransferPort, TransferRule,
    MAX_RULES, MAX_TARGETS_PER_RULE,
};
use mw_controller::{Controller, Site, Status, Store, MAX_LABELLED};
use mw_coord::{from_i64, Coord};
use mw_filter::Rule;
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::{ItemId, Stack};
use mw_program::{parse_sentence, Names};
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

struct Table;
impl Names for Table {
    fn name(&self, k: &str) -> Option<&str> {
        ["铁矿", "铜锭"].into_iter().find(|i| *i == k)
    }
    fn key(&self, w: &str) -> Option<&str> {
        ["铁矿", "铜锭"].into_iter().find(|i| *i == w)
    }
}

fn sel(_: &Rule) -> Vec<u32> {
    vec![0, 1]
}
fn far(x: i64, y: i64, z: i64) -> BlockPos {
    let c = |v: i64| -> Coord { from_i64(v).expect("Coord range") };
    BlockPos::new(c(x), c(y), c(z))
}
fn mk_prog(src: &str) -> mw_program::Program {
    parse_sentence(src, &Table).unwrap().program
}
fn step(c: &mut Controller, site: &mut SimpleSite, ms: u32, mut budget: u32) {
    c.advance_on(ms, site, &mut budget);
}
fn chest(slots: usize, cap: u32, items: &[(u32, u32)]) -> Store {
    let mut c = Chest::new(slots, cap);
    for &(item, count) in items {
        assert_eq!(c.give(Stack { item, count }), count);
    }
    Arc::new(RwLock::new(c))
}

struct NoReturnSource(Chest);
impl ItemStore for NoReturnSource {
    fn give(&mut self, s: Stack) -> u32 {
        self.0.give(s)
    }
    fn take(&mut self, n: u32, f: &dyn Fn(u32) -> bool) -> Option<Stack> {
        self.0.take(n, f)
    }
    fn peek(&self, f: &dyn Fn(u32) -> bool) -> Option<Stack> {
        self.0.peek(f)
    }
    fn held(&self, item: u32) -> Option<u32> {
        self.0.held(item)
    }
    fn put_back(&mut self, _: Stack) -> u32 {
        0
    }
}

#[derive(Default)]
struct SimpleSite {
    stores: BTreeMap<BlockPos, Store>,
    statuses: BTreeMap<BlockPos, Status>,
    orders: Vec<(ItemId, u64)>,
}
impl Site for SimpleSite {
    fn store(&mut self, p: BlockPos) -> Option<Store> {
        self.stores.get(&p).cloned()
    }
    fn status(&mut self, p: BlockPos) -> Option<Status> {
        self.statuses.get(&p).cloned()
    }
    fn signal(&mut self) -> u8 {
        0
    }
    fn restock(&mut self, item: ItemId, target: u64) {
        self.orders.push((item, target));
    }
}

#[test]
fn held_items_survive_save_block_new_moves_and_flush_on_room() {
    let (ps, pd) = (far(1_i64 << 35, 64, -12), far((1_i64 << 35) + 4, 64, -12));
    let mut src = Chest::new(2, 64);
    assert_eq!(src.give(Stack { item: 0, count: 15 }), 15);
    let src_s: Store = Arc::new(RwLock::new(NoReturnSource(src)));
    let dst_s = chest(1, 4, &[]);
    let mut c = Controller::default();
    c.set_program(mk_prog("每 1 秒\n从 源 到 目 每次 10\n结束"), sel)
        .unwrap();
    assert!(c.set_label(ps, Some("源".into())) && c.set_label(pd, Some("目".into())));
    let mut site = SimpleSite::default();
    site.stores
        .extend([(ps, src_s.clone()), (pd, dst_s.clone())]);

    let h = |s: &Store| s.read().unwrap().held(0);
    step(&mut c, &mut site, 1_000, 100);
    assert_eq!((h(&src_s), h(&dst_s)), (Some(5), Some(4)));
    assert_eq!(c.held(), &[Stack { item: 0, count: 6 }]);
    let bytes = c.save();
    let mut back = Controller::load(&bytes, sel).unwrap();
    assert_eq!(back.save(), bytes);
    step(&mut back, &mut site, 1_000, 100);
    assert_eq!(h(&src_s), Some(5));
    assert_eq!(back.held(), &[Stack { item: 0, count: 6 }]);
    dst_s.write().unwrap().take(4, &|_| true);
    step(&mut back, &mut site, 1_000, 100);
    assert_eq!(back.held(), &[Stack { item: 0, count: 2 }]);
    assert_eq!((h(&dst_s), h(&src_s)), (Some(4), Some(5)));
    let dst_big = chest(2, 64, &[]);
    site.stores.insert(pd, dst_big.clone());
    step(&mut back, &mut site, 1_000, 100);
    assert!(back.held().is_empty());
    assert_eq!((h(&src_s), h(&dst_big)), (Some(0), Some(7)));
}

#[test]
fn self_move_shared_arc_dedup_and_budget_deferral() {
    let (shared, mid, out) = (
        chest(2, 64, &[(0, 12)]),
        chest(2, 64, &[]),
        chest(2, 64, &[]),
    );
    let x = -(1_i64 << 36);
    let mut c = Controller::default();
    let src = "每 1 秒\n从 甲 到 乙\n从 甲 到 中 每次 4\n结束\n每 1 秒\n从 甲 到 仓 每次 6\n结束";
    c.set_program(mk_prog(src), sel).unwrap();
    let mut site = SimpleSite::default();
    for (dx, l, s) in [
        (0, "甲", &shared),
        (1, "乙", &shared),
        (2, "中", &mid),
        (3, "仓", &out),
    ] {
        let p = far(x + dx, 10, 0);
        c.set_label(p, Some(l.into()));
        site.stores.insert(p, s.clone());
    }
    let h = |s: &Store| s.read().unwrap().held(0);
    step(&mut c, &mut site, 1_000, 1);
    assert_eq!((h(&shared), h(&mid), h(&out)), (Some(8), Some(4), Some(0)));
    step(&mut c, &mut site, 0, 20);
    assert_eq!((h(&shared), h(&mid), h(&out)), (Some(2), Some(4), Some(6)));
}

#[test]
fn dispatcher_status_feed_sum_switch_guard_and_far_coord_save() {
    let (x, z) = (1_i64 << 38, -(1_i64 << 34));
    let (m1, m2, plain) = (far(x, 64, z), far(x + 2, 64, z), far(x + 4, 64, z));
    let prog = mk_prog("每 1 秒\n补料 机\n如果 机 缺电\n停 机\n发信号 11\n否则\n如果 机 停工\n停 箱\n发信号 3\n结束\n结束\n结束");
    let mut c = Controller::dispatcher();
    c.set_program(prog, sel).unwrap();
    for (p, l) in [(m1, "机"), (m2, "机"), (plain, "箱")] {
        c.set_label(p, Some(l.into()));
    }
    let mut site = SimpleSite::default();
    site.statuses.extend([
        (m1, Status::Missing(vec![(2, 5), (5, 3)])),
        (m2, Status::Missing(vec![(2, 7)])),
    ]);
    step(&mut c, &mut site, 1_000, 100);
    assert_eq!(site.orders, [(2, 12), (5, 3)]);
    assert_eq!(c.output(), 3);
    assert!(c.stopped().next().is_none());

    site.statuses
        .extend([(m1, Status::NoPower), (m2, Status::Idle)]);
    step(&mut c, &mut site, 1_000, 100);
    assert_eq!(c.output(), 11);
    assert_eq!(c.stopped().collect::<Vec<_>>(), [m1, m2]);
    let back = Controller::load(&c.save(), sel).unwrap();
    assert!(back.is_dispatcher() && back.output() == 11);
    assert_eq!(back.stopped().collect::<Vec<_>>(), [m1, m2]);
}

#[test]
fn save_rejects_bad_version_trailing_bytes_and_label_limit() {
    let mut d = Controller::dispatcher();
    d.set_program(mk_prog("每 1 秒\n发信号 4\n结束"), sel)
        .unwrap();
    let valid = d.save();
    for ver in [0_u8, 3_u8, 1_u8] {
        let mut b = valid.clone();
        b[0] = ver;
        assert!(Controller::load(&b, sel).is_err());
    }
    let mut trailing = valid;
    trailing.push(0);
    assert!(Controller::load(&trailing, sel).is_err());

    let mut c = Controller::default();
    for i in 0..MAX_LABELLED {
        assert!(c.set_label(far(i as i64, 0, 0), Some("标签".into())));
    }
    let extra = far(MAX_LABELLED as i64 + 1, 0, 0);
    assert!(!c.set_label(extra, Some("超限".into())));
    assert!(c.set_label(far(0, 0, 0), Some("改名".into())));
    assert!(c.set_label(far(0, 0, 0), None) && c.set_label(extra, Some("补位".into())));
}

#[derive(Default)]
struct FluidPort {
    stock: BTreeMap<String, u32>,
}
impl TransferPort for FluidPort {
    fn source_available(&self, l: &str, _: CargoKind, _: Option<&Rule>) -> u32 {
        self.stock.get(l).copied().unwrap_or(0)
    }
    fn target_state(&self, l: &str, _: CargoKind, _: Option<&Rule>) -> TargetState {
        let current_stock = self.stock.get(l).copied().unwrap_or(0);
        TargetState {
            current_stock,
            occupied_slots: 0,
            units_per_slot: 0,
        }
    }
    fn transfer(&mut self, from: &str, to: &str, _: CargoKind, _: Option<&Rule>, n: u32) -> u32 {
        let moved = self.stock.get(from).copied().unwrap_or(0).min(n);
        *self.stock.entry(from.into()).or_default() -= moved;
        *self.stock.entry(to.into()).or_default() += moved;
        moved
    }
}

#[test]
fn template_orchestrator_determinism_congestion_and_validation() {
    let tpl = "# 模板\nmw-orchestrator-v1\n\
rule off enabled=false cargo=item from=bin batch=10 keep=0 every=5 idle=2 backoff=4\n\
  to sink priority=1\n\
rule coolant enabled=true cargo=fluid from=tank batch=20 keep=0 every=5 idle=1 backoff=4\n\
  to coil priority=5 slots=2 max=15\n";
    let rs = import_template(tpl).unwrap();
    assert_eq!(import_template(&export_template(&rs).unwrap()).unwrap(), rs);
    let st0 = TargetState {
        current_stock: 0,
        occupied_slots: 0,
        units_per_slot: 0,
    };
    assert_eq!(compute_target_room(&rs.rules[1].targets[0], st0), 2);

    let mut o1 = Orchestrator::new(rs.clone()).unwrap();
    let mut o2 = Orchestrator::new(rs.clone()).unwrap();
    let (mut p1, mut p2) = (FluidPort::default(), FluidPort::default());
    for t in 0..=10 {
        o1.advance_to(t, &mut p1, 8);
    }
    o2.advance_to(0, &mut p2, 8);
    o2.advance_to(10, &mut p2, 8);
    assert_eq!(o1.stats("coolant").unwrap().current_backoff, 4);
    assert_eq!(o2.stats("coolant").unwrap().current_backoff, 4);
    assert_eq!(o1.stats("off").unwrap().runs, 0);
    p1.stock.insert("tank".into(), 10);
    o1.advance_to(30, &mut p1, 8);
    let st = o1.stats("coolant").unwrap();
    assert_eq!((st.last_moved, st.current_backoff), (2, 1));
    assert_eq!(st.congested_runs, 1);
    let ids: Vec<_> = o1.all_stats().map(|(id, _)| id).collect();
    assert_eq!(ids, ["off", "coolant"]);

    let base = rs.rules[0].clone();
    let tgt = base.targets[0].clone();
    let check_bad = |f: fn(&mut TransferRule, &TargetSpec)| {
        let mut r = base.clone();
        f(&mut r, &tgt);
        assert!(!validate_rule(&r).unwrap_err().to_string().is_empty());
    };
    check_bad(|r, _| r.targets[0].label = r.source_label.clone());
    check_bad(|r, t| r.targets.push(t.clone()));
    check_bad(|r, _| r.interval_ticks = 0);
    check_bad(|r, _| r.max_backoff_mult = 0);
    check_bad(|r, _| r.source_label = "x=12".into());
    check_bad(|r, t| {
        r.targets = (0..=MAX_TARGETS_PER_RULE)
            .map(|i| TargetSpec {
                label: format!("t{i}"),
                ..t.clone()
            })
            .collect()
    });
    let rules = (0..=MAX_RULES)
        .map(|i| TransferRule {
            id: format!("r{i}"),
            ..base.clone()
        })
        .collect();
    assert!(validate_ruleset(&RuleSet { rules }).is_err());
    assert!(!import_template("").unwrap_err().to_string().is_empty());
}
