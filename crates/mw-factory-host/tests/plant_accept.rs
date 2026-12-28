//! 每座厂都要过的几条验收：照一键图纸搭好就能从进料做到成品；厂房破了不开新批、在制的不丢；
//! 只缺一样料时终端说得出是哪样；生产到一半存盘再读，出来的货一件不多、一件不少。
//!
//! 单机和联机服务端跑的是同一个 `FactoryState`，这里测的就是两边共用的那份。
//! 加一座厂：在 `plant_kit/cases.rs` 里手算一组料，再在下面加一行。

mod hall_kit;
mod plant_kit;
mod print_hall;

use mw_mod_plant::Stall;
use plant_kit::cases::{self, Case};
use plant_kit::works::Works;

/// 照手算的数喂料，正好出那么多成品。
fn delivers(case: &'static Case) {
    let mut works = Works::open(case);
    works.feed();
    works.run(case.ms);
    assert_eq!(works.made(), case.made.1, "{:?}", works.view());
}

/// 同一座厂跑两遍：一遍不停，一遍做的时候存读六次。读回来要核对一遍厂房，会晚上片刻，
/// 所以只在做完以后比：全部出口里的货，连同副产品，一件不多、一件不少。
fn survives_reloads(case: &'static Case) {
    let mut works = [Works::open(case), Works::open(case)];
    works.iter_mut().for_each(Works::feed);
    let [straight, reloaded] = &mut works;
    let mut busy = 0;
    for _ in 0..6 {
        reloaded.run(case.ms / 12);
        busy += u32::from(reloaded.view().busy > 0);
        reloaded.reload();
    }
    assert!(busy >= 3, "存盘时厂里得真有在制品：{busy}");
    reloaded.run(case.ms);
    straight.run(case.ms * 3 / 2);
    assert_eq!(reloaded.shipped(), straight.shipped());
    assert_eq!(reloaded.made(), case.made.1);
}

/// 墙上破个洞：没开工的厂不开工；做到一半的，在制的批次停在原处；补好墙接着做，总数不变。
fn holds_when_breached(case: &'static Case) {
    let mut works = Works::open(case);
    let (at, wall) = works.knock();
    works.run(2_000);
    works.feed();
    works.run(30_000);
    let view = works.view();
    assert_eq!((view.busy, view.stall), (0, Some(Stall::Open)), "{view:?}");
    assert!(works.shipped().is_empty());

    works.hall.world.set_block(at, wall);
    let mut waited = 0;
    while works.view().busy == 0 {
        works.run(1_000);
        waited += 1;
        assert!(waited < 600, "补好墙还不开工：{:?}", works.view());
    }
    works.hall.world.set_block(at, mw_world::AIR);
    works.run(case.ms);
    let view = works.view();
    assert_eq!(view.stall, Some(Stall::Open), "{view:?}");
    assert!(view.busy > 0, "在制的批次该留着等墙补好：{view:?}");
    assert_eq!(works.made(), 0, "破了洞还在往下做");

    works.hall.world.set_block(at, wall);
    // 破过洞的厂要先重新换气。
    works.run(case.ms + 420_000);
    let view = works.view();
    // 洁净度还没回满时刻的裸片少几枚，良率表另有测试。
    match case.print == "chip_shop" {
        true => assert!((48..=64).contains(&works.made()), "{view:?}"),
        false => assert_eq!(works.made(), case.made.1, "{view:?}"),
    }
}

/// 每样料轮着断供，别的管够：整厂停没停，终端报的就是断掉的那样。
fn names_what_is_missing(case: &'static Case) {
    let all = case.goods.iter().map(|g| (g.0, false));
    for (key, fluid) in all.chain(case.fluids.iter().map(|f| (f.0, true))) {
        let mut works = Works::open(case);
        let view = works.starve(key);
        let short = works.hall.state.plant_short(&view);
        assert_eq!(short, [(key.to_owned(), fluid)], "断了 {key}：{view:?}");
    }
}

macro_rules! plants {
    ($($plant:ident: $case:ident),* $(,)?) => {$(
        mod $plant {
            #[test]
            fn delivers() {
                super::delivers(&super::cases::$case);
            }

            #[test]
            fn survives_reloads() {
                super::survives_reloads(&super::cases::$case);
            }

            #[test]
            fn holds_when_breached() {
                super::holds_when_breached(&super::cases::$case);
            }

            #[test]
            fn names_what_is_missing() {
                super::names_what_is_missing(&super::cases::$case);
            }
        }
    )*};
}

plants! {
    chip: CHIP,
    pack: PACK,
    steel: STEEL,
    refinery: REFINERY,
    alum: ALUM,
    copper: COPPER,
    glass: GLASS,
    battery: BATTERY,
    display: DISPLAY,
    solar: SOLAR,
    textile: TEXTILE,
    car: CAR,
    ship: SHIP,
    rocket: ROCKET,
    driveline: DRIVELINE,
}
