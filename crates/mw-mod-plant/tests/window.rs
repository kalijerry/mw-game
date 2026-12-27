//! 有工艺窗口的配方：没卡出八分之七，调好固化后满产并按主方向改节拍，卡随厂房存档。

mod plant_kit;

use mw_mod_plant::PlantSite;
use mw_plant_line::Res;
use mw_process_window::{Goal, Settings, Window};
use mw_world::{BlockPos, WorldEvent, AIR};
use plant_kit::{built_with, catalog, p, run, Grid, Io, LIBRARY, TERM, TERMINAL};

/// 只看窗口，不看洁净度；工艺库放在两台设备中间。
fn windowed() -> (Grid, PlantSite) {
    windowed_with(Some(p(2, 0, 2)))
}

fn windowed_with(library: Option<BlockPos>) -> (Grid, PlantSite) {
    let mut kit = catalog();
    for device in &mut kit.devices {
        device.graded = false;
        device.window = true;
        device.scrap = Some(30);
    }
    let (mut world, mut site) = built_with(kit);
    if let Some(at) = library {
        world.set(&mut site, at, LIBRARY);
    }
    run(&world, &mut site, &mut Io::default(), 120_000);
    (world, site)
}

fn centre() -> Settings {
    Settings(Window::of("etcher#1").0)
}

/// 投一份料跑 `ms`，返回合格数和废料数。
fn batch(world: &Grid, site: &mut PlantSite, ms: u64) -> (u64, u64) {
    let mut io = Io {
        stock: 1,
        ..Io::default()
    };
    run(world, site, &mut io, ms);
    let got = |item| io.got.get(&Res::Item(item)).copied().unwrap_or(0);
    (got(20), got(30))
}

#[test]
fn without_a_card_an_eighth_is_scrap() {
    let (world, mut site) = windowed();
    assert_eq!(site.card(TERM, 0), None);
    assert_eq!(batch(&world, &mut site, 20_000), (7, 1));
}

/// 投一份料，多少毫秒后合格品出厂。
fn time_to_deliver(world: &Grid, site: &mut PlantSite) -> u64 {
    let mut io = Io {
        stock: 1,
        ..Io::default()
    };
    for step in 1..=400 {
        run(world, site, &mut io, 50);
        if io.got.contains_key(&Res::Item(20)) {
            return step * 50;
        }
    }
    panic!("二十秒还没出货");
}

#[test]
fn a_card_from_the_centre_gives_the_full_batch_sooner() {
    let (world, mut site) = windowed();
    let trial = site.trial(0, centre()).unwrap();
    assert_eq!((trial.score, trial.hint), (100, None));
    let (plain_world, mut plain) = windowed();
    site.fix_card(TERM, 0, centre(), Goal::Speed).unwrap();
    // 快档耗时七成，路上的时间两边一样。
    let fast = time_to_deliver(&world, &mut site);
    assert!(time_to_deliver(&plain_world, &mut plain) >= fast + 1_000);
    assert_eq!(batch(&world, &mut site, 20_000), (8, 0));
}

#[test]
fn bad_settings_fix_nothing() {
    let (_, mut site) = windowed();
    let far = Settings(centre().0.map(|v| if v > 10 { 0 } else { 20 }));
    assert_eq!(site.fix_card(TERM, 0, far, Goal::Power), None);
    assert_eq!(site.card(TERM, 0), None);
    let elsewhere = BlockPos::new(900, 0, 900);
    assert_eq!(site.fix_card(elsewhere, 0, centre(), Goal::Power), None);
}

#[test]
fn the_card_survives_a_save() {
    let (world, mut site) = windowed();
    let card = site.fix_card(TERM, 0, centre(), Goal::Material).unwrap();
    let bytes = site.save();
    let mut loaded = PlantSite::new(site.catalog().clone());
    loaded.load(&bytes).unwrap();
    let event = WorldEvent::BlockChanged {
        pos: TERM,
        old: AIR,
        new: TERMINAL,
    };
    loaded.on_events(&world, &[event]);
    assert_eq!(loaded.card(TERM, 0), Some(card));
    assert_eq!(loaded.save(), bytes);
}

#[test]
fn without_a_library_nothing_is_fixed() {
    let (_, mut site) = windowed_with(None);
    assert_eq!(site.fix_card(TERM, 0, centre(), Goal::Speed), None);
}

/// 工艺库只挨着一台：接着的那台按卡出 8 枚，漏接的那台出 7 枚，两份料共 15 枚、废 1 枚。
#[test]
fn only_the_connected_machine_uses_the_card() {
    let (world, mut site) = windowed_with(Some(p(2, 0, 0)));
    assert!(site.fix_card(TERM, 0, centre(), Goal::Material).is_some());
    let mut io = Io {
        stock: 2,
        ..Io::default()
    };
    run(&world, &mut site, &mut io, 20_000);
    let got = |item| io.got.get(&Res::Item(item)).copied().unwrap_or(0);
    assert_eq!((got(20), got(30)), (15, 1));
    let unlinked = |at| site.piece_view(at).unwrap().unlinked;
    assert_eq!((unlinked(p(2, 0, 1)), unlinked(p(2, 0, 3))), (false, true));
}
