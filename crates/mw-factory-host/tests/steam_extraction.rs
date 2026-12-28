//! 余热锅炉抽汽：贴着管廊进口站就往里送蒸汽，送多少少发多少。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::*;
use mw_world::BlockPos;

const BOILER: BlockPos = BlockPos::new(3, 8, 8);
const INLET: BlockPos = BlockPos::new(4, 8, 8);

/// 让 `at` 处的压机按一张每秒耗 `power` 的长单开工，给发电机一个够大的负载。
fn load(hall: &mut Hall, at: BlockPos, power: u64) {
    let order = |m: &mut Machine| {
        let recipe = Recipe {
            id: 1,
            min_tier: 0,
            inputs: vec![(1, 1)],
            outputs: vec![(2, 1)],
            fluids: Default::default(),
            modes: vec![Mode {
                duration_ms: 1_000_000,
                power,
            }],
        };
        m.insert(1, 1);
        m.set_order(recipe, 1, 0).unwrap();
    };
    hall.state
        .industry
        .with_machine(hall.at(at), order)
        .unwrap();
}

/// 发电机给一台压机供电，锅炉贴着发电机；可选在锅炉另一侧贴进口站。
/// 返回锅炉此刻能发的电、进口站里的蒸汽毫升数和锅炉上一秒送出的量。
fn run(inlet: bool) -> (u64, u32, u64) {
    let mut hall = Hall::open(None);
    let generator = BlockPos::new(2, 8, 8);
    let press = BlockPos::new(0, 8, 8);
    hall.put(generator, "generator_t2");
    hall.put(BOILER, "hrsg_double_t3");
    hall.put(BlockPos::new(1, 8, 8), "cable_t3");
    hall.put(press, "press_t2");
    if inlet {
        hall.put(INLET, "park_inlet");
    }
    hall.run(100);
    let at = hall.at(generator);
    assert!(hall.state.industry.add_fuel(at, "coal", 32) > 0);
    load(&mut hall, press, 60);
    hall.run(40_000);
    let boiler = hall.state.industry.generator_status(hall.at(BOILER));
    let steam = hall
        .state
        .industry
        .with_machine(hall.at(INLET), |m| m.tanks_in[0].read().unwrap().amount());
    let sent = hall.state.industry.steam_sent(hall.at(BOILER));
    (boiler.unwrap().available, steam.unwrap_or(0), sent)
}

#[test]
fn extraction_fills_the_inlet_and_costs_power() {
    let (full, none, silent) = run(false);
    assert_eq!((none, silent), (0, 0));
    let (less, steam, sent) = run(true);
    assert!(sent > 0, "锅炉读数要说得出它在抽汽");
    assert!(steam > 0, "进口站该收到蒸汽");
    assert!(full > 0 && less < full, "抽汽要少发电：{full} {less}");
}
