//! 过程调节器：认出旁边机器的工艺，按旋钮给机器设系数。

mod circuit_rig;

use circuit_rig::*;
use mw_instrument::{Effect, Process};
use mw_mod_factory::regulate_item;
use mw_world::BlockPos;

const CELL: BlockPos = BlockPos::new(10, 4, 8);
const DIAL: BlockPos = BlockPos::new(11, 4, 8);

fn rig() -> Rig {
    let mut r = Rig::open();
    r.place(CELL, "base:electrolyzer_t4");
    r.place(DIAL, "base:process_regulator");
    r.run(50, 100);
    r
}

fn rates(r: &Rig) -> (u32, u32) {
    let ind = &r.factory.industry;
    ind.read_machine(CELL, |m| m.regulation()).unwrap()
}

fn tune(r: &mut Rig, knobs: [u8; 3]) {
    r.factory
        .industry
        .configure(DIAL, &regulate_item(knobs))
        .unwrap();
    r.run(50, 100);
}

#[test]
fn knobs_that_fit_the_process_speed_the_machine_up_and_bad_ones_trip_it() {
    let mut r = rig();
    assert_eq!(rates(&r), (1000, 1000), "没整定不起作用");
    let view = r.factory.industry.regulation_view(DIAL).unwrap();
    assert_eq!(view.process, Some(Process::Electrolysis));
    assert_eq!(view.effect, None);

    tune(&mut r, [4, 3, 7]);
    assert_eq!(rates(&r), (1150, 900));
    let view = r.factory.industry.regulation_view(DIAL).unwrap();
    assert_eq!(view.effect, Some((20, Effect::Steady)));
    assert_eq!(
        view,
        mw_factory_host::RegulationView::parse(&view.line()).unwrap()
    );

    tune(&mut r, [9, 9, 0]);
    assert_eq!(rates(&r), (0, 0));

    r.place(DIAL, "base:chest");
    r.run(50, 100);
    assert_eq!(rates(&r), (1000, 1000), "拆掉调节器就复原");
}
