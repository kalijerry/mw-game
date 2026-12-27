//! 生物制造厂端到端：营养液、蒸汽和压缩空气进厂，扩培菌种、发酵提酶；组织灌流培养、检测、接合。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_world::BlockPos;

/// 按车间图纸搭一座，四个进液口依次灌营养液、蒸汽、压缩空气和蒸馏水。
fn open() -> (Hall, BlockPos) {
    let prints = mw_factory_host::hall_prints_of("base:plant_terminal_bio");
    let (_, print) = prints.into_iter().next().expect("应有生物车间图纸");
    let mut hall = Hall::open_at(BlockPos::new(0, 0, 0), None);
    let origin = BlockPos::new(2, 2, 2);
    hall.put(origin, print.terminal_block);
    let terminal = hall.at(origin);
    let plan = print.plan(&hall.reg, terminal, 0, |_| Some(mw_world::AIR));
    for (pos, block) in plan.unwrap().gaps() {
        hall.world.set_block(pos, block);
    }
    let from = terminal.offset(print.terminal.map(|v| -v));
    for (at, name) in print.layout() {
        if name.starts_with("port_energy") {
            let p = from.offset(at);
            hall.put(p.offset([1, 0, 0]), "cable_t6");
            hall.put(p.offset([2, 0, 0]), "creative_source");
        }
    }
    hall.run(3_000);
    (hall, from)
}

#[test]
fn the_printed_bio_shop_is_formed_and_every_station_served() {
    let (hall, from) = open();
    let terminal = from.offset([1, 1, 1]);
    let view = hall.state.plant_view(terminal).unwrap();
    assert!(view.formed && view.missing.is_empty(), "{view:?}");
    let prints = mw_factory_host::hall_prints_of("base:plant_terminal_bio");
    for (at, name) in prints.into_iter().next().unwrap().1.layout() {
        if name.starts_with("bio_") {
            let piece = hall.state.plant_piece(from.offset(at)).unwrap();
            assert!(piece.lacking.is_empty(), "{name} {:?}", piece.lacking);
        }
    }
}

fn pour(hall: &mut Hall, port: BlockPos, fluid: &str, ml: u32) {
    let id = hall.state.industry.shop.fluid_id(fluid).unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(id, ml);
    assert_eq!(hall.state.industry.with_machine(port, fill), Some(Ok(ml)));
}

/// 只给营养液和蒸汽、不给压缩空气：灭菌照做，扩培停在原地；补上空气后接着走，出菌株并发酵提酶。
#[test]
fn a_missing_line_stalls_and_resumes_without_loss() {
    let (mut hall, from) = open();
    let port = |z| from.offset([0, 1, z]);
    pour(&mut hall, port(7), "nutrient", 4_000);
    pour(&mut hall, port(9), "steam", 2_000);
    pour(&mut hall, port(13), "distilled_water", 4_000);
    hall.run(200_000);
    let count = |hall: &Hall| hall.output(from.offset([22, 1, 4]), "enzyme_prep");
    assert_eq!(count(&hall), 0);
    pour(&mut hall, port(11), "compressed_air", 4_000);
    hall.run(300_000);
    assert!(count(&hall) > 0, "补上空气后应能提出酶制剂");
}
