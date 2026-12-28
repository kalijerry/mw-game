//! 共用工位：一台设备轮着做两份配方，换型多花时间，靠后的配方先开。

use mw_machine::{FluidIo, Mode, Recipe};
use mw_plant_line::{Conditions, GroupId, Line, Port, Res, TICK_MS};

const AT: [mw_coord::Coord; 3] = [0, 0, 0];

fn layer(id: u32, input: u32, out: u32) -> Recipe {
    Recipe {
        id,
        min_tier: 1,
        inputs: vec![(input, 1)],
        outputs: vec![(out, 1)],
        fluids: FluidIo::default(),
        modes: vec![Mode {
            duration_ms: 1000,
            power: 5,
        }],
    }
}

fn line(machines: i32) -> Line {
    let port = Port { per_second: 1000 };
    let mut line = Line::new(port, port, 64);
    for i in 0..machines {
        let at = [AT[0] + mw_coord::Coord::from(i), 0, 0];
        line.add_device(at, "stepper", &layer(1, 10, 11), 0)
            .unwrap();
        line.add_alternate(at, "stepper", &layer(2, 11, 12), 500)
            .unwrap();
    }
    line
}

fn open() -> Conditions {
    let mut out = Conditions {
        power: 1000,
        ..Conditions::default()
    };
    for recipe in [1, 2] {
        let model = "stepper".to_owned();
        out.open.insert(GroupId { model, recipe }, Vec::new());
    }
    out
}

fn made(line: &Line, res: u32) -> u64 {
    let l = &line.ledger;
    let held = [&l.stock, &l.ready, &l.delivered];
    held.iter().filter_map(|s| s.get(&Res::Item(res))).sum()
}

#[test]
fn one_machine_walks_both_layers_and_pays_for_switching() {
    let mut line = line(1);
    line.offer(Res::Item(10), 2);
    // 头一批不用换型；第二层换一次，回第一层再换一次，再到第二层：4 秒加 3 次半秒。
    line.advance(5500 - TICK_MS, &open());
    assert_eq!(made(&line, 12), 1);
    line.advance(2 * TICK_MS, &open());
    assert_eq!(made(&line, 12), 2);
}

#[test]
fn shared_machines_are_counted_once() {
    let mut line = line(2);
    assert_eq!(line.full_power(), 10);
    line.offer(Res::Item(10), 8);
    line.offer(Res::Item(11), 8);
    line.advance(TICK_MS, &open());
    assert_eq!(line.busy_of("stepper"), 2);
    assert!(line.remove_device([1, 0, 0]));
    assert_eq!(line.busy_of("stepper"), 1);
}

#[test]
fn saving_midway_changes_nothing() {
    let mut a = line(1);
    a.offer(Res::Item(10), 3);
    a.advance(1700, &open());
    let mut b = line(1);
    b.restore(&a.save()).unwrap();
    a.advance(9000, &open());
    b.advance(9000, &open());
    assert_eq!(a.save(), b.save());
}

#[test]
fn short_batches_are_counted_and_saved() {
    let mut line = line(1);
    line.offer(Res::Item(10), 1);
    let mut conditions = open();
    let id = GroupId {
        model: "stepper".to_owned(),
        recipe: 1,
    };
    conditions.open.insert(id, vec![(Res::Item(11), 0)]);
    line.advance(1100, &conditions);
    assert_eq!(line.losses().collect::<Vec<_>>(), [("stepper", 1)]);
    let mut back = self::line(1);
    back.restore(&line.save()).unwrap();
    assert_eq!(back.losses().collect::<Vec<_>>(), [("stepper", 1)]);
}

#[test]
fn a_shared_station_only_asks_for_what_it_last_ran() {
    let mut line = line(1);
    let id = |recipe| GroupId {
        model: "stepper".to_owned(),
        recipe,
    };
    // 从没做过：只催编号最小那份的料。
    assert_eq!(line.wanting(&id(1)), [Res::Item(10)]);
    assert!(line.wanting(&id(2)).is_empty());
    // 做着第二份时，第一份缺料也不催。
    line.offer(Res::Item(11), 1);
    line.advance(TICK_MS, &open());
    assert!(line.wanting(&id(1)).is_empty());
    // 停下以后催上一次做的那份。
    line.advance(2000, &open());
    assert!(line.wanting(&id(1)).is_empty());
    assert_eq!(line.wanting(&id(2)), [Res::Item(11)]);
}
