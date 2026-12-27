//! 调度控制器：看停工原因、补单、读写信号、开停机器。

use mw_controller::{Controller, Site, Status, Store};
use mw_coord::coord;
use mw_filter::Rule;
use mw_logistics::ItemId;
use mw_program::{from_luau, parse_sentence, print_sentence, to_luau, Names, Program};
use mw_world::BlockPos;

struct Table;
impl Names for Table {
    fn name(&self, key: &str) -> Option<&str> {
        (key == "iron_ingot").then_some("铁锭")
    }
    fn key(&self, word: &str) -> Option<&str> {
        (word == "铁锭").then_some("iron_ingot")
    }
}

/// 一台机器、一路信号和一张记下来的补单表。
struct Plant {
    machine: Status,
    signal: u8,
    orders: Vec<(ItemId, u64)>,
}

impl Site for Plant {
    fn store(&mut self, _: BlockPos) -> Option<Store> {
        None
    }
    fn status(&mut self, pos: BlockPos) -> Option<Status> {
        (pos == machine()).then(|| self.machine.clone())
    }
    fn signal(&mut self) -> u8 {
        self.signal
    }
    fn restock(&mut self, item: ItemId, target: u64) {
        self.orders.push((item, target));
    }
}

fn machine() -> BlockPos {
    BlockPos::new(coord(1), 0, 0)
}

fn plant(machine: Status) -> Plant {
    Plant {
        machine,
        signal: 0,
        orders: Vec::new(),
    }
}

const SOURCE: &str = "\
每 1 秒
  如果 压机 缺料
    补料 压机
  结束
  补单 铁锭 到 64
  如果 信号 至少 8
    停 压机
    发信号 15
  否则
    开 压机
    发信号 0
  结束
  如果 压机, 备用 堵料
  结束
结束
";

fn program() -> Program {
    parse_sentence(SOURCE, &Table).unwrap().program
}

fn select(_: &Rule) -> Vec<u32> {
    vec![7]
}

fn dispatcher() -> Controller {
    let mut c = Controller::dispatcher();
    c.set_program(program(), select).unwrap();
    assert!(c.set_label(machine(), Some("压机".into())));
    c
}

fn step(c: &mut Controller, plant: &mut Plant) {
    let mut budget = 100;
    c.advance_on(1000, plant, &mut budget);
}

#[test]
fn both_text_forms_keep_the_new_statements() {
    let program = program();
    assert_eq!(print_sentence(&program, &Table), SOURCE);
    assert_eq!(from_luau(&to_luau(&program)).unwrap().program, program);
    assert!(program.needs_dispatch());
}

#[test]
fn a_plain_controller_refuses_them() {
    let mut c = Controller::default();
    assert!(c.set_program(program(), select).is_err());
    assert!(c.program().triggers.is_empty());
}

#[test]
fn bad_values_are_rejected() {
    for line in ["发信号 16", "补单 类别 材料 到 4", "补单 铁锭 到 0"] {
        let source = format!("每 1 秒\n{line}\n结束");
        assert!(parse_sentence(&source, &Table).is_err(), "{line}");
    }
}

#[test]
fn a_starved_machine_gets_its_batch_ordered() {
    let mut c = dispatcher();
    let mut p = plant(Status::Missing(vec![(3, 8)]));
    step(&mut c, &mut p);
    assert_eq!(p.orders, [(3, 8), (7, 64)]);
    p.machine = Status::Running;
    p.orders.clear();
    step(&mut c, &mut p);
    assert_eq!(p.orders, [(7, 64)]);
}

#[test]
fn the_signal_stops_and_restarts_machines_across_a_reload() {
    let mut c = dispatcher();
    let mut p = plant(Status::Running);
    p.signal = 8;
    step(&mut c, &mut p);
    assert_eq!(c.stopped().collect::<Vec<_>>(), [machine()]);
    assert_eq!(c.output(), 15);
    let mut c = Controller::load(&c.save(), select).unwrap();
    assert!(c.is_dispatcher());
    assert_eq!(c.stopped().collect::<Vec<_>>(), [machine()]);
    assert_eq!(c.output(), 15);
    p.signal = 0;
    step(&mut c, &mut p);
    assert_eq!(c.stopped().count(), 0);
    assert_eq!(c.output(), 0);
}

#[test]
fn a_new_program_or_a_removed_name_releases_the_machine() {
    let mut p = plant(Status::Running);
    p.signal = 15;
    let mut c = dispatcher();
    step(&mut c, &mut p);
    c.set_label(machine(), None);
    assert_eq!(c.stopped().count(), 0);
    let mut c = dispatcher();
    step(&mut c, &mut p);
    c.set_program(program(), select).unwrap();
    assert_eq!((c.stopped().count(), c.output()), (0, 0));
}
