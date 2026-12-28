//! 工程合同走工厂宿主：货从台子的进货格进、货款从出货格出；分期发箱、工地长实物、存档。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::{ContractView, OfficeState};
use mw_save::DirStore;
use mw_world::{BlockPos, Chunk, ChunkPos, AIR};

const DESK: BlockPos = BlockPos::new(8, 8, 8);
const SITE: BlockPos = BlockPos::new(60, 8, 8);

fn open(store: Option<&mut DirStore>) -> Hall {
    let mut hall = Hall::open(store);
    for x in -2..=6 {
        for (y, z) in (0..2).flat_map(|y| (-2..=3).map(move |z| (y, z))) {
            hall.world
                .insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
        }
    }
    hall
}

fn power(hall: &mut Hall, at: BlockPos) {
    hall.put(at.offset([-1, 0, 0]), "cable_t4");
    hall.put(at.offset([-2, 0, 0]), "creative_source");
}

/// 合同台、一座检测台和远处的工地台，都接了电。
fn yard() -> Hall {
    let mut hall = open(None);
    hall.put(DESK, "contract_desk");
    power(&mut hall, DESK);
    hall.put(DESK.offset([0, 0, 2]), "contract_bench");
    hall.put(SITE, "contract_site");
    power(&mut hall, SITE);
    hall.run(100);
    hall
}

fn give(hall: &mut Hall, at: BlockPos, item: &str, n: u32) {
    let id = hall.item(item);
    let put = |m: &mut mw_machine::Machine| m.input.insert(id, n);
    let got = hall.state.industry.with_machine(at, put);
    assert_eq!(got, Some(n), "{item} 放不进去");
}

/// 像管道那样把出货格取空，返回 `item` 取到几件。
fn drain(hall: &mut Hall, at: BlockPos, item: &str) -> u32 {
    let id = hall.item(item);
    let take = |m: &mut mw_machine::Machine| {
        let mine = m.output.extract(id, u32::MAX);
        for (other, n) in m.output.items() {
            m.output.extract(other, n);
        }
        mine
    };
    hall.state.industry.with_machine(at, take).unwrap()
}

fn view(hall: &Hall) -> ContractView {
    hall.state.contract_view(DESK).unwrap()
}

fn press(hall: &mut Hall, key: &str) {
    hall.state.press_site(DESK, key).unwrap();
}

/// 按页面上列的现做法把这一期的货交齐。
fn deliver(hall: &mut Hall) {
    for lot in view(hall).lots {
        for (item, need, ..) in lot.items {
            let mut left = need as u32;
            while left > 0 {
                let batch = left.min(64);
                give(hall, DESK, &item, batch);
                left -= batch;
                hall.run(100);
            }
        }
    }
}

#[test]
fn an_order_is_signed_delivered_inspected_and_paid() {
    let mut hall = yard();
    assert_eq!(view(&hall).contract.as_deref(), Some("spares_steam"));
    press(&mut hall, "contract_take:spares_steam");
    give(&mut hall, DESK, "gear_steel", 16);
    give(&mut hall, DESK, "rod_steel", 32);
    give(&mut hall, DESK, "gravel", 5);
    hall.run(200);
    assert_eq!(drain(&mut hall, DESK, "gravel"), 5, "用不上的货原样退出");
    hall.run(80_000);
    assert_eq!(drain(&mut hall, DESK, "iron_ore"), 96);
    let done = hall.state.take_contract_milestones();
    assert!(done.contains(&"done:spares_steam".to_owned()), "{done:?}");
}

#[test]
fn no_bench_says_so_and_no_power_stops() {
    let mut hall = yard();
    press(&mut hall, "contract_take:spares_steam");
    hall.world.set_block(DESK.offset([0, 0, 2]), AIR);
    give(&mut hall, DESK, "gear_steel", 16);
    hall.run(100_000);
    assert_eq!(view(&hall).state, OfficeState::NoBench);
    hall.world.set_block(DESK.offset([-1, 0, 0]), AIR);
    hall.run(100);
    assert_eq!(view(&hall).state, OfficeState::NoPower);
}

/// 从头办到矿区铁路第一期：箱子运到远处工地，长出路基；中途存读档。
#[test]
fn a_project_ships_crates_to_the_site_and_survives_a_save() {
    let mut hall = yard();
    press(&mut hall, "contract_take:rail_boiler");
    deliver(&mut hall);
    hall.run(600_000);
    assert_eq!(view(&hall).contract.as_deref(), Some("spares_steam"));
    assert_eq!(drain(&mut hall, DESK, "ingot_steel"), 64);

    press(&mut hall, "contract_take:mine_rail");
    deliver(&mut hall);
    hall.run(600_000);
    assert_eq!(view(&hall).state, OfficeState::Shipping);
    let sealed = view(&hall).lots;
    assert!(sealed.iter().all(|l| l.items.iter().all(|i| i.2 == i.1)));
    assert_eq!(drain(&mut hall, DESK, "mine_rail_crate"), 2);
    give(&mut hall, SITE, "mine_rail_crate", 1);
    hall.run(200);

    let dir = std::env::temp_dir().join(format!("mw-contract-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = DirStore::create(&dir, &hall.reg, Default::default()).unwrap();
    assert!(hall.state.save_domains(&mut store).is_empty());
    let before = hall.state.contract_site_view(SITE).unwrap();
    assert_eq!(before.projects, [("mine_rail".to_owned(), 1, 1, 2)]);
    let now = hall.state.industry.now_ms();
    let mut again = open(Some(&mut store));
    again.state.align(now, &mut store).unwrap();
    assert_eq!(
        again.state.contract_site_view(SITE).unwrap().projects,
        before.projects
    );
    let _ = std::fs::remove_dir_all(&dir);

    give(&mut hall, SITE, "mine_rail_crate", 1);
    hall.run(200);
    let builds: Vec<_> = hall.state.contract_builds().collect();
    assert_eq!(builds.len(), 5 * 20 + 3 * 20);
    assert!(builds
        .iter()
        .all(|(p, name)| p.z > SITE.z && name.starts_with("base:")));
    assert_eq!(drain(&mut hall, SITE, "ingot_steel"), 32);
    assert_eq!(view(&hall).phase, (2, 3));
    // 第二期还没发货，工地台仍认得这个项目。
    let site = hall.state.contract_site_view(SITE).unwrap();
    assert_eq!(site.projects, [("mine_rail".to_owned(), 2, 0, 2)]);
}

/// 只靠一台蒸汽机和一截传动轴给 `at` 供能，返回蒸汽机。
fn shaft(hall: &mut Hall, at: BlockPos) -> BlockPos {
    hall.put(at.offset([-1, 0, 0]), "drive_shaft:x");
    let engine = at.offset([-2, 0, 0]);
    hall.put(engine, "steam_engine_t1");
    hall.run(100);
    engine
}

/// 给蒸汽机添满汽再推进，隔五秒添一次。
fn steam(hall: &mut Hall, engines: &[BlockPos], ms: u64) {
    let steam = hall.state.industry.shop.fluid_id("steam").unwrap();
    for _ in 0..ms.div_ceil(5_000) {
        for &engine in engines {
            let fill = |m: &mut mw_machine::Machine| {
                m.tanks_in[0].write().unwrap().fill(steam, 16_000).unwrap();
            };
            hall.state.industry.with_machine(engine, fill).unwrap();
        }
        hall.run(ms.min(5_000));
    }
}

/// 动力站工程接单时还没有电缆：合同台、检测台和工地台只靠轴传动，也能从接单走到完工。
#[test]
fn the_power_station_is_built_without_any_cable() {
    let mut hall = open(None);
    hall.put(DESK, "contract_desk");
    hall.put(DESK.offset([0, 0, 2]), "contract_bench");
    hall.put(SITE, "contract_site");
    let engines = [shaft(&mut hall, DESK), shaft(&mut hall, SITE)];
    steam(&mut hall, &engines, 1_000);
    press(&mut hall, "contract_take:era_steam");
    steam(&mut hall, &engines, 1_000);
    assert_eq!(view(&hall).contract.as_deref(), Some("era_steam"));
    for phase in 1..=2 {
        assert_eq!(view(&hall).phase, (phase, 2));
        for lot in view(&hall).lots {
            for (item, need, ..) in lot.items {
                let mut left = need as u32;
                while left > 0 {
                    let batch = left.min(64);
                    give(&mut hall, DESK, &item, batch);
                    left -= batch;
                    steam(&mut hall, &engines, 200);
                }
            }
        }
        // 验收按批占检测台，一期要几十分钟游戏时间。
        for _ in 0..90 {
            if view(&hall).state == OfficeState::Shipping {
                break;
            }
            steam(&mut hall, &engines, 60_000);
        }
        let crates = drain(&mut hall, DESK, "era_power_crate");
        assert_eq!(crates, 4, "{:?}", view(&hall));
        give(&mut hall, SITE, "era_power_crate", crates);
        steam(&mut hall, &engines, 30_000);
        let done = hall.state.take_contract_milestones();
        let want = format!("phase:era_steam:{phase}");
        assert!(done.contains(&want), "{done:?} {:?}", view(&hall));
    }
    assert_eq!(
        drain(&mut hall, SITE, "era_plan_electric"),
        1,
        "图纸在工地台领"
    );
}

#[test]
fn a_desk_stops_when_its_shaft_is_broken() {
    let mut hall = open(None);
    hall.put(DESK, "contract_desk");
    hall.put(DESK.offset([0, 0, 2]), "contract_bench");
    let engines = [shaft(&mut hall, DESK)];
    steam(&mut hall, &engines, 1_000);
    press(&mut hall, "contract_take:era_steam");
    steam(&mut hall, &engines, 1_000);
    assert_ne!(view(&hall).state, OfficeState::NoPower);
    hall.world.set_block(DESK.offset([-1, 0, 0]), AIR);
    steam(&mut hall, &engines, 1_000);
    assert_eq!(view(&hall).state, OfficeState::NoPower);
}
