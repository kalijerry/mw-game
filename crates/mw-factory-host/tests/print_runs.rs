//! 照图纸搭出来的束流大厅和复合材料车间真的能出货：图纸按钮点完，接电投料就行。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::{HallPrint, HALL_PRINTS};
use mw_machine::Machine;
use mw_world::{BlockPos, Chunk, AIR, CHUNK_SIZE};

const ORIGIN: BlockPos = BlockPos::new(2, 2, 2);

/// 照图纸 `id` 搭一座，东墙的能量口外接电缆和电源。返回场地、图纸和图纸原点。
fn raise(id: &str) -> (Hall, &'static HallPrint, BlockPos) {
    let print = *HALL_PRINTS.iter().find(|p| p.id == id).unwrap();
    let mut hall = Hall::open(None);
    // 场地缺省只铺 80 格宽，复合材料车间更长。
    for (x, z) in (5..10).flat_map(|x| (0..8).map(move |z| (x, z))) {
        for y in 0..3 {
            let near = BlockPos::new(0, 0, 0).offset([x, y, z].map(|v| v * CHUNK_SIZE));
            hall.world.insert_chunk(near.chunk(), Chunk::filled(AIR));
        }
    }
    hall.world.drain_events();
    let terminal = ORIGIN.offset(print.terminal);
    hall.put(terminal, print.terminal_block);
    let plan = print.plan(&hall.reg, hall.at(terminal), 0, |_| Some(mw_world::AIR));
    for (pos, block) in plan.unwrap().gaps() {
        hall.world.set_block(pos, block);
    }
    for (at, name) in print.layout() {
        if name.starts_with("port_energy") {
            let p = ORIGIN.offset(at);
            hall.put(p.offset([1, 0, 0]), "cable_t7");
            hall.put(p.offset([2, 0, 0]), "creative_source");
        }
    }
    hall.run(3_000);
    (hall, print, ORIGIN)
}

/// 图纸上第一个叫 `name` 的方块的位置。
fn spot(print: &HallPrint, name: &str) -> BlockPos {
    let layout = print.layout();
    let found = layout.iter().find(|(_, n)| **n == name);
    ORIGIN.offset(*found.unwrap().0)
}

fn feed(hall: &mut Hall, port: BlockPos, key: &str, n: u32) {
    let id = hall.item(key);
    let put = |m: &mut Machine| m.input.insert(id, n);
    let port = hall.at(port);
    assert_eq!(
        hall.state.industry.with_machine(port, put),
        Some(n),
        "{key}"
    );
}

fn pour(hall: &mut Hall, port: BlockPos, fluid: &str, ml: u32) {
    let id = hall.state.industry.shop.fluid_id(fluid).unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(id, ml);
    let port = hall.at(port);
    assert_eq!(hall.state.industry.with_machine(port, fill), Some(Ok(ml)));
}

#[test]
fn every_beam_print_makes_its_product() {
    type Goods = &'static [(&'static str, u32)];
    let cases: [(&str, Goods, (&str, u32)); 4] = [
        ("beam_line_hall", &[("wafer_clean", 8)], ("wafer_doped", 8)),
        (
            "beam_long_hall",
            &[("decay_pellet_spent", 1)],
            ("decay_pellet", 1),
        ),
        (
            "beam_light_ring",
            &[("wafer_filmed", 4), ("photomask", 1)],
            ("wafer_g4", 4),
        ),
        (
            "beam_proton_ring",
            &[("cast_blade", 8), ("alumina", 16)],
            ("turbine_blade", 8),
        ),
    ];
    for (id, inputs, (want, n)) in cases {
        let (mut hall, print, origin) = raise(id);
        for &(key, count) in inputs {
            feed(&mut hall, spot(print, "port_item_in"), key, count);
        }
        pour(
            &mut hall,
            spot(print, "port_fluid_in_t4"),
            "distilled_water",
            4_000,
        );
        hall.run(60_000);
        let view = hall
            .state
            .plant_view(hall.at(origin.offset(print.terminal)));
        let out = hall.output(spot(print, "port_item_out"), want);
        assert_eq!(out, n, "{id}: {view:?}");
    }
}

#[test]
fn the_printed_composite_shop_keeps_its_long_stations_in_line() {
    let (mut hall, print, origin) = raise("composite_shop");
    // 一个进料口一种料最多 64，碳纤维束分三个口。
    let taps: Vec<BlockPos> = print
        .layout()
        .iter()
        .filter(|(_, n)| **n == "port_item_in")
        .map(|(at, _)| ORIGIN.offset(*at))
        .collect();
    for &tap in &taps[..3] {
        feed(&mut hall, tap, "carbon_tow", 64);
    }
    feed(&mut hall, taps[3], "epoxy_resin", 48);
    feed(&mut hall, taps[3], "polyimide_film", 32);
    pour(
        &mut hall,
        spot(print, "port_fluid_in_t4"),
        "nitrogen",
        8_000,
    );
    hall.run(400_000);
    let view = hall
        .state
        .plant_view(hall.at(origin.offset(print.terminal)))
        .unwrap();
    assert_ne!(view.stall, Some(mw_mod_plant::Stall::OffLane), "{view:?}");
    let out = spot(print, "port_item_out");
    // 检过的梁和板会接着被胶接工位拿去做机翼、桨叶和贮箱。
    let goods = [
        "composite_panel",
        "composite_beam",
        "vehicle_wing",
        "vehicle_propeller",
        "rocket_tank",
    ];
    let made: u32 = goods.iter().map(|key| hall.output(out, key)).sum();
    assert!(made > 0, "{view:?}");
}
