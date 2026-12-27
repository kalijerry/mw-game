use mw_utility_net::{solve, Bore, Cell, Class, Holder, Inlet, Outlet, Pipe, Short, Wrap};
use std::collections::BTreeMap;

const HP: u32 = 1;
const GAS: u32 = 2;

fn class(f: u32) -> Option<Class> {
    match f {
        HP => Some(Class::HighSteam),
        GAS => Some(Class::Gas),
        _ => None,
    }
}

fn line(len: i64, bore: Bore, wrap: Wrap) -> BTreeMap<Cell, Pipe> {
    (1..=len)
        .map(|x| ([x, 0, 0], Pipe { bore, wrap }))
        .collect()
}

fn inlet(ml: u64, fluid: u32) -> Inlet {
    Inlet {
        at: [0, 0, 0],
        fluid,
        ml,
    }
}

fn outlet(x: i64, space: u64, priority: u8) -> Outlet {
    Outlet {
        at: [x, 1, 0],
        holds: None,
        space,
        priority,
    }
}

#[test]
fn lagging_and_short_runs_save_steam() {
    let run = |len, wrap| {
        let pipes = line(len, Bore::Small, wrap);
        let f = solve(
            &pipes,
            class,
            &[inlet(800, HP)],
            &[outlet(len, 1000, 1)],
            &[],
        );
        (f.given[0].0, f.nets[0].lost, f.taken[0])
    };
    assert_eq!(run(20, Wrap::Lagged), (784, 16, 800));
    assert_eq!(run(100, Wrap::Lagged), (720, 80, 800));
    assert_eq!(run(100, Wrap::Bare), (400, 400, 800));
}

#[test]
fn small_bore_limits_and_priority_wins_short_supply() {
    let pipes = line(10, Bore::Small, Wrap::Lagged);
    let f = solve(
        &pipes,
        class,
        &[inlet(3000, GAS)],
        &[outlet(10, 2000, 1)],
        &[],
    );
    assert_eq!((f.given[0].0, f.given[0].2), (1000, Some(Short::Bore)));

    let outs = [outlet(10, 500, 2), outlet(5, 500, 0)];
    let f = solve(&pipes, class, &[inlet(601, GAS)], &outs, &[]);
    assert_eq!(f.given[1].0, 500);
    assert_eq!((f.given[0].0, f.given[0].2), (100, Some(Short::Supply)));
}

#[test]
fn holder_buffers_surplus_keeps_a_reserve_and_vents_the_rest() {
    let pipes = line(10, Bore::Large, Wrap::Lagged);
    let holder = |stored| Holder {
        at: [3, 1, 0],
        fluid: (stored > 0).then_some(GAS),
        stored,
        capacity: 10_000,
    };
    let f = solve(&pipes, class, &[inlet(1002, GAS)], &[], &[holder(0)]);
    assert_eq!((f.stored[0], f.taken[0]), ((1000, Some(GAS)), 1002));

    let f = solve(&pipes, class, &[inlet(2002, GAS)], &[], &[holder(8_500)]);
    // 装到满只收得下 1500，高于九成的 1000 放空，其余留在进口。
    assert_eq!(
        (f.stored[0].0, f.vented[0], f.taken[0]),
        (9_000, 1_000, 1_502)
    );

    // 低位线以下：普通用户拿不到，第 0 级拿得到。
    let f = solve(&pipes, class, &[], &[outlet(10, 500, 1)], &[holder(2_000)]);
    assert_eq!((f.given[0].0, f.stored[0].0), (0, 2_000));
    let f = solve(&pipes, class, &[], &[outlet(10, 500, 0)], &[holder(2_000)]);
    assert_eq!((f.given[0].0, f.stored[0].0), (500, 1_500));
}

#[test]
fn mixed_fluids_stop_the_net_and_order_does_not_matter() {
    let pipes = line(5, Bore::Small, Wrap::Bare);
    let mut second = inlet(100, HP);
    second.at = [2, 1, 0];
    let f = solve(
        &pipes,
        class,
        &[inlet(100, GAS), second],
        &[outlet(5, 100, 1)],
        &[],
    );
    assert_eq!(
        (f.given[0].0, f.given[0].2, f.taken[0]),
        (0, Some(Short::Mixed), 0)
    );

    let outs = [outlet(4, 700, 1), outlet(5, 700, 1)];
    let a = solve(&pipes, class, &[inlet(900, GAS)], &outs, &[]);
    let b = solve(&pipes, class, &[inlet(900, GAS)], &[outs[1], outs[0]], &[]);
    assert_eq!((a.given[0].0, a.given[1].0), (b.given[1].0, b.given[0].0));
}
