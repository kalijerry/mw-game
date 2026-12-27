//! 瓶颈按记录得出：记满一分钟游戏时间才给结论；满负荷、送料不够两种分得开，换台位重新记。

mod plant_kit;

use mw_mod_plant::{Cause, WINDOW_TICKS};
use mw_plant_line::Res;
use mw_world::AIR;
use plant_kit::*;

#[test]
fn busy_stations_are_the_neck_and_changing_them_starts_over() {
    let (mut world, mut site) = built();
    let mut io = Io {
        stock: 1_000,
        ..Io::default()
    };
    // 先净化到开工线，前面停工的时间不进记录。
    run(&world, &mut site, &mut io, 90_000);
    assert_eq!(site.view(TERM).unwrap().bottleneck, None);
    run(&world, &mut site, &mut io, WINDOW_TICKS * 50 + 5_000);
    let neck = site.view(TERM).unwrap().bottleneck.unwrap();
    assert_eq!((neck.model.as_str(), neck.cause), ("etcher", Cause::Full));
    assert!(neck.load >= 90, "{neck:?}");

    world.set(&mut site, p(2, 0, 3), AIR);
    run(&world, &mut site, &mut io, 100);
    assert_eq!(site.view(TERM).unwrap().bottleneck, None, "换了台位");
}

#[test]
fn starved_stations_name_the_missing_input_in_any_step_size() {
    let (world, mut site) = built();
    let mut io = Io::default();
    run(&world, &mut site, &mut io, 90_000);
    run(&world, &mut site, &mut io, WINDOW_TICKS * 50 + 5_000);
    let neck = site.view(TERM).unwrap().bottleneck.unwrap();
    assert_eq!(neck.cause, Cause::Input(Res::Item(10)));
    assert_eq!(neck.load, 0);

    let (world, mut coarse) = built();
    for _ in 0..(95_000 + WINDOW_TICKS * 50) / 1_000 {
        coarse.recheck(&world);
        coarse.run(1_000, |_| 5, &mut Io::default());
    }
    assert_eq!(coarse.view(TERM).unwrap().bottleneck, Some(neck));
}
