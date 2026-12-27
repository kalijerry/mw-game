//! 分级设备：开工时的洁净度定合格数，少出的换成废料一起送出厂。

mod plant_kit;

use mw_plant_line::Res;
use plant_kit::{built_with, catalog, run, Io};

/// 净化 `seconds` 秒后投一份料，返回（开工前洁净度，合格数，废料数）。
fn one_batch(seconds: u64) -> (u8, u64, u64) {
    let mut kit = catalog();
    for device in &mut kit.devices {
        device.scrap = Some(30);
    }
    let (world, mut site) = built_with(kit);
    let mut io = Io::default();
    run(&world, &mut site, &mut io, seconds * 1_000);
    let percent = site.view(plant_kit::TERM).unwrap().cleanliness;
    io.stock = 1;
    run(&world, &mut site, &mut io, 20_000);
    let got = |item| io.got.get(&Res::Item(item)).copied().unwrap_or(0);
    (percent, got(20), got(30))
}

#[test]
fn scrap_makes_up_the_shortfall() {
    let (percent, good, scrap) = one_batch(91);
    assert!((90..95).contains(&percent), "{percent}");
    assert_eq!((good, scrap), (6, 2));
    let (percent, good, scrap) = one_batch(96);
    assert!((95..99).contains(&percent), "{percent}");
    assert_eq!((good, scrap), (7, 1));
}

#[test]
fn full_conditions_leave_no_scrap() {
    let (percent, good, scrap) = one_batch(110);
    assert_eq!((percent, good, scrap), (100, 8, 0));
}
