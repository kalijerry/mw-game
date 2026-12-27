//! 热线规则：守恒、和更新频率无关、摆得近比摆得远好、断电只丢料不坏机器。

use mw_decay::table::UNIT;
use mw_decay::{Batch, Cell, Goods, Kind, Line, Nuclide, Run, Site, Supply, Thickness};
use std::collections::BTreeMap;

const TARGET: Site = [0, 0, 0];
const SPLIT: Site = [1, 0, 0];
const LATCH: Site = [2, 0, 0];
const FIX: Site = [3, 0, 0];

fn full() -> Supply {
    Supply {
        powered: true,
        beam: true,
        coolers: 10,
        target: Some(Thickness::Thin),
        neutrons: true,
    }
}

/// 四台各一，挑哪种、打多久可调。
fn line(run: Run, pick: Nuclide) -> Line {
    let mut line = Line::default();
    for (at, kind) in [
        (TARGET, Kind::Target),
        (SPLIT, Kind::Splitter),
        (LATCH, Kind::Latch),
        (FIX, Kind::Fixer),
    ] {
        let mut cell = Cell::new(kind);
        (cell.run, cell.pick) = (run, pick);
        line.cells.insert(at, cell);
    }
    line
}

#[derive(Default, Debug, PartialEq, Eq)]
struct Out {
    island: u32,
    long: u32,
    shards: u32,
    targets: u32,
    neutrons: u32,
}

/// 走 `secs` 秒，两台之间都要 `gap` 秒。
fn run(line: &mut Line, from: u64, secs: u64, gap: u32, supply: impl Fn(Site) -> Supply) -> Out {
    let mut out = Out::default();
    for s in from + 1..=from + secs {
        line.second(
            s,
            &supply,
            |_, _| Some(gap),
            |_, g| match g {
                Goods::UseTarget(_) => out.targets += 1,
                Goods::UseNeutrons => out.neutrons += 1,
                Goods::SpentTarget(_) => {}
                Goods::Island(n) => out.island += n,
                Goods::Long(n) => out.long += n,
                Goods::Shards(n) => out.shards += n,
            },
        );
    }
    out
}

#[test]
fn decay_keeps_the_total_and_always_finishes() {
    let mut b = Batch::fresh(300 * UNIT);
    let mut secs = 0;
    while b.hot() > 0 {
        b.decay();
        secs += 1;
        assert_eq!(b.total(), 300 * UNIT);
        assert!(secs < 3_000);
    }
    assert!(b.long > 0 && b.shards > 0);
}

#[test]
fn half_lives_are_about_six_twenty_and_ninety_seconds() {
    for (nuclide, secs) in Nuclide::ALL.into_iter().zip([6, 20, 86]) {
        let mut b = Batch::default();
        b.live[nuclide as usize] = 1_000 * UNIT;
        (0..secs).for_each(|_| b.decay());
        let left = b.live[nuclide as usize] / UNIT;
        assert!((480..=520).contains(&left), "{nuclide:?} 剩 {left}");
    }
}

/// 离线一口气补算和在线一段一段走，状态和出货一模一样。
#[test]
fn one_long_stretch_equals_many_short_ones() {
    let mut whole = line(Run::Middle, Nuclide::Passing);
    let all = run(&mut whole, 0, 1_800, 3, |_| full());
    let mut parts = line(Run::Middle, Nuclide::Passing);
    let mut sum = Out::default();
    let mut at = 0;
    for step in [1, 7, 60, 333, 1_399] {
        let o = run(&mut parts, at, step, 3, |_| full());
        at += step;
        sum = Out {
            island: sum.island + o.island,
            long: sum.long + o.long,
            shards: sum.shards + o.shards,
            targets: sum.targets + o.targets,
            neutrons: sum.neutrons + o.neutrons,
        };
    }
    assert_eq!(whole, parts);
    assert_eq!(all, sum);
    assert!(all.island > 0, "{all:?}");
}

/// 同一套设备，管道走一秒的明显好过走十五秒的。
#[test]
fn a_short_pipe_beats_a_long_one() {
    let made = |gap| {
        let mut l = line(Run::Short, Nuclide::Fresh);
        run(&mut l, 0, 3_600, gap, |_| full())
    };
    let (near, far) = (made(1), made(15));
    assert!(
        near.island * u32::from(far.targets > 0) >= far.island * 3,
        "近 {near:?} 远 {far:?}"
    );
    let share = |o: &Out| f64::from(o.long + o.shards) / f64::from(o.targets);
    assert!(share(&far) > share(&near), "远的变成副产");
}

/// 快打快抓省时间、多得目标核素；慢打多得副产。
#[test]
fn short_runs_give_nuclei_and_long_runs_give_by_products() {
    let made = |r, n| {
        let mut l = line(r, n);
        run(&mut l, 0, 7_200, 2, |_| full())
    };
    let quick = made(Run::Short, Nuclide::Fresh);
    let slow = made(Run::Long, Nuclide::Near);
    let per = |o: &Out| f64::from(o.island) / f64::from(o.island + o.long + o.shards);
    assert!(per(&quick) > per(&slow), "{quick:?} {slow:?}");
    assert!(slow.long + slow.shards > quick.long + quick.shards);
    assert!(quick.targets > slow.targets * 3, "快打费靶");
}

#[test]
fn a_thick_target_without_coolers_loses_half() {
    let made = |coolers| {
        let mut l = line(Run::Short, Nuclide::Fresh);
        let s = Supply {
            coolers,
            target: Some(Thickness::Thick),
            ..full()
        };
        run(&mut l, 0, 4, 1, |_| s);
        l.cells[&TARGET].batch.total() + l.cells[&TARGET].tray.total()
    };
    assert_eq!(made(3) * 2, made(10));
}

/// 没有稳定化炉可用时锁存柜接着，通电的柜子留得久得多。
#[test]
fn the_latch_buys_time_while_it_has_power() {
    let left = |powered| {
        let mut l = Line::default();
        let mut latch = Cell::new(Kind::Latch);
        latch.batch = Batch::fresh(500 * UNIT);
        l.cells.insert(LATCH, latch);
        let s = Supply {
            powered,
            ..Supply::default()
        };
        run(&mut l, 0, 60, 1, |_| s);
        l.cells[&LATCH].batch.live[0]
    };
    assert!(left(true) > left(false) * 100);
}

/// 少了中子源或断了电，料照样衰变成副产，设备状态还能接着用。
#[test]
fn a_starved_furnace_only_turns_the_charge_into_by_products() {
    let mut l = line(Run::Short, Nuclide::Fresh);
    let dry = |_| Supply {
        neutrons: false,
        ..full()
    };
    let out = run(&mut l, 0, 3_600, 1, dry);
    assert_eq!((out.island, out.neutrons), (0, 0));
    assert!(out.long > 0 && out.shards > 0);
    let after = run(&mut l, 3_600, 600, 1, |_| full());
    assert!(after.island > 0);
}

#[test]
fn an_unlinked_target_keeps_its_batch_and_stops() {
    let mut l = Line::default();
    l.cells.insert(TARGET, Cell::new(Kind::Target));
    let mut used = 0;
    for s in 1..=60 {
        l.second(
            s,
            |_| full(),
            |_, _| None,
            |_, g| used += u32::from(matches!(g, Goods::UseTarget(_))),
        );
    }
    assert!(used <= 2, "没有去处就等料变完，不会一直烧靶：{used}");
}

#[test]
fn a_still_line_can_be_skipped() {
    let mut l = line(Run::Short, Nuclide::Fresh);
    let none = |_: Site| Supply::default();
    assert!(l.is_still(none));
    let before = l.clone();
    run(&mut l, 0, 100, 1, none);
    assert_eq!(l, before);
    assert!(!l.is_still(|_| full()));
    let _: BTreeMap<Site, Cell> = l.cells;
}
