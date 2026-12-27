//! 拆单的账，预期都是手算的。

use mw_works::{split, Floor, Step};
use mw_world::BlockPos;

const ORE: u32 = 1;
const PLATE: u32 = 2;
const GEAR: u32 = 3;
const MOTOR: u32 = 4;

fn step(input: &[(u32, u64)], output: (u32, u64), ms: u64, units: u64) -> Step {
    Step {
        inputs: input.to_vec(),
        outputs: vec![output],
        fluids_in: Vec::new(),
        fluids_out: Vec::new(),
        ms,
        units,
    }
}

fn floor(x: i32, steps: Vec<Step>) -> Floor {
    Floor {
        terminal: BlockPos::new(x.into(), 64, 0),
        steps,
        busy: false,
        stuck: false,
        feeds: vec![],
        takes: vec![],
    }
}

#[test]
fn a_floor_hides_its_inner_steps() {
    // 2 矿 → 1 板（1 秒）；3 板 → 2 齿轮（4 秒，两台）。
    let hall = floor(
        0,
        vec![
            step(&[(ORE, 2)], (PLATE, 1), 1_000, 1),
            step(&[(PLATE, 3)], (GEAR, 2), 4_000, 2),
        ],
    );
    assert_eq!(hall.products().into_iter().collect::<Vec<_>>(), [GEAR]);
    // 5 个齿轮要 3 批，9 块板，18 份矿；板 9 秒，齿轮 12 / 2 = 6 秒。
    let load = hall.load(GEAR, 5).unwrap();
    assert_eq!(load.inputs.into_iter().collect::<Vec<_>>(), [(ORE, 18)]);
    assert_eq!(load.ms, 9_000);
    assert!(hall.load(MOTOR, 1).is_none());
}

#[test]
fn a_loop_inside_a_floor_does_not_hang() {
    let hall = floor(
        0,
        vec![
            step(&[(GEAR, 1)], (PLATE, 1), 1_000, 1),
            step(&[(PLATE, 1), (ORE, 1)], (GEAR, 1), 1_000, 1),
        ],
    );
    let load = hall.load(GEAR, 4).unwrap();
    assert_eq!(load.inputs.get(&ORE), Some(&4));
    assert_eq!(load.inputs.get(&GEAR), Some(&4));
}

#[test]
fn an_order_goes_upstream_and_faster_floors_take_more() {
    let floors = [
        floor(0, vec![step(&[(ORE, 1)], (PLATE, 1), 1_000, 1)]),
        floor(1, vec![step(&[(ORE, 1)], (PLATE, 1), 1_000, 3)]),
        floor(2, vec![step(&[(PLATE, 4)], (MOTOR, 1), 2_000, 1)]),
    ];
    // 10 台电机要 40 块板，库里有 8 块，还要做 32 块，按 1 比 3 分成 8 和 24。
    let mut have = |item| if item == PLATE { 8 } else { 20 };
    let plan = split(MOTOR, 10, &floors, &mut have).unwrap();
    let mut got: Vec<_> = plan
        .tasks
        .iter()
        .map(|t| (t.floor, t.item, t.qty))
        .collect();
    assert_eq!(got.pop(), Some((2, MOTOR, 10)), "成品排在最后");
    got.sort();
    assert_eq!(got, [(0, PLATE, 8), (1, PLATE, 24)]);
    // 32 份矿，库里 20 份。
    assert_eq!(plan.short.into_iter().collect::<Vec<_>>(), [(ORE, 12)]);
    assert_eq!(plan.uses.get(&PLATE), Some(&40));
}

#[test]
fn finished_goods_in_stock_do_not_shrink_an_order() {
    let floors = [floor(0, vec![step(&[(ORE, 1)], (PLATE, 1), 1_000, 1)])];
    let plan = split(PLATE, 5, &floors, &mut |_| 100).unwrap();
    assert_eq!(plan.tasks[0].qty, 5);
    assert!(split(GEAR, 5, &floors, &mut |_| 100).is_none());
}

#[test]
fn fluids_carry_the_need_back_to_the_ore() {
    const IRON: u32 = 1;
    const OXYGEN: u32 = 2;
    // 3 矿 → 200 毫升铁水；100 毫升铁水加外接的氧气 → 2 板。流体和固体的编号可以相同。
    let mut melt = step(&[(ORE, 3)], (GEAR, 1), 6_000, 1);
    melt.fluids_out = vec![(IRON, 200)];
    let mut cast = step(&[], (PLATE, 2), 1_000, 1);
    cast.fluids_in = vec![(IRON, 100), (OXYGEN, 50)];
    // 10 板要 5 批，500 毫升铁水，3 炉，9 份矿；炼铁 18 秒，浇铸 5 秒。
    let load = floor(0, vec![melt, cast]).load(PLATE, 10).unwrap();
    assert_eq!(load.inputs.into_iter().collect::<Vec<_>>(), [(ORE, 9)]);
    assert_eq!(load.ms, 18_000);
}
