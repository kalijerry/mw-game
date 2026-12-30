//! 传送带接线集成测试：合流分流缓存背压守恒、拒收边界、步长确定性与远坐标一致性。

use mw_coord::{coord, Coord};
use mw_logistics::belt::{Line, Segment};
use mw_logistics::conveyor::{step, turned, Cell, Cells, Ports, StepPlan, BELT_REACH};
use mw_logistics::junction::{Junction, MAX_LIST, NOTHING};
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::{Blocked, ItemId, Stack};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

const IRON: ItemId = 1;
const COPPER: ItemId = 2;
const COAL: ItemId = 3;
const EAST: [i32; 3] = [1, 0, 0];
const WEST: [i32; 3] = [-1, 0, 0];
const SOUTH: [i32; 3] = [0, 0, 1];
const NORTH: [i32; 3] = [0, 0, -1];

fn far_pos(ox: Coord, oz: Coord, dx: Coord, dy: Coord, dz: Coord) -> BlockPos {
    BlockPos::new(ox + dx, dy, oz + dz)
}

fn chest_with(items: &[(ItemId, u32)], slots: usize, limit: u32) -> Chest {
    let mut chest = Chest::new(slots, limit);
    for &(item, count) in items {
        assert_eq!(chest.give(Stack { item, count }), count);
    }
    chest
}

#[derive(Default, Debug, PartialEq, Eq)]
struct RecordedPorts {
    stock: Vec<u32>,
    room: usize,
    received: Vec<u32>,
    log: Vec<(bool, BlockPos, BlockPos, Option<u32>)>,
}

impl Ports for RecordedPorts {
    fn give(&mut self, to: BlockPos, from: BlockPos, item: u32) -> bool {
        let ok = self.received.len() < self.room;
        if ok {
            self.received.push(item);
        }
        self.log.push((true, to, from, ok.then_some(item)));
        ok
    }

    fn take(&mut self, from: BlockPos, to: BlockPos) -> Option<u32> {
        let item = self.stock.pop();
        self.log.push((false, from, to, item));
        item
    }
}

fn route_step(
    buf: &mut Chest,
    sorter: &mut Junction,
    outs: &mut [Line; 3],
    dsts: &mut [Chest; 3],
    dt: u64,
) {
    while let Some(st) = buf.take(4, &|_| true) {
        match sorter.choose(st.item, &|idx| outs[idx].entry_free()) {
            Ok(idx) => assert!(outs[idx].try_insert(st).is_ok()),
            Err(_) => {
                assert_eq!(buf.give(st), st.count);
                break;
            }
        }
    }
    for (line, dst) in outs.iter_mut().zip(dsts.iter_mut()) {
        line.advance(dt, &mut Chest::new(1, 1), dst);
    }
}

#[test]
fn merge_split_buffer_and_backpressure_conserve_every_item() {
    let initial = 24u32;
    let mut src_a = chest_with(&[(IRON, 12)], 4, 64);
    let mut src_b = chest_with(&[(COPPER, 12)], 4, 64);
    let mut line_a = Line::new(vec![Segment::FAST; 2]);
    let mut line_b = Line::new(vec![Segment::FAST; 2]);
    let mut buf = Chest::new(8, 64);
    line_a.advance(3_000, &mut src_a, &mut buf);
    line_b.advance(3_000, &mut src_b, &mut buf);

    let mut outs = [
        Line::new(vec![Segment::FAST; 2]),
        Line::new(vec![Segment::FAST; 2]),
        Line::new(vec![Segment::FAST; 2]),
    ];
    let mut dsts = [Chest::new(4, 64), Chest::new(1, 4), Chest::new(4, 64)];
    let mut sorter = Junction::new(3);
    assert!(sorter.set_list(0, vec![IRON]));
    let total = |sa: &Chest,
                 sb: &Chest,
                 la: &Line,
                 lb: &Line,
                 b: &Chest,
                 os: &[Line; 3],
                 ds: &[Chest; 3]| {
        sa.total()
            + sb.total()
            + la.in_transit()
            + lb.in_transit()
            + b.total()
            + os.iter().map(Line::in_transit).sum::<u32>()
            + ds.iter().map(Chest::total).sum::<u32>()
    };
    assert_eq!(
        total(&src_a, &src_b, &line_a, &line_b, &buf, &outs, &dsts),
        initial
    );

    for _ in 0..12 {
        route_step(&mut buf, &mut sorter, &mut outs, &mut dsts, 1_000);
        assert_eq!(
            total(&src_a, &src_b, &line_a, &line_b, &buf, &outs, &dsts),
            initial
        );
    }
    for st in line_a.drain().into_iter().chain(line_b.drain()) {
        assert_eq!(buf.give(st), st.count);
    }
    for _ in 0..12 {
        route_step(&mut buf, &mut sorter, &mut outs, &mut dsts, 500);
    }
    route_step(&mut buf, &mut sorter, &mut outs, &mut dsts, 5_000);
    assert_eq!(dsts[1].total(), 4);
    assert_eq!(
        total(&src_a, &src_b, &line_a, &line_b, &buf, &outs, &dsts),
        initial
    );
}

#[test]
fn rejects_full_slot_head_on_disconnected_and_invalid_configs() {
    let p0 = BlockPos::new(coord(0), 0, coord(0));
    let p1 = BlockPos::new(coord(1), 0, coord(0));
    let p2 = BlockPos::new(coord(5), 0, coord(0));
    let mut cells = Cells::new();
    let mut b0 = Cell::new(false, EAST);
    b0.slots = [Some(10), Some(11)];
    cells.insert(p0, b0);
    cells.insert(p1, Cell::new(false, WEST));
    cells.insert(p2, Cell::new(false, EAST));
    let moving = turned(&cells, &BTreeSet::from([p0]));
    assert!(moving.contains(&p0) && !moving.contains(&p2));
    step(&mut cells, &moving, &mut RecordedPorts::default());
    assert_eq!(
        (cells[&p0].slots, cells[&p1].slots),
        ([Some(10), Some(11)], [None, None])
    );

    // 机械臂迎面另一台机械臂时拒收。
    let a0 = BlockPos::new(coord(10), 0, coord(0));
    let a1 = BlockPos::new(coord(11), 0, coord(0));
    let mut arm_cells = Cells::new();
    let mut arm = Cell::new(true, EAST);
    arm.slots[0] = Some(42);
    arm_cells.insert(a0, arm);
    arm_cells.insert(a1, Cell::new(true, WEST));
    step(
        &mut arm_cells,
        &BTreeSet::from([a0, a1]),
        &mut RecordedPorts::default(),
    );
    assert_eq!(
        (arm_cells[&a0].slots[0], arm_cells[&a1].slots[0]),
        (Some(42), None)
    );

    // 分流器非法白名单长度、无匹配路由、全满出口均拒收。
    let mut j = Junction::new(2);
    assert!(!j.set_list(0, (0..=MAX_LIST as ItemId).collect()));
    assert!(j.set_list(0, vec![IRON]) && j.set_list(1, vec![NOTHING]));
    assert_eq!(j.choose(COAL, &|_| true), Err(Blocked::NoRoute));
    assert_eq!(j.choose(IRON, &|_| false), Err(Blocked::ReceiverFull));

    // 线段非法插入（超容/占用）、状态段数不匹配与限量截断。
    let mut line = Line::new(vec![Segment::NORMAL; 2]);
    let too_big = Stack {
        item: IRON,
        count: Segment::NORMAL.packet + 1,
    };
    let ok_pkg = Stack {
        item: IRON,
        count: 2,
    };
    assert_eq!(line.try_insert(too_big), Err(too_big));
    assert!(line.try_insert(ok_pkg).is_ok());
    assert_eq!(line.try_insert(ok_pkg), Err(ok_pkg));
    let mut bad_len = Line::new(vec![Segment::NORMAL; 3]);
    assert_eq!(
        bad_len.restore(line.capture()),
        Err("segment count mismatch")
    );

    let mut limited = Line::new(vec![Segment::FAST; 2]);
    limited.limit = Some(5);
    let (mut l_src, mut l_dst) = (chest_with(&[(IRON, 20)], 4, 64), Chest::new(4, 64));
    limited.advance(10_000, &mut l_src, &mut l_dst);
    assert_eq!(l_dst.count_of(IRON), 5);
    assert_eq!((limited.in_transit(), l_src.count_of(IRON)), (0, 15));
}

#[test]
fn step_size_slicing_and_plan_reuse_are_deterministic() {
    let run_line = |steps: &[u64], snap_at: Option<usize>| {
        let mut line = Line::new(vec![Segment::NORMAL, Segment::FAST, Segment::NORMAL]);
        line.whitelist = vec![IRON, COPPER];
        line.limit = Some(14);
        let mut src = chest_with(&[(COAL, 10), (IRON, 20), (COPPER, 10)], 8, 64);
        let mut dst = Chest::new(8, 64);
        for (i, &dt) in steps.iter().enumerate() {
            line.advance(dt, &mut src, &mut dst);
            if snap_at == Some(i) {
                let saved = line.capture();
                let mut rebuilt = Line::new(vec![Segment::NORMAL, Segment::FAST, Segment::NORMAL]);
                rebuilt.limit = Some(14);
                rebuilt.restore(saved).unwrap();
                line = rebuilt;
            }
        }
        assert_eq!(src.total() + line.in_transit() + dst.total(), 40);
        (
            src.slots().to_vec(),
            dst.slots().to_vec(),
            line.in_transit(),
            line.now_ms(),
            line.packets().collect::<Vec<_>>(),
        )
    };

    let whole = vec![15_000];
    let uniform = vec![50; 300];
    let mut irregular = vec![17; 15_000 / 17];
    if 15_000 % 17 > 0 {
        irregular.push(15_000 % 17);
    }
    let expected = run_line(&whole, None);
    assert_eq!(run_line(&uniform, None), expected);
    assert_eq!(run_line(&irregular, Some(111)), expected);
}

#[test]
fn far_coord_64bit_conveyor_network_is_order_independent_and_conserves_cargo() {
    let (ox, oz): (Coord, Coord) = (5_000_000_000, -4_000_000_000);
    let entries = [
        (far_pos(ox, oz, 0, 0, 0), Cell::new(true, EAST)),
        (far_pos(ox, oz, 1, 0, 0), Cell::new(false, EAST)),
        (far_pos(ox, oz, 2, 0, 0), Cell::new(false, EAST)),
        (far_pos(ox, oz, 2, 0, -1), Cell::new(false, SOUTH)),
        (far_pos(ox, oz, 3, 0, 0), Cell::new(false, EAST)),
        (far_pos(ox, oz, 4, 0, 0), Cell::new(true, EAST)),
        (
            far_pos(ox, oz, BELT_REACH as Coord + 6, 0, 0),
            Cell::new(false, NORTH),
        ),
    ];
    let build = |rev: bool| -> Cells {
        let mut map: Cells = if rev {
            entries.iter().rev().copied().collect::<BTreeMap<_, _>>()
        } else {
            entries.iter().copied().collect::<BTreeMap<_, _>>()
        };
        map.get_mut(&far_pos(ox, oz, 2, 0, -1)).unwrap().slots[1] = Some(99);
        map
    };

    let (mut cells_fwd, mut cells_rev) = (build(false), build(true));
    let seed = BTreeSet::from([far_pos(ox, oz, 1, 0, 0)]);
    let (moving_fwd, moving_rev) = (turned(&cells_fwd, &seed), turned(&cells_rev, &seed));
    assert_eq!(moving_fwd, moving_rev);
    assert!(!moving_fwd.contains(&far_pos(ox, oz, BELT_REACH as Coord + 6, 0, 0)));

    let make_ports = || RecordedPorts {
        stock: vec![1, 2, 3, 4, 5, 6],
        room: 10,
        ..RecordedPorts::default()
    };
    let (mut p_fwd, mut p_rev) = (make_ports(), make_ports());
    let mut plan = StepPlan::new(&cells_rev, &moving_rev);
    for _ in 0..24 {
        step(&mut cells_fwd, &moving_fwd, &mut p_fwd);
        plan.step(&mut cells_rev, &mut p_rev);
        assert_eq!((&cells_fwd, &p_fwd), (&cells_rev, &p_rev));
    }

    let mut total: Vec<u32> = p_fwd.received.into_iter().chain(p_fwd.stock).collect();
    total.extend(cells_fwd.values().flat_map(|c| c.slots).flatten());
    total.sort_unstable();
    assert_eq!(total, vec![1, 2, 3, 4, 5, 6, 99]);
}
