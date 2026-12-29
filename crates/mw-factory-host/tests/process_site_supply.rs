//! 工艺结构耗材预算、多工位防透支、非 100ms 步长确定性与拆机退料回归测试（#6051 复核）。

mod process_site_kit;

use mw_machine::MachineView;
use mw_mod_machine::{ProcessKind, ProcessSite, ProcessSpec, ProcessStall, Workshop};
use mw_mod_structure::{
    process_sample_blueprint_json, StructureSite, PROCESS_SAMPLE_CTRL, PROCESS_SAMPLE_ID,
};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};
use process_site_kit::{registry, CTRL};

const SUPPLY_SPEC: ProcessSpec = ProcessSpec {
    blueprint_id: PROCESS_SAMPLE_ID,
    controller_block: PROCESS_SAMPLE_CTRL,
    station_block: "base:press",
    default_kind: ProcessKind {
        tier: 1,
        input_cap: 64,
        output_cap: 64,
        tanks_in: &[4000, 4000],
        tanks_out: &[4000],
    },
    supply_item: Some("coal"),
    supply_per_batch: 1,
    cap: mw_mod_machine::sample_cap,
};

struct SupplyRig {
    reg: mw_world::Registry,
    world: World,
    shop: Workshop,
    structs: StructureSite,
    site: ProcessSite,
    coal: u32,
    ingot: u32,
    gear: u32,
}

impl SupplyRig {
    fn new(layers: i32) -> Self {
        let reg = registry();
        let (items, recipes) = mw_content::plant_items_with(r#"{"items":[]}"#).unwrap();
        let mut shop = Workshop::with_catalog(&reg, items, &recipes).unwrap();
        let site = ProcessSite::install(&mut shop, &reg, &[SUPPLY_SPEC]);
        let bp_json = process_sample_blueprint_json();
        let structs = StructureSite::new(&reg, &[bp_json.as_str()]).unwrap();
        let mut world = World::new();
        for cx in -1..=2 {
            for cz in -1..=2 {
                world.insert_chunk(ChunkPos::new(cx, 0, cz), Chunk::filled(AIR));
            }
        }
        let coal = shop.items().id("coal").unwrap().0;
        let ingot = shop.items().id("iron_ingot").unwrap().0;
        let gear = shop.items().id("gear").unwrap().0;
        let mut rig = Self {
            reg,
            world,
            shop,
            structs,
            site,
            coal,
            ingot,
            gear,
        };
        rig.set(CTRL, PROCESS_SAMPLE_CTRL);
        rig.set(CTRL.offset([0, -1, 0]), "base:shell_t1");
        rig.set(CTRL.offset([0, 0, -1]), "base:port_item_in");
        rig.set(CTRL.offset([0, 0, 1]), "base:port_energy_t1");
        rig.set(CTRL.offset([0, 0, 2]), "base:cable_t1");
        rig.set(CTRL.offset([0, 0, 3]), "base:generator");
        rig.set(CTRL.offset([-1, 0, 0]), "base:port_supply");
        for k in 1..=layers {
            rig.set(CTRL.offset([k, 0, 0]), "base:shell_t1");
        }
        rig.set(CTRL.offset([layers + 1, 0, 0]), "base:port_item_out");
        rig.flush();
        mw_mod_power::site::insert_fuel(&mut rig.shop.factory, CTRL.offset([0, 0, 3]), coal, 20);
        let gear_recipe = rig
            .shop
            .recipes_at(CTRL)
            .into_iter()
            .find(|r| r.outputs == [(gear, 1)])
            .expect("press gear recipe")
            .id;
        rig.shop
            .with_machine(CTRL, |m| m.set_recipe_choice(Some(gear_recipe)));
        rig
    }

    fn set(&mut self, pos: BlockPos, name: &str) {
        self.world.set_block(pos, self.reg.lookup(name).unwrap());
    }

    fn flush(&mut self) {
        let events = self.world.drain_events();
        self.structs.apply(&self.world, &events);
        self.shop.factory.on_events(&self.world, &events);
        self.site.apply(
            &mut self.shop.factory,
            &self.world,
            &events,
            |p| self.structs.formed_info(p),
            |p| self.structs.formed_ports(p, &self.world),
            |p| self.structs.report(p).cloned(),
        );
    }
}

#[test]
fn seven_layer_supply_budget_never_opens_more_batches_than_paid() {
    for step in [5_000_u64, 100, 17] {
        let mut rig = SupplyRig::new(7);
        assert_eq!(rig.site.view_at(CTRL).unwrap().slots, 5);
        rig.shop
            .with_machine(CTRL.offset([0, 0, -1]), |m| m.input.insert(rig.ingot, 10));
        rig.shop
            .with_machine(CTRL.offset([-1, 0, 0]), |m| m.input.insert(rig.coal, 1));
        let mut left = 5_000_u64;
        while left > 0 {
            let dt = left.min(step);
            rig.shop.advance(dt).unwrap();
            left -= dt;
        }
        let out = rig
            .shop
            .read_machine(CTRL.offset([8, 0, 0]), |m| m.output.count(rig.gear));
        let in_left = rig
            .shop
            .read_machine(CTRL, |m| (m.input.count(rig.ingot), m.batches().len()));
        assert_eq!(out, Some(1), "step={step}: only 1 paid batch may complete");
        assert_eq!(
            in_left,
            Some((8, 0)),
            "step={step}: remaining 8 ingots stay"
        );
        let v = rig.site.view_at(CTRL).unwrap();
        assert_eq!(v.supply_buf, 0);
        assert_eq!(v.stall, ProcessStall::MissingSupply);
    }
}

#[test]
fn supply_refill_waits_for_100ms_period_regardless_of_step_size() {
    let mut rig = SupplyRig::new(3);
    // 先把时钟移到非 100ms 边界（50ms），再放入耗材，推进到 70ms 仍不应补料。
    rig.shop.advance(50).unwrap();
    rig.shop
        .with_machine(CTRL.offset([-1, 0, 0]), |m| m.input.insert(rig.coal, 2));
    rig.shop.advance(20).unwrap();
    let v70 = rig.site.view_at(CTRL).unwrap();
    assert_eq!(v70.supply_buf, 0, "must not refill at non-100ms tick");
    assert_eq!(v70.stall, ProcessStall::MissingSupply);
    // 再推进 30ms 到恰好 100ms，立即补入缓冲。
    rig.shop.advance(30).unwrap();
    assert_eq!(rig.site.view_at(CTRL).unwrap().supply_buf, 2);
}

#[test]
fn breaking_controller_refunds_supply_buf_without_losing_items() {
    let mut rig = SupplyRig::new(3);
    rig.shop
        .with_machine(CTRL.offset([-1, 0, 0]), |m| m.input.insert(rig.coal, 3));
    rig.shop.advance(200).unwrap();
    assert_eq!(rig.site.view_at(CTRL).unwrap().supply_buf, 3);
    assert_eq!(
        rig.shop
            .read_machine(CTRL.offset([-1, 0, 0]), |m| m.input.count(rig.coal)),
        Some(0)
    );
    // 拆掉控制器 -> 耗材退回耗材口或进入掉落物，总数守恒为 3。
    rig.set(CTRL, "base:air");
    rig.flush();
    let port_coal = rig
        .shop
        .read_machine(CTRL.offset([-1, 0, 0]), |m| m.input.count(rig.coal))
        .unwrap_or(0);
    let dropped_coal: u32 = rig
        .site
        .take_dropped()
        .into_iter()
        .flat_map(|d| d.items)
        .filter(|(i, _)| *i == rig.coal)
        .map(|(_, n)| n)
        .sum();
    assert_eq!(port_coal + dropped_coal, 3, "supply_buf must be conserved");
}
