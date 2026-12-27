//! 抽油机从钻井走到出井口液：用钻头、泥浆、套管和水打到储层，再换注水取液。

mod hall_kit;

use hall_kit::Hall;
use mw_fluidfield::reservoir::{Bit, Mud, Reservoir};
use mw_machine::Machine;
use mw_mod_fluidfield::Fault;
use mw_world::BlockPos;

#[test]
fn a_rig_drills_to_the_reservoir_then_lifts_with_water() {
    let field = mw_mod_fluidfield::Wells::new(1, Default::default());
    let columns = (-3000..3000).step_by(48).map(|x| BlockPos::new(x, 2, 0));
    let mut oil = columns.filter(|&p| field.field_at(p).is_some_and(|f| f.fluid == "crude_oil"));
    let at = oil.next().expect("种子 1 下有油田");
    let res = Reservoir::of(&field.field_at(at).unwrap());
    let bit = match res.bit() {
        Bit::Soft => "soft",
        Bit::Medium => "medium",
        Bit::Hard => "hard",
    };
    let mud = match res.advised_mud() {
        Mud::Light => "light",
        Mud::Heavy => "heavy",
    };
    let cycles = res.depth.div_ceil(200);

    let mut hall = Hall::open(None);
    let chunk = mw_world::ChunkPos::new(at.x.div_euclid(16), 0, 0);
    hall.world
        .insert_chunk(chunk, mw_world::Chunk::filled(mw_world::AIR));
    hall.put(at, "pump_rig_t3");
    let generator = BlockPos::new(at.x, 2, 2);
    hall.put(BlockPos::new(at.x, 2, 1), "cable_t3");
    hall.put(generator, "generator_rare_earth_t3");
    hall.run(2_000);
    assert!(hall.state.industry.add_fuel(generator, "coal", 64) > 0);

    // 料多备两份，井打成后应当停在那里不再出废浆。
    let items = [
        format!("well_bit_{bit}"),
        format!("well_mud_{mud}"),
        "well_casing".to_string(),
    ];
    for key in &items {
        let item = hall.item(key);
        let load = |m: &mut Machine| m.input.insert(item, cycles + 2);
        assert_eq!(
            hall.state.industry.with_machine(at, load),
            Some(cycles + 2),
            "{key}"
        );
    }
    // 抽油机有不耗料的原油配方垫底，钻井和增产都要手动选配方。
    let choose = |hall: &mut Hall, key: &str| {
        let shop = &hall.state.industry.shop;
        let out = shop.fluid_id(key).unwrap();
        let recipe = shop
            .recipes_at(at)
            .into_iter()
            .find(|r| r.fluids.outputs.iter().any(|&(id, _)| id == out))
            .unwrap_or_else(|| panic!("没有出 {key} 的配方"));
        hall.state
            .industry
            .shop
            .set_recipe_choice(at, Some(recipe.id))
            .unwrap();
    };
    choose(&mut hall, &format!("bore_{bit}_{mud}"));
    let water = hall.state.industry.shop.fluid_id("water").unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(water, 4_000);
    let held = |m: &Machine| {
        m.tanks_out
            .iter()
            .filter_map(|t| t.read().unwrap().contents().map(|c| (c.0, c.1)))
            .collect::<Vec<_>>()
    };
    for _ in 0..(cycles + 6) {
        let _ = hall.state.industry.with_machine(at, fill);
        hall.run(2_000);
    }
    let slurry = hall
        .state
        .industry
        .shop
        .fluid_id(&format!("bore_{bit}_{mud}"))
        .unwrap();
    let tanks = hall.state.industry.read_machine(at, held).unwrap();
    assert!(
        tanks.contains(&(slurry, cycles * 1_000)),
        "深 {} 米 {tanks:?}",
        res.depth
    );

    // 取走剩下的钻井料，只留水：同一口井出注水井口液。
    let ids: Vec<_> = items.iter().map(|key| hall.item(key)).collect();
    let clear = |m: &mut Machine| {
        for &item in &ids {
            m.input.extract(item, u32::MAX);
        }
    };
    hall.state.industry.with_machine(at, clear);
    // 出液罐只有一个：废泥浆先排走，井口液才进得来。
    let empty = |m: &mut Machine| m.tanks_out[0].write().unwrap().drain(u32::MAX);
    hall.state.industry.with_machine(at, empty);
    choose(&mut hall, "flooded_fluid");
    for _ in 0..4 {
        let _ = hall.state.industry.with_machine(at, fill);
        hall.run(2_000);
    }
    let flooded = hall.state.industry.shop.fluid_id("flooded_fluid").unwrap();
    let tanks = hall.state.industry.read_machine(at, held).unwrap();
    assert!(
        tanks.iter().any(|&(id, ml)| id == flooded && ml > 0),
        "{tanks:?}"
    );

    // 布局好坏：同一口井，没有集输设备时零散拉油、注水没有压头；摆好后拿足。
    let lift = |hall: &mut Hall| {
        hall.state.industry.with_machine(at, empty);
        for _ in 0..4 {
            let _ = hall.state.industry.with_machine(at, fill);
            hall.run(2_000);
        }
        let tanks = hall.state.industry.read_machine(at, held).unwrap();
        tanks.iter().find(|t| t.0 == flooded).map_or(0, |t| t.1)
    };
    let loose = lift(&mut hall);
    let window = |hall: &mut Hall| {
        let industry = &hall.state.industry;
        industry.wells.as_ref().unwrap().faults(at)
    };
    assert_eq!(window(&mut hall), [Fault::NoStation, Fault::NoInjector]);
    // 轻量版规则：同一口散井不减产。
    hall.state.set_free_gathering(true);
    assert!(window(&mut hall).is_empty());
    assert!(lift(&mut hall) >= loose * 3);
    hall.state.set_free_gathering(false);
    let north = mw_world::ChunkPos::new(at.x.div_euclid(16), 0, 1);
    hall.world
        .insert_chunk(north, mw_world::Chunk::filled(mw_world::AIR));
    let gathering = BlockPos::new(at.x, 2, 8);
    let injector = BlockPos::new(at.x, 2, 20);
    hall.put(gathering, "oil_gathering_station");
    hall.put(injector, "water_injection_station");
    let planned = lift(&mut hall);
    assert!(planned >= loose * 3, "散井 {loose}，成网 {planned}");
    assert!(window(&mut hall).is_empty());
    assert!(hall.state.industry.use_block(injector));
    assert_eq!(
        hall.state.industry.take_notice(),
        Some("ui.site.act.oil_injector_working")
    );
    // 拆掉集油站，产量掉回去。
    hall.put(gathering, "cable_t3");
    assert!(lift(&mut hall) < planned);
}
