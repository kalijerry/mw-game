//! 储罐里的液体和充电优先级调节器的设置，随车走一趟、半路存盘重开、再停车，都还在。
use super::carry::plain;
use super::every_block::{launch, park, reset, wide, CORE, SPOT};
use crate::{view, World};
use mw_net_glue::Stepper;
use mw_network::authority::Scene;
use mw_world::{BlockPos, Coord};

const DIAL: [i32; 3] = [1, 1, -2];
const LITRES: u32 = 9_000;
const SETTING: u8 = 3;

fn cell(p: BlockPos) -> [Coord; 3] {
    [p.x, p.y, p.z]
}

/// 核心在 `core` 时，储罐里的水和调节器的设置。
fn kept(b: &Stepper, core: BlockPos) -> (u32, u8) {
    let (tank, dial) = (cell(core.offset(SPOT)), core.offset(DIAL));
    let look = move |s: &mut Scene<'_>| {
        let water = s.tank(tank, "water").unwrap();
        let power = &s.factory().unwrap().industry.shop.factory.power;
        (water, power.controller_setting(dial))
    };
    b.net.stage(look).unwrap()
}

#[test]
fn fluid_and_settings_last_through_a_ride_and_a_save() {
    let World {
        bench: mut b,
        _tmp,
        dir,
    } = plain();
    assert_eq!(reset(&b, &wide(), "base:tank"), "base:tank");
    let core = b.at(CORE[0], CORE[1], CORE[2]);
    let (tank, dial) = (cell(core.offset(SPOT)), core.offset(DIAL));
    let fill = move |s: &mut Scene<'_>| {
        s.put(cell(dial), "base:charge_priority_controller")
            .unwrap();
        s.beats(3).unwrap();
        s.pour(tank, "water", LITRES).unwrap();
        let grid = &mut s.factory().unwrap().industry.shop.factory;
        assert!(grid.set_controller(dial, SETTING));
    };
    b.net.stage(fill).unwrap();
    assert_eq!(kept(&b, core), (LITRES, SETTING));

    launch(&mut b).unwrap();
    b.beats(30).unwrap();
    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("车还在", |b| b.game.vehicles().len() == 1).unwrap();
    b.beats(10).unwrap();

    let core = park(&mut b, "储罐");
    b.beats(5).unwrap();
    assert_eq!(kept(&b, core), (LITRES, SETTING));
}
