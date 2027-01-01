//! 跨模块接线测试：多格占位、跨大格合并、配套池守恒、工序段隔离、关机语义与 64 位坐标。

use mw_plant_parts::{Module, Piece, Rigs, Role, Span, STATIONS_PER_MODULE};
use mw_world::{BlockDef, BlockId, BlockPos, Coord, Registry};
use std::collections::BTreeSet;

fn pos(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn station(tag: usize, needs: &[Module]) -> Piece<'_> {
    Piece {
        span: Span::default(),
        role: Role::Station { tag, needs },
    }
}

fn station_span(span: Span, tag: usize, needs: &[Module]) -> Piece<'_> {
    Piece {
        span,
        role: Role::Station { tag, needs },
    }
}

fn module(kind: Module) -> Piece<'static> {
    Piece {
        span: Span::default(),
        role: Role::Module(kind),
    }
}

fn module_span(span: Span, kind: Module) -> Piece<'static> {
    Piece {
        span,
        role: Role::Module(kind),
    }
}

fn box_span(min: [Coord; 3], max: [Coord; 3]) -> Span {
    Span { min, max }
}

fn assert_station_partition(rigs: &Rigs, all_positions: &[BlockPos]) {
    let ready = rigs.ready();
    let idle = rigs.idle();
    let mut seen_ready = 0usize;
    let mut seen_lacking = 0usize;
    for &p in all_positions {
        let rig = rigs.of(p).expect("registered piece must belong to a rig");
        if rig.lacking.contains_key(&p) {
            seen_lacking += 1;
            assert!(!ready.contains_key(&p));
            assert!(idle.contains(&rig.stations[&p]));
        } else {
            seen_ready += 1;
            assert_eq!(ready.get(&p), rig.stations.get(&p));
        }
    }
    assert_eq!(seen_ready + seen_lacking, all_positions.len());
    assert_eq!(ready.len(), seen_ready);
}

#[test]
fn span_of_reads_single_and_multicell_blocks_from_world_registry() {
    let mut reg = Registry::new();
    let single = reg
        .register(BlockDef::solid("plant_test:single", 100))
        .unwrap();
    assert_eq!(Span::of(&reg, single), Span::default());
    assert_eq!(Span::of(&reg, BlockId(9999)), Span::default());

    let north = reg
        .register_body(
            BlockDef::solid("plant_test:unit", 100),
            &[[1, 0, 0], [0, 1, 0], [1, 1, 0], [0, 0, 1]],
        )
        .unwrap();
    let east = BlockId(north.0 + 1);
    let span_n = Span::of(&reg, north);
    let span_e = Span::of(&reg, east);
    assert_eq!(span_n, box_span([0, 0, 0], [1, 1, 1]));
    assert_eq!(span_e.covered(pos(10, 20, 30)).count(), 8);
    assert_ne!(span_n.min, span_e.min, "east turn rotates offsets");
}

#[test]
fn span_covered_enumerates_bounds_at_large_64bit_coords() {
    let base: Coord = 1_000_000_000_000;
    let span = box_span([-1, 0, 2], [1, 1, 3]);
    let home = pos(base, -base, base + 5);
    let covered: BTreeSet<_> = span.covered(home).collect();
    assert_eq!(covered.len(), 3 * 2 * 2);
    assert!(covered.contains(&pos(base - 1, -base, base + 7)));
    assert!(covered.contains(&pos(base + 1, -base + 1, base + 8)));
    assert!(!covered.contains(&pos(base + 2, -base, base + 7)));
}

#[test]
fn multicell_pieces_join_across_pile_boundary_only_on_shared_face() {
    let x_edge: Coord = 1_000_000_000_015;
    let a = pos(x_edge, 0, 0);
    let b = pos(x_edge + 1, 0, 0);
    let corner = pos(x_edge + 1, 1, 2);
    let edge = pos(x_edge + 2, 1, 0);
    let needs = [Module::Cooler];
    let pieces = [
        (a, station_span(box_span([0, 0, 0], [0, 0, 1]), 1, &needs)),
        (
            b,
            module_span(box_span([0, 0, 0], [0, 0, 1]), Module::Cooler),
        ),
        (corner, station(2, &needs)),
        (edge, station(3, &needs)),
    ];
    let rigs = Rigs::assemble(pieces, &BTreeSet::new());
    assert_eq!(rigs.of(a), rigs.of(b));
    assert_ne!(rigs.of(a), rigs.of(corner));
    assert_ne!(rigs.of(a), rigs.of(edge));
    assert_eq!(rigs.ready().into_values().collect::<Vec<_>>(), [1]);
    assert_eq!(rigs.idle(), BTreeSet::from([2, 3]));
    assert_station_partition(&rigs, &[a, corner, edge]);
}

#[test]
fn bridging_piece_merges_two_groups_and_pools_modules() {
    let needs = [Module::Pump, Module::Loader];
    let left_s = pos(0, 0, 0);
    let left_m = pos(0, 0, 1);
    let right_s = pos(2, 0, 0);
    let right_m = pos(2, 0, 1);
    let bridge = pos(1, 0, 0);

    let apart = Rigs::assemble(
        [
            (left_s, station(10, &needs)),
            (left_m, module(Module::Pump)),
            (right_s, station(20, &needs)),
            (right_m, module(Module::Loader)),
        ],
        &BTreeSet::new(),
    );
    assert!(apart.ready().is_empty());
    assert_eq!(
        apart.lacking(),
        BTreeSet::from([Module::Pump, Module::Loader])
    );

    let joined = Rigs::assemble(
        [
            (left_s, station(10, &needs)),
            (left_m, module(Module::Pump)),
            (right_s, station(20, &needs)),
            (right_m, module(Module::Loader)),
            (bridge, module(Module::Furnace)),
        ],
        &BTreeSet::new(),
    );
    assert_eq!(joined.of(left_s), joined.of(right_s));
    assert_eq!(joined.ready().into_values().collect::<Vec<_>>(), [10, 20]);
    assert!(joined.idle().is_empty());
    assert!(joined.lacking().is_empty());
}

#[test]
fn stages_are_isolated_and_short_station_does_not_waste_partial_stock() {
    let both = [Module::Control, Module::Stage("anneal")];
    let only_stage = [Module::Stage("anneal")];
    let wrong_stage = [Module::Stage("quench")];
    let mut pieces = vec![
        (pos(0, 0, -1), module(Module::Control)),
        (pos(1, 0, -1), module(Module::Stage("anneal"))),
        (pos(2, 0, -1), module(Module::Stage("anneal"))),
    ];
    let mut stations = Vec::new();
    for i in 0..STATIONS_PER_MODULE as Coord {
        let p = pos(i, 0, 0);
        pieces.push((p, station(i as usize, &both)));
        stations.push(p);
    }
    // 5 号工位缺 Control，不能白白占掉剩余的 anneal 额度。
    let blocked = pos(STATIONS_PER_MODULE as Coord, 0, 0);
    pieces.push((blocked, station(100, &both)));
    stations.push(blocked);
    // 6 号工位只要 anneal，应能吃到上面留下的额度。
    let runs_on_saved = pos(STATIONS_PER_MODULE as Coord + 1, 0, 0);
    pieces.push((runs_on_saved, station(101, &only_stage)));
    stations.push(runs_on_saved);
    // 7 号工位要 quench，与 anneal 互不相通。
    let wrong = pos(STATIONS_PER_MODULE as Coord + 2, 0, 0);
    pieces.push((wrong, station(102, &wrong_stage)));
    stations.push(wrong);

    let rigs = Rigs::assemble(pieces, &BTreeSet::new());
    assert_station_partition(&rigs, &stations);
    assert!(rigs.ready().contains_key(&runs_on_saved));
    assert_eq!(
        rigs.of(blocked).unwrap().lacking.get(&blocked),
        Some(&BTreeSet::from([Module::Control]))
    );
    assert_eq!(
        rigs.of(wrong).unwrap().lacking.get(&wrong),
        Some(&BTreeSet::from([Module::Stage("quench")]))
    );
}

#[test]
fn switched_off_flag_only_triggers_for_control_shortage() {
    let ctrl_pos = pos(0, 0, 1);
    let pwr_pos = pos(1, 0, 1);
    let s1 = pos(0, 0, 0);
    let needs_pwr = [Module::Power];
    let needs_ctrl = [Module::Control];

    let pwr_off = Rigs::assemble(
        [
            (s1, station(1, &needs_pwr)),
            (pwr_pos, module(Module::Power)),
        ],
        &BTreeSet::from([pwr_pos]),
    );
    assert!(pwr_off.ready().is_empty());
    assert!(
        !pwr_off.switched_off(),
        "non-control module off is not switched_off"
    );

    let ctrl_backup = Rigs::assemble(
        [
            (s1, station(1, &needs_ctrl)),
            (ctrl_pos, module(Module::Control)),
            (pos(1, 0, 1), module(Module::Control)),
        ],
        &BTreeSet::from([ctrl_pos]),
    );
    assert_eq!(ctrl_backup.ready().len(), 1);
    assert!(!ctrl_backup.switched_off(), "backup control prevents wait");

    let mut overflow = vec![
        (ctrl_pos, module(Module::Control)),
        (pos(-1, 0, 1), module(Module::Control)),
    ];
    for i in 0..(STATIONS_PER_MODULE as Coord + 1) {
        overflow.push((pos(i, 0, 0), station(i as usize, &needs_ctrl)));
    }
    let ctrl_short = Rigs::assemble(overflow, &BTreeSet::from([ctrl_pos]));
    assert_eq!(ctrl_short.ready().len(), STATIONS_PER_MODULE);
    assert!(ctrl_short.switched_off());
}

#[test]
fn whole_machine_and_unknown_off_entries_preserve_invariants() {
    let whole_pos = pos(0, 0, 0);
    let extra_off = pos(999, 999, 999);
    let rigs = Rigs::assemble(
        [
            (whole_pos, station(42, &[])),
            (pos(1, 0, 0), module(Module::Control)),
        ],
        &BTreeSet::from([whole_pos, extra_off]),
    );
    assert_eq!(rigs.ready().into_values().collect::<Vec<_>>(), [42]);
    assert!(rigs.idle().is_empty());
    assert!(rigs.lacking().is_empty());
    assert!(!rigs.switched_off());
    assert_eq!(rigs.of(extra_off), None);

    let empty = Rigs::assemble([], &BTreeSet::from([extra_off]));
    assert!(empty.ready().is_empty());
    assert!(empty.idle().is_empty());
    assert!(empty.lacking().is_empty());
    assert!(!empty.switched_off());
    assert_eq!(empty.of(whole_pos), None);
}

#[test]
fn duplicate_needs_consume_multiple_slots_and_order_is_deterministic() {
    let double_ctrl = [Module::Control, Module::Control];
    let base: Coord = -500_000_000_000;
    let ctrl = pos(base, 0, 1);
    let stations: Vec<_> = (0..3)
        .map(|i: Coord| (pos(base + i, 0, 0), 30 - i as usize))
        .collect();
    let mut forward = vec![(ctrl, module(Module::Control))];
    for &(p, tag) in &stations {
        forward.push((p, station(tag, &double_ctrl)));
    }
    let mut reversed = forward.clone();
    reversed.reverse();

    let a = Rigs::assemble(forward, &BTreeSet::new());
    let b = Rigs::assemble(reversed, &BTreeSet::new());
    assert_eq!(a.ready(), b.ready());
    assert_eq!(a.idle(), b.idle());
    assert_eq!(a.lacking(), b.lacking());
    // 1 台控制柜共 4 个名额，双倍需求只能同时带 2 台，第 3 台等待。
    assert_eq!(a.ready().len(), STATIONS_PER_MODULE / 2);
    assert_eq!(a.idle(), BTreeSet::from([28]));
    assert_eq!(a.lacking(), BTreeSet::from([Module::Control]));
}
