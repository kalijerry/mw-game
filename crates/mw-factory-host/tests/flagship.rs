//! 旗舰工程走工厂宿主：磁浮干线从签约、收货、发箱到建成，通车后急件从远端运回。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::{ContractView, OfficeState};
use mw_world::{BlockPos, Chunk, ChunkPos, AIR};

const DESK: BlockPos = BlockPos::new(8, 8, 8);
const NEAR: BlockPos = BlockPos::new(60, 8, 8);
const FAR: BlockPos = BlockPos::new(600, 8, 8);

fn power(hall: &mut Hall, at: BlockPos) {
    hall.put(at.offset([-1, 0, 0]), "cable_t4");
    hall.put(at.offset([-2, 0, 0]), "creative_source");
}

fn yard() -> Hall {
    let mut hall = Hall::open(None);
    for x in (-2..=5).chain(36..=39) {
        for (y, z) in (0..2).flat_map(|y| (-2..=3).map(move |z| (y, z))) {
            hall.world
                .insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
        }
    }
    hall.put(DESK, "contract_desk");
    power(&mut hall, DESK);
    hall.put(DESK.offset([0, 0, 2]), "contract_bench");
    for site in [NEAR, FAR] {
        hall.put(site, "contract_site");
        power(&mut hall, site);
    }
    hall.run(100);
    hall
}

fn view(hall: &Hall) -> ContractView {
    hall.state.contract_view(DESK).unwrap()
}

fn give(hall: &mut Hall, at: BlockPos, item: &str, n: u32) {
    let id = hall.item(item);
    let put = |m: &mut mw_machine::Machine| m.input.insert(id, n);
    assert_eq!(hall.state.industry.with_machine(at, put), Some(n), "{item}");
}

/// 取空出货格，返回 `item` 取到几件。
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

/// 检到不再是“正在收货”为止。
fn inspect(hall: &mut Hall) {
    for _ in 0..40 {
        if view(hall).state != OfficeState::Gathering {
            return;
        }
        hall.run(100_000);
    }
}

/// 签下 `id` 并办完全部分期。
fn complete(hall: &mut Hall, id: &str, site: Option<(BlockPos, &str)>) {
    while view(hall).contract.as_deref() != Some(id) {
        hall.state.press_site(DESK, "contract_next").unwrap();
    }
    let phases = view(hall).phase.1;
    hall.state
        .press_site(DESK, &format!("contract_take:{id}"))
        .unwrap();
    for _ in 0..phases {
        let crates = view(hall).crates as u32;
        deliver(hall);
        inspect(hall);
        if let Some((at, item)) = site {
            assert_eq!(view(hall).state, OfficeState::Shipping, "{id}");
            assert_eq!(drain(hall, DESK, item), crates);
            give(hall, at, item, crates);
            hall.run(200);
        }
        drain(hall, DESK, "coal");
        if let Some((at, _)) = site {
            drain(hall, at, "coal");
        }
    }
}

#[test]
fn a_maglev_line_is_built_from_delivered_goods_and_then_hauls_freight_home() {
    let mut hall = yard();
    complete(&mut hall, "rail_boiler", None);
    complete(&mut hall, "mine_rail", Some((NEAR, "mine_rail_crate")));
    // 四面堵住时货齐了也封不了箱。
    let walls = [[5, 0, 0], [-5, 0, 0], [0, 0, 5], [0, 0, -5]];
    for side in walls {
        hall.put(DESK.offset(side), "concrete");
    }
    hall.run(100);
    while view(&hall).contract.as_deref() != Some("maglev_trunk") {
        hall.state.press_site(DESK, "contract_next").unwrap();
    }
    hall.state
        .press_site(DESK, "contract_take:maglev_trunk")
        .unwrap();
    deliver(&mut hall);
    for _ in 0..40 {
        hall.run(100_000);
    }
    assert_eq!(view(&hall).state, OfficeState::NoExit);
    // 拆开东面那一格就有了通道。
    hall.world.set_block(DESK.offset([5, 0, 0]), AIR);
    hall.run(200);
    assert_eq!(view(&hall).state, OfficeState::Shipping);
    assert_eq!(drain(&mut hall, DESK, "maglev_trunk_crate"), 6);
    give(&mut hall, FAR, "maglev_trunk_crate", 6);
    hall.run(200);
    for phase in 2..=5 {
        // 低温管和超导磁体不在这套测试物品表里，第三期走常导线圈。
        if phase == 3 {
            hall.state
                .press_site(DESK, "contract_spec:levitation")
                .unwrap();
        }
        let crates = view(&hall).crates as u32;
        deliver(&mut hall);
        inspect(&mut hall);
        assert_eq!(drain(&mut hall, DESK, "maglev_trunk_crate"), crates);
        give(&mut hall, FAR, "maglev_trunk_crate", crates);
        hall.run(200);
    }
    assert_eq!(hall.state.contract_ride(DESK), Some(FAR));
    assert_eq!(hall.state.contract_ride(FAR), Some(DESK));
    drain(&mut hall, DESK, "coal");
    give(&mut hall, FAR, "iron_ore", 40);
    hall.run(11_000);
    assert_eq!(drain(&mut hall, DESK, "iron_ore"), 40);
}
