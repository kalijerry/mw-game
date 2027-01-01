use std::collections::BTreeMap;

use mw_gridline::{
    commission_ms, ringed, trace, walk, Cell, Coord, Fault, Ground, Line, Pos, GANTRY, LOW_SPAN,
    MAX_TOWERS, RISE, SITE, TALL_SPAN,
};

#[derive(Default)]
struct Grid(BTreeMap<Pos, Cell>);

impl Ground for Grid {
    fn cell(&self, pos: Pos) -> Cell {
        self.0.get(&pos).copied().unwrap_or(Cell::Air)
    }
}

impl Grid {
    fn set(&mut self, pos: Pos, cell: Cell) {
        self.0.insert(pos, cell);
    }

    fn bay_x(&mut self, pos: Pos, away: Coord) {
        self.set(pos, Cell::Bay);
        self.set([pos[0] + away, pos[1], pos[2]], Cell::Switchgear);
        self.set([pos[0] + 2 * away, pos[1], pos[2]], Cell::Transformer);
    }

    fn line_x(&mut self, base: Pos, gantry: Coord, mid: Coord, far_gap: Coord) -> [Pos; 2] {
        let [x, y, z] = base;
        self.bay_x([x, y, z], -1);
        let t0 = [x + gantry, y, z];
        let t1 = [x + gantry + mid, y, z];
        let far = [x + gantry + mid + far_gap, y, z];
        self.set(t0, Cell::Terminal);
        self.set(t1, Cell::Terminal);
        self.bay_x(far, 1);
        [base, far]
    }
}

#[test]
fn gantry_bounds_and_fault_variants() {
    let mut g = Grid::default();
    let [start, _] = g.line_x([0, 0, 0], GANTRY + 1, 8, 2);
    assert_eq!(trace(&g, start), Err(Fault::NoGantry));
    assert_eq!(walk(&g, start), None);

    let mut g = Grid::default();
    let [start, _] = g.line_x([0, 0, 0], GANTRY, 8, GANTRY);
    let ok = trace(&g, start).unwrap();
    assert_eq!(ok.length, (GANTRY + 8 + GANTRY) as u64);
    assert_eq!(commission_ms(ok.length), ok.length * 500);

    // Missing switchgear on start bay.
    g.0.remove(&[-1, 0, 0]);
    assert_eq!(trace(&g, start), Err(Fault::NoSwitchgear));
    // Walk ignores bay fitting and still reaches the far bay.
    let walked = walk(&g, start).unwrap();
    assert_eq!(walked.far, Some([GANTRY + 8 + GANTRY, 0, 0]));
    assert_eq!(walked.open, None);
    g.set([-1, 0, 0], Cell::Switchgear);

    // Far bay removed -> NoFarBay; far bay unfitted -> FarBay.
    let far_pos = ok.bays[1];
    let end_tower = *ok.towers.last().unwrap();
    g.0.remove(&far_pos);
    assert_eq!(trace(&g, start), Err(Fault::NoFarBay(end_tower)));
    g.set(far_pos, Cell::Bay);
    g.0.remove(&[far_pos[0] + 1, far_pos[1], far_pos[2]]);
    assert_eq!(trace(&g, start), Err(Fault::FarBay(far_pos)));
    // Restore far bay; obstruct clearance behind far bay transformer.
    g.bay_x(far_pos, 1);
    g.set([far_pos[0] + 2, far_pos[1], far_pos[2] + 1], Cell::Other);
    assert_eq!(trace(&g, start), Err(Fault::FarBay(far_pos)));
}

#[test]
fn single_tower_and_cycle_report_broken_without_hanging() {
    let mut g = Grid::default();
    g.bay_x([0, 0, 0], -1);
    g.set([2, 0, 0], Cell::Terminal);
    let w = walk(&g, [0, 0, 0]).unwrap();
    assert_eq!(w.towers, vec![[2, 0, 0]]);
    assert_eq!(w.far, None);
    assert_eq!(w.open, Some([1, 0]));
    assert_eq!(trace(&g, [0, 0, 0]), Err(Fault::Broken([2, 0, 0])));

    // Four corner towers forming a closed loop must stop cleanly.
    let mut loop_g = Grid::default();
    loop_g.bay_x([0, 0, 0], -1);
    loop_g.set([2, 0, 0], Cell::Terminal);
    loop_g.set([6, 0, 0], Cell::Corner);
    loop_g.set([6, 0, 4], Cell::Corner);
    loop_g.set([2, 0, 4], Cell::Corner);
    let lw = walk(&loop_g, [0, 0, 0]).unwrap();
    assert_eq!(lw.towers.len(), 4);
    assert_eq!(lw.far, None);
    assert_eq!(lw.open, None);
    assert_eq!(trace(&loop_g, [0, 0, 0]), Err(Fault::Broken([2, 0, 4])));
}

#[test]
fn elevation_limit_and_tall_tower_span_require_both_ends_tall() {
    let mut g = Grid::default();
    g.bay_x([0, 0, 0], -1);
    g.set([2, 0, 0], Cell::Terminal);
    g.set([10, RISE, 0], Cell::Terminal);
    g.bay_x([12, RISE, 0], 1);
    assert!(trace(&g, [0, 0, 0]).is_ok());

    // Raise one cell past RISE: link breaks.
    let mut too_high = Grid::default();
    too_high.bay_x([0, 0, 0], -1);
    too_high.set([2, 0, 0], Cell::Terminal);
    too_high.set([10, RISE + 1, 0], Cell::Terminal);
    too_high.bay_x([12, RISE + 1, 0], 1);
    assert_eq!(trace(&too_high, [0, 0, 0]), Err(Fault::Broken([2, 0, 0])));

    // Tall span requires both adjacent towers stacked two high.
    let mut span_g = Grid::default();
    span_g.bay_x([0, 0, 0], -1);
    span_g.set([2, 0, 0], Cell::Terminal);
    span_g.set([2, 1, 0], Cell::Terminal);
    span_g.set([2 + TALL_SPAN, 0, 0], Cell::Terminal);
    span_g.bay_x([4 + TALL_SPAN, 0, 0], 1);
    assert_eq!(trace(&span_g, [0, 0, 0]), Err(Fault::Broken([2, 0, 0])));
    span_g.set([2 + TALL_SPAN, 1, 0], Cell::Terminal);
    let tall = trace(&span_g, [0, 0, 0]).unwrap();
    assert_eq!(tall.length, (2 + TALL_SPAN + 2) as u64);

    // One past TALL_SPAN breaks even with both towers stacked.
    let mut over = Grid::default();
    over.bay_x([0, 0, 0], -1);
    over.set([2, 0, 0], Cell::Terminal);
    over.set([2, 1, 0], Cell::Terminal);
    over.set([3 + TALL_SPAN, 0, 0], Cell::Terminal);
    over.set([3 + TALL_SPAN, 1, 0], Cell::Terminal);
    over.bay_x([5 + TALL_SPAN, 0, 0], 1);
    assert_eq!(trace(&over, [0, 0, 0]), Err(Fault::Broken([2, 0, 0])));

    // Low tower body check: LOW_SPAN succeeds, LOW_SPAN + 1 fails.
    let mut low = Grid::default();
    let [s, _] = low.line_x([0, 0, 0], 2, LOW_SPAN, 2);
    assert!(trace(&low, s).is_ok());
    let mut low_over = Grid::default();
    let [s2, _] = low_over.line_x([0, 0, 0], 2, LOW_SPAN + 1, 2);
    assert_eq!(trace(&low_over, s2), Err(Fault::Broken([2, 0, 0])));
}

#[test]
fn ringed_respects_site_boundary_reverse_direction_and_shared_towers() {
    let a = Line {
        bays: [[0, 0, 0], [40, 0, 0]],
        towers: vec![[2, 0, 0], [20, 0, 0], [38, 0, 0]],
        length: 40,
    };
    // Exact SITE boundary with reversed bay order counts as ringed.
    let rev_at_limit = Line {
        bays: [[40, 0, SITE], [0, SITE, 0]],
        towers: vec![[38, 0, SITE], [20, 0, SITE], [2, SITE, 0]],
        length: 40,
    };
    assert!(ringed(&a, [&rev_at_limit]));

    // One cell beyond SITE on any axis is not ringed.
    let beyond_z = Line {
        bays: [[0, 0, SITE + 1], [40, 0, 0]],
        towers: vec![[2, 0, SITE + 1], [20, 0, SITE + 1], [38, 0, 0]],
        length: 40,
    };
    assert!(!ringed(&a, [&beyond_z]));

    // Sharing a tower prevents forming a ring even with disjoint bays.
    let shared_tower = Line {
        bays: [[0, 0, 4], [40, 0, 4]],
        towers: vec![[2, 0, 4], [20, 0, 0], [38, 0, 4]],
        length: 40,
    };
    assert!(!ringed(&a, [&shared_tower]));

    // Sharing a bay prevents forming a ring.
    let shared_bay = Line {
        bays: [[0, 0, 0], [40, 0, 4]],
        towers: vec![[2, 0, 4], [20, 0, 4], [38, 0, 4]],
        length: 40,
    };
    assert!(!ringed(&a, [&shared_bay]));
    assert!(!ringed(&a, []));
}

#[test]
fn large_64bit_coords_symmetry_and_max_towers_cap() {
    let origin: Pos = [5_000_000_000_000, -1_000_000_000_000, 9_000_000_000_000];
    let mut g = Grid::default();
    let [start, end] = g.line_x(origin, 2, 12, 2);
    let forward = trace(&g, start).unwrap();
    let backward = trace(&g, end).unwrap();
    assert_eq!(forward.length, 16);
    assert_eq!(forward.length, backward.length);
    assert_eq!(forward.bays, [backward.bays[1], backward.bays[0]]);
    let mut rev_towers = backward.towers.clone();
    rev_towers.reverse();
    assert_eq!(forward.towers, rev_towers);
    assert_eq!(trace(&g, start), Ok(forward));

    // MAX_TOWERS + 1 stops walk cleanly without panicking.
    let mut long = Grid::default();
    long.bay_x([0, 0, 0], -1);
    long.set([2, 0, 0], Cell::Terminal);
    for i in 1..=(MAX_TOWERS as Coord + 5) {
        long.set([2 + i * 2, 0, 0], Cell::Straight);
    }
    let w = walk(&long, [0, 0, 0]).unwrap();
    assert_eq!(w.towers.len(), MAX_TOWERS + 1);
    assert_eq!(w.far, None);
    assert_eq!(w.open, None);
    assert_eq!(
        trace(&long, [0, 0, 0]),
        Err(Fault::Broken(*w.towers.last().unwrap()))
    );

    // commission_ms saturates instead of overflowing.
    assert_eq!(commission_ms(0), 0);
    assert_eq!(commission_ms(u64::MAX), u64::MAX);
    assert!(Cell::Straight.is_tower() && Cell::Corner.is_tower() && Cell::Terminal.is_tower());
    assert!(!Cell::Air.is_tower() && !Cell::Bay.is_tower() && !Cell::Switchgear.is_tower());
    assert!(!Cell::Transformer.is_tower() && !Cell::Other.is_tower());
}
