use mw_coord::Coord;
use mw_utility_net::{
    solve, Bore, Cell, Class, Flow, Holder, Inlet, Net, Outlet, Pipe, Short, Wrap, FULL_PERMILLE,
    RESERVE_PERMILLE,
};
use std::collections::BTreeMap;

const HIGH_STEAM: u32 = 1;
const STEAM: u32 = 2;
const HOT_WATER: u32 = 3;
const GAS: u32 = 4;
const AIR: u32 = 5;
const UNSUPPORTED: u32 = 99;

fn classify(fluid: u32) -> Option<Class> {
    match fluid {
        HIGH_STEAM => Some(Class::HighSteam),
        STEAM => Some(Class::Steam),
        HOT_WATER => Some(Class::HotWater),
        GAS => Some(Class::Gas),
        AIR => Some(Class::Air),
        _ => None,
    }
}

fn line_from(start: Coord, len: Coord, y: Coord, bore: Bore, wrap: Wrap) -> BTreeMap<Cell, Pipe> {
    (0..len)
        .map(|dx| ([start + dx, y, 0], Pipe { bore, wrap }))
        .collect()
}

fn inlet(at: Cell, fluid: u32, ml: u64) -> Inlet {
    Inlet { at, fluid, ml }
}

fn outlet(at: Cell, holds: Option<u32>, space: u64, priority: u8) -> Outlet {
    Outlet {
        at,
        holds,
        space,
        priority,
    }
}

fn holder(at: Cell, fluid: Option<u32>, stored: u64, capacity: u64) -> Holder {
    Holder {
        at,
        fluid,
        stored,
        capacity,
    }
}

fn assert_flow_eq(a: &Flow, b: &Flow) {
    assert_eq!(a.taken, b.taken);
    assert_eq!(a.given, b.given);
    assert_eq!(a.stored, b.stored);
    assert_eq!(a.vented, b.vented);
    assert_eq!(a.nets, b.nets);
}

#[test]
fn pipe_classes_and_large_bore_leak_div_ceil() {
    let cases = [
        (HIGH_STEAM, Wrap::Bare, Bore::Small, 1, 4),
        (HIGH_STEAM, Wrap::Lagged, Bore::Small, 1, 1),
        (STEAM, Wrap::Bare, Bore::Small, 10, 20),
        (STEAM, Wrap::Lagged, Bore::Small, 10, 4),
        (HOT_WATER, Wrap::Bare, Bore::Small, 10, 10),
        (HOT_WATER, Wrap::Lagged, Bore::Small, 10, 2),
        (GAS, Wrap::Bare, Bore::Large, 10, 2),
        (GAS, Wrap::Lagged, Bore::Large, 10, 2),
        (AIR, Wrap::Bare, Bore::Large, 10, 10),
        (AIR, Wrap::Lagged, Bore::Large, 10, 10),
    ];
    for (fluid, wrap, bore, len, expected_lost) in cases {
        let pipes = line_from(1, len, 0, bore, wrap);
        let ins = [inlet([0, 0, 0], fluid, 500)];
        let outs = [outlet([len, 1, 0], None, 1_000, 1)];
        let flow = solve(&pipes, classify, &ins, &outs, &[]);
        assert_eq!(flow.nets.len(), 1);
        assert_eq!(flow.nets[0].fluid, Some(fluid));
        assert_eq!(flow.nets[0].lost, expected_lost);
        assert_eq!(flow.nets[0].taken, 500);
        assert_eq!(flow.nets[0].delivered, 500 - expected_lost);
        assert_eq!(
            flow.given[0],
            (500 - expected_lost, Some(fluid), Some(Short::Supply))
        );
    }
}

#[test]
fn disconnected_unsupported_and_no_source_nets_isolated() {
    let mut pipes = line_from(0, 3, 0, Bore::Small, Wrap::Lagged);
    pipes.extend(line_from(0, 3, 5, Bore::Small, Wrap::Lagged));
    pipes.extend(line_from(0, 3, 10, Bore::Small, Wrap::Lagged));

    let inlets = [
        inlet([-1, 0, 0], GAS, 200),
        inlet([-1, 10, 0], UNSUPPORTED, 200),
    ];
    let outlets = [
        outlet([2, 1, 0], Some(GAS), 100, 0),
        outlet([2, 6, 0], None, 100, 0),
        outlet([2, 11, 0], None, 100, 0),
        outlet([50, 50, 50], None, 100, 0),
    ];
    let flow = solve(&pipes, classify, &inlets, &outlets, &[]);
    assert_eq!(flow.nets.len(), 3);
    assert_eq!(flow.given[0], (100, Some(GAS), None));
    assert_eq!(flow.given[1], (0, None, Some(Short::NoSource)));
    assert_eq!(flow.given[2], (0, None, Some(Short::Mixed)));
    assert_eq!(flow.given[3], (0, None, Some(Short::NoPipe)));
    assert_eq!(flow.taken, vec![101, 0]);
    assert_eq!(
        flow.nets[0],
        Net {
            fluid: Some(GAS),
            taken: 101,
            delivered: 100,
            lost: 1,
        }
    );
    assert_eq!(flow.nets[1], Net::default());
    assert_eq!(flow.nets[2], Net::default());
}

#[test]
fn incompatible_holder_and_outlet_are_skipped_without_mixing_error() {
    let pipes = line_from(0, 4, 0, Bore::Large, Wrap::Lagged);
    let inlets = [inlet([-1, 0, 0], GAS, 500)];
    let outlets = [
        outlet([1, 1, 0], Some(STEAM), 200, 0),
        outlet([2, 1, 0], None, 200, 0),
    ];
    let holders = [
        holder([0, 1, 0], Some(STEAM), 0, 1_000),
        holder([3, 1, 0], None, 0, 1_000),
    ];
    let flow = solve(&pipes, classify, &inlets, &outlets, &holders);
    assert_eq!(flow.given[0], (0, Some(GAS), None));
    assert_eq!(flow.given[1], (200, Some(GAS), None));
    assert_eq!(flow.stored[0], (0, Some(STEAM)));
    assert_eq!(flow.stored[1], (299, Some(GAS)));
    assert_eq!(flow.taken, vec![500]);
    assert_eq!(flow.nets[0].lost, 1);

    let mut mixed_holders = holders;
    mixed_holders[0].stored = 10;
    let mixed = solve(&pipes, classify, &inlets, &outlets, &mixed_holders);
    assert_eq!(mixed.given[0], (0, None, Some(Short::Mixed)));
    assert_eq!(mixed.given[1], (0, None, Some(Short::Mixed)));
    assert_eq!(mixed.taken, vec![0]);
    assert_eq!(mixed.stored[0], (10, Some(STEAM)));
}

#[test]
fn conservation_across_pool_holder_draw_fill_vent_and_leak() {
    let pipes = line_from(0, 10, 0, Bore::Large, Wrap::Bare);
    let cap = 2_000;
    let reserve_line = cap * RESERVE_PERMILLE / 1000;
    let full_line = cap * FULL_PERMILLE / 1000;

    // Pool covers 0; leak (2 ml) is drawn from holder spare above reserve_line.
    let holders = [holder([5, 1, 0], Some(GAS), reserve_line + 100, cap)];
    let outlets = [outlet([9, 1, 0], None, 150, 1)];
    let flow = solve(&pipes, classify, &[], &outlets, &holders);
    assert_eq!(flow.nets[0].lost, 2);
    assert_eq!(flow.given[0], (98, Some(GAS), Some(Short::Supply)));
    assert_eq!(flow.stored[0], (reserve_line, Some(GAS)));
    assert_eq!(flow.vented[0], 0);
    let holder_draw = holders[0].stored - flow.stored[0].0;
    assert_eq!(holder_draw, flow.nets[0].delivered + flow.nets[0].lost);

    // Surplus fills past FULL_PERMILLE and vents excess.
    let near_full = [holder([5, 1, 0], Some(GAS), full_line - 50, cap)];
    let inlets = [inlet([-1, 0, 0], GAS, 1_000)];
    let fill_flow = solve(&pipes, classify, &inlets, &[], &near_full);
    assert_eq!(fill_flow.stored[0], (full_line, Some(GAS)));
    assert_eq!(fill_flow.vented[0], 200);
    let total_filled = fill_flow.stored[0].0 + fill_flow.vented[0] - near_full[0].stored;
    assert_eq!(fill_flow.taken[0], total_filled + fill_flow.nets[0].lost);
}

#[test]
fn large_64bit_coords_boundary_safety_and_station_order_determinism() {
    let base: Coord = i64::MAX - 2;
    let pipes = line_from(base, 3, i64::MIN, Bore::Small, Wrap::Lagged);
    let inlets = [
        inlet([base, i64::MIN, 0], GAS, 400),
        inlet([base + 2, i64::MIN, 0], GAS, 500),
    ];
    let outlets = [
        outlet([base, i64::MIN + 1, 0], None, 600, 1),
        outlet([base + 1, i64::MIN + 1, 0], None, 600, 1),
    ];
    let holders = [
        holder([base + 2, i64::MIN + 1, 0], None, 0, 1_000),
        holder([base + 1, i64::MIN, 0], None, 0, 1_000),
    ];
    let a = solve(&pipes, classify, &inlets, &outlets, &holders);
    let a_repeat = solve(&pipes, classify, &inlets, &outlets, &holders);
    assert_flow_eq(&a, &a_repeat);

    let b = solve(
        &pipes,
        classify,
        &[inlets[1], inlets[0]],
        &[outlets[1], outlets[0]],
        &[holders[1], holders[0]],
    );
    assert_eq!(a.nets, b.nets);
    assert_eq!((a.given[0].0, a.given[1].0), (b.given[1].0, b.given[0].0));
    assert_eq!((a.taken[0], a.taken[1]), (b.taken[1], b.taken[0]));
    assert_eq!((a.stored[0], a.stored[1]), (b.stored[1], b.stored[0]));
    assert_eq!(a.given[0].0 + a.given[1].0, a.nets[0].delivered);
    assert_eq!(a.given[0].2, Some(Short::Supply));
    assert_eq!(a.given[1].2, Some(Short::Supply));
}

#[test]
fn idle_net_with_no_demand_and_no_room_reports_no_loss() {
    let pipes = line_from(0, 5, 0, Bore::Small, Wrap::Bare);
    let inlets = [inlet([-1, 0, 0], HIGH_STEAM, 300)];
    let outlets = [outlet([4, 1, 0], None, 0, 0)];
    let flow = solve(&pipes, classify, &inlets, &outlets, &[]);
    assert_eq!(flow.given[0], (0, Some(HIGH_STEAM), None));
    assert_eq!(flow.taken, vec![0]);
    assert_eq!(flow.nets[0], Net::default());
}
