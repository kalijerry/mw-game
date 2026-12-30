//! 流体管网接线集成测试：路由分配、多分支守恒、拒收边界、步长确定性与远坐标一致性。

use mw_coord::{coord, Coord};
use mw_logistics::belt::Segment;
use mw_logistics::fluid::{FluidLine, FluidSegment};
use mw_logistics::route::{Arbiter, FastestPath, RoundRobin, Router, ShortestPath, Topology};
use mw_logistics::store::Tank;
use mw_logistics::tier::{Class, Heat, Material, PipeRules, Size, TierRules};
use mw_logistics::{Blocked, Cell, FluidId};
use mw_payload::{BlockEntityPayload, ItemKeys, PayloadError, Writer};
use std::collections::{BTreeMap, BTreeSet};

const WATER: FluidId = 1;
const OIL: FluidId = 2;

struct NoKeys;
impl ItemKeys for NoKeys {
    fn key_of(&self, _: u32) -> Option<String> {
        None
    }
    fn id_of(&self, _: &str) -> Option<u32> {
        None
    }
}

struct SparseGrid {
    cells: BTreeSet<Cell>,
    reverse: bool,
}

impl SparseGrid {
    fn new(cells: impl IntoIterator<Item = Cell>, reverse: bool) -> Self {
        Self {
            cells: cells.into_iter().collect(),
            reverse,
        }
    }
}

impl Topology for SparseGrid {
    fn neighbors(&self, c: Cell, out: &mut Vec<Cell>) {
        let mut dirs = [(0, 1), (0, -1), (1, 1), (1, -1), (2, 1), (2, -1)];
        if self.reverse {
            dirs.reverse();
        }
        for (axis, delta) in dirs {
            let mut next = c;
            next[axis] += coord(delta);
            if self.cells.contains(&next) {
                out.push(next);
            }
        }
    }
}

fn far_origin() -> Cell {
    [5_000_000_000, 128, -3_000_000_000]
}

fn at(b: Cell, dx: Coord, dy: Coord, dz: Coord) -> Cell {
    [b[0] + dx, b[1] + dy, b[2] + dz]
}

fn filled_tank(fluid: FluidId, amount: u32, capacity: u32) -> Tank {
    let mut tank = Tank::new(capacity);
    assert_eq!(tank.fill(fluid, amount), Ok(amount));
    tank
}

#[test]
fn pipe_route_and_pumped_branches_conserve_fluid() {
    let origin = far_origin();
    let branch_a_end = at(origin, 2, 1, 0);
    let branch_b_end = at(origin, 2, -1, 0);
    let cells = [
        at(origin, 0, 0, 0),
        at(origin, 1, 0, 0),
        at(origin, 2, 0, 0),
        branch_a_end,
        branch_b_end,
    ];
    let topo = SparseGrid::new(cells, false);

    let path_a = ShortestPath.route(&topo, origin, branch_a_end).unwrap();
    let path_b = ShortestPath.route(&topo, origin, branch_b_end).unwrap();
    assert_eq!((path_a.len(), path_b.len()), (4, 4));

    let mat = Material {
        class: Class::Metal,
        tier: 1,
    };
    let seg = TierRules.fluid_segment(mat, Size::Standard).unwrap();
    let mut line_a = FluidLine::new(vec![seg; path_a.len() - 1]);
    let mut line_b = FluidLine::new(vec![seg; path_b.len() - 1]);
    line_a.require_receiver_space();
    line_b.require_receiver_space();

    let initial = 10_000;
    let mut src = filled_tank(WATER, initial, initial);
    let (mut dst_a, mut dst_b) = (Tank::new(6_000), Tank::new(6_000));
    let mut rr = RoundRobin::default();

    for _ in 0..20 {
        let (line, dst) = if rr.pick(&[1, 2]) == 1 {
            (&mut line_a, &mut dst_a)
        } else {
            (&mut line_b, &mut dst_b)
        };
        line.advance(100, &mut src, dst);
    }

    assert!(dst_a.amount() > 0 && dst_b.amount() > 0);
    assert_eq!(
        src.amount() + line_a.in_transit() + line_b.in_transit() + dst_a.amount() + dst_b.amount(),
        initial
    );

    let drained_a = line_a.drain().unwrap_or((WATER, 0)).1;
    let drained_b = line_b.drain().unwrap_or((WATER, 0)).1;
    assert_eq!(
        src.amount() + drained_a + drained_b + dst_a.amount() + dst_b.amount(),
        initial
    );
}

#[test]
fn rejects_wrong_fluid_full_sink_overheat_disconnected_and_bad_payload() {
    let mut line = FluidLine::new(vec![FluidSegment::tier(0); 2]);
    let mut src_water = filled_tank(WATER, 1_000, 1_000);
    let mut sink = Tank::new(50);
    line.advance(100, &mut src_water, &mut sink);
    assert_eq!(line.fluid(), Some(WATER));

    // 错液：管内已有液体时拒收第二种液体。
    let mut src_oil = filled_tank(OIL, 500, 500);
    line.advance(100, &mut src_oil, &mut sink);
    assert_eq!(src_oil.amount(), 500);
    assert_eq!(line.blocked, Some(Blocked::FluidMismatch));
    assert_eq!(
        filled_tank(WATER, 10, 100).fill(OIL, 5),
        Err(Blocked::FluidMismatch)
    );

    // 满槽：普通管线将多余液体留在管内并报 ReceiverFull。
    let mut src_more = filled_tank(WATER, 5_000, 5_000);
    line.advance(10_000, &mut src_more, &mut sink);
    assert_eq!(sink.amount(), 50);
    assert_eq!(line.blocked, Some(Blocked::ReceiverFull));
    assert_eq!(
        src_water.amount() + src_more.amount() + line.in_transit() + sink.amount(),
        6_000
    );

    // 泵件模式：管内在途与目标已存之和达到上限后立即停止抽取。
    let mut pumped = FluidLine::new(vec![FluidSegment::tier(0); 2]);
    pumped.require_receiver_space();
    let mut p_src = filled_tank(WATER, 2_000, 2_000);
    let mut p_dst = Tank::new(250);
    pumped.advance(5_000, &mut p_src, &mut p_dst);
    assert_eq!(p_dst.amount(), 250);
    assert_eq!(pumped.in_transit(), 0);
    assert_eq!(p_src.amount(), 1_750);
    assert_eq!(pumped.blocked, Some(Blocked::ReceiverFull));

    // 超温拒收：耐温等级低于流体热度时不抽取任何流体。
    let mut cool_line = FluidLine::new(vec![FluidSegment::tier(0); 2]);
    cool_line.rating = Heat::Ambient;
    cool_line.source_heat = Heat::Hot;
    let mut hot_src = filled_tank(OIL, 1_000, 1_000);
    let mut hot_dst = Tank::new(1_000);
    cool_line.advance(500, &mut hot_src, &mut hot_dst);
    assert_eq!(hot_src.amount(), 1_000);
    assert_eq!(cool_line.in_transit(), 0);
    assert_eq!(cool_line.blocked, Some(Blocked::TooHot));

    // 断开拓扑：无连通路径返回 None。
    let origin = far_origin();
    let island = SparseGrid::new([origin, at(origin, 1, 0, 0), at(origin, 5, 0, 0)], false);
    assert!(ShortestPath
        .route(&island, origin, at(origin, 5, 0, 0))
        .is_none());

    // 非法载荷：段数不匹配的管线状态恢复被拒绝。
    let captured = line.capture();
    let mut wrong_len = FluidLine::new(vec![FluidSegment::tier(0); 3]);
    assert_eq!(wrong_len.restore(captured), Err("segment count mismatch"));

    // 非法储罐载荷：未知版本、截断、超容均拒收且保持原状态不变。
    let mut target = filled_tank(WATER, 40, 100);
    assert_eq!(
        target.import(99, &[], &NoKeys),
        Err(PayloadError::UnknownVersion(99))
    );
    assert!(target.import(1, &[0, 0], &NoKeys).is_err());
    let mut over = Writer::new();
    over.u32(OIL).u32(150);
    assert!(matches!(
        target.import(1, &over.finish(), &NoKeys),
        Err(PayloadError::Invalid(_))
    ));
    assert_eq!(target.contents(), Some((WATER, 40)));
}

#[test]
fn step_size_slicing_and_capture_restore_are_deterministic() {
    let run = |steps: &[u64], round_trip_at: Option<usize>| {
        let seg = FluidSegment {
            capacity_ml: 650,
            rate_ml_per_s: 1_015,
        };
        let mut line = FluidLine::new(vec![seg; 4]);
        line.rating = Heat::Warm;
        line.source_heat = Heat::Warm;
        let (mut src, mut dst) = (filled_tank(WATER, 40_000, 40_000), Tank::new(40_000));
        for (idx, &dt) in steps.iter().enumerate() {
            line.advance(dt, &mut src, &mut dst);
            if round_trip_at == Some(idx) {
                let snap = line.capture();
                let mut rebuilt = FluidLine::new(vec![seg; 4]);
                rebuilt.rating = Heat::Warm;
                rebuilt.source_heat = Heat::Warm;
                rebuilt.restore(snap).unwrap();
                line = rebuilt;
            }
        }
        assert_eq!(src.amount() + line.in_transit() + dst.amount(), 40_000);
        (
            src.amount(),
            line.volumes().to_vec(),
            dst.amount(),
            line.now_ms(),
            line.fluid(),
        )
    };

    let whole = vec![10_000];
    let uniform_50 = vec![50; 200];
    let mut irregular = vec![17; 10_000 / 17];
    let rem = 10_000 % 17;
    if rem > 0 {
        irregular.push(rem);
    }

    let expected = run(&whole, None);
    assert_eq!(run(&uniform_50, None), expected);
    assert_eq!(run(&irregular, Some(123)), expected);
}

#[test]
fn far_coord_64bit_routing_is_order_independent_and_deterministic() {
    let base: Cell = [4_000_000_000, 64, -4_000_000_000];
    let goal = at(base, 2, 1, 0);
    // 两条等跳数路径：(0,0,0)->(0,1,0)->(1,1,0)->(2,1,0) 与 (0,0,0)->(1,0,0)->(2,0,0)->(2,1,0)
    // 另有一条更慢的直连旁路 (0,0,0)->(1,0,0)->(2,0,0)->(2,1,0) 验证 FastestPath 选路。
    let cells = [
        at(base, 0, 0, 0),
        at(base, 0, 1, 0),
        at(base, 1, 1, 0),
        at(base, 1, 0, 0),
        at(base, 2, 0, 0),
        goal,
    ];
    let fwd = SparseGrid::new(cells, false);
    let rev = SparseGrid::new(cells, true);

    let sp_fwd = ShortestPath.route(&fwd, base, goal).unwrap();
    let sp_rev = ShortestPath.route(&rev, base, goal).unwrap();
    assert_eq!(sp_fwd, sp_rev);
    assert_eq!(
        sp_fwd,
        vec![base, at(base, 0, 1, 0), at(base, 1, 1, 0), goal]
    );

    let mut segments = BTreeMap::new();
    for &c in &cells {
        segments.insert(c, Segment::NORMAL);
    }
    // 将字典序优先路径中间格设为较慢，迫使 FastestPath 选择下方更快路径。
    segments.insert(
        at(base, 0, 1, 0),
        Segment {
            service_ms: 2_000,
            packet: 4,
        },
    );
    let fastest = FastestPath {
        segments: &segments,
        packet: 4,
    };
    let fp_fwd = fastest.route(&fwd, base, goal).unwrap();
    let fp_rev = fastest.route(&rev, base, goal).unwrap();
    assert_eq!(fp_fwd, fp_rev);
    assert_eq!(
        fp_fwd,
        vec![base, at(base, 1, 0, 0), at(base, 1, 1, 0), goal]
    );
}
