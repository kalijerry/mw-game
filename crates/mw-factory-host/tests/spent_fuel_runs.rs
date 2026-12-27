//! 乏燃料后处理整套跑通：泡凉的燃料棒溶进硝酸，溶液经管子进离心机分出铀，残渣烧成玻璃固化块。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_mod_logistics::site::Conduits;
use mw_world::BlockPos;

const DISSOLVER: BlockPos = BlockPos::new(10, 3, 10);
const PIPE: BlockPos = BlockPos::new(11, 3, 10);
// 三档离心机占三格宽两格深，主格在正中前排。
const SPINNER: BlockPos = BlockPos::new(13, 3, 10);
const FURNACE: BlockPos = BlockPos::new(20, 3, 10);

/// 机器背后接一段电缆和一只创造电源。
fn power(hall: &mut Hall, at: BlockPos, tier: u8) {
    hall.put(at.offset([0, 0, 1]), &format!("cable_t{tier}"));
    hall.put(at.offset([0, 0, 2]), "creative_source");
}

fn run(hall: &mut Hall, conduits: &mut Conduits, ms: u64) {
    let mut events = hall.world.drain_events();
    mw_world::body::mend(&mut hall.world, &hall.reg, &events);
    events.extend(hall.world.drain_events());
    for _ in 0..ms / 50 {
        let industry = &mut hall.state.industry;
        industry.apply_with_pipes(&hall.world, conduits, &mut hall.chests, &events);
        events.clear();
        hall.state.advance(50).unwrap();
    }
}

fn feed(hall: &mut Hall, at: BlockPos, key: &str, n: u32) {
    let id = hall.item(key);
    let put = |m: &mut Machine| m.input.insert(id, n);
    let at = hall.at(at);
    assert_eq!(hall.state.industry.with_machine(at, put), Some(n), "{key}");
}

#[test]
fn spent_rods_become_uranyl_and_glass() {
    let mut hall = Hall::open(None);
    hall.put(DISSOLVER, "chem_controller_t2");
    hall.put(PIPE, "fluid_pipe_t2");
    hall.put(SPINNER, "centrifuge_t3");
    hall.put(FURNACE, "foundry_controller_t3");
    power(&mut hall, DISSOLVER, 2);
    power(&mut hall, SPINNER.offset([0, 0, 1]), 3);
    power(&mut hall, FURNACE, 3);
    let mut conduits = Conduits::new(&hall.reg);
    run(&mut hall, &mut conduits, 1_000);
    for (at, tier) in [(DISSOLVER, 2), (SPINNER.offset([0, 0, 1]), 3), (FURNACE, 3)] {
        let source = hall.at(at.offset([0, 0, 2]));
        let factory = &mut hall.state.industry.shop.factory;
        assert_eq!(factory.set_creative_tier(source, tier), Some(tier));
    }

    feed(&mut hall, DISSOLVER, "fission_rod_cooled", 4);
    let acid = hall.state.industry.shop.fluid_id("nitric_acid").unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(acid, 800);
    let at = hall.at(DISSOLVER);
    assert_eq!(hall.state.industry.with_machine(at, fill), Some(Ok(800)));
    run(&mut hall, &mut conduits, 200_000);

    assert_eq!(hall.output(SPINNER, "high_level_waste"), 4);
    let uranyl = hall
        .state
        .industry
        .shop
        .fluid_id("uranyl_solution")
        .unwrap();
    let at = hall.at(SPINNER);
    let read = |m: &Machine| m.tanks_out[0].read().unwrap().contents();
    let got = hall.state.industry.read_machine(at, read).unwrap();
    assert_eq!(got, Some((uranyl, 800)));

    feed(&mut hall, FURNACE, "high_level_waste", 4);
    feed(&mut hall, FURNACE, "glass", 2);
    run(&mut hall, &mut conduits, 40_000);
    assert_eq!(hall.output(FURNACE, "vitrified_waste"), 1);
}
