//! 通用工艺结构宿主（#6051）接口与确定性测试：
//! 耗材扣料停工与补回恢复、管道接物品/流体口位、步长无关确定性。

mod process_site_kit;

use mw_logistics::client::Shared;
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;
use mw_machine::MachineView;
use mw_mod_machine::{ProcessKind, ProcessSite, ProcessSpec, ProcessStall, Workshop};
use mw_mod_structure::{
    process_sample_blueprint_json, StructureSite, PROCESS_SAMPLE_CTRL, PROCESS_SAMPLE_ID,
};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};
use process_site_kit::{registry, Rig, CTRL};

fn chest_count(c: &Shared<Chest>, item: u32) -> u32 {
    c.read()
        .unwrap()
        .slots()
        .iter()
        .flatten()
        .filter(|s| s.item == item)
        .map(|s| s.count)
        .sum()
}

fn give_chest(rig: &mut Rig, pos: BlockPos, item: u32, count: u32) {
    let chest = rig.containers.chest_at(&rig.world, pos).expect("chest");
    ItemStore::give(&mut *chest.write().unwrap(), Stack { item, count });
}

fn fill_tank(rig: &mut Rig, pos: BlockPos, fluid: u32, ml: u32) {
    let tank = rig
        .containers
        .tanks()
        .tank_at(&rig.world, pos)
        .expect("tank");
    assert_eq!(tank.write().unwrap().fill(fluid, ml).unwrap(), ml);
}

#[test]
fn supply_consumption_blocks_when_empty_and_resumes_when_refilled() {
    let reg = registry();
    let (items, recipes) = mw_content::plant_items_with(r#"{"items":[]}"#).unwrap();
    let mut shop = Workshop::with_catalog(&reg, items, &recipes).unwrap();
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
    let mut site = ProcessSite::install(&mut shop, &reg, &[SUPPLY_SPEC]);
    let bp_json = process_sample_blueprint_json();
    let mut structs = StructureSite::new(&reg, &[bp_json.as_str()]).unwrap();
    let mut world = World::new();
    for cx in -1..=2 {
        for cz in -1..=2 {
            world.insert_chunk(ChunkPos::new(cx, 0, cz), Chunk::filled(AIR));
        }
    }
    let set = |w: &mut World, p: BlockPos, n: &str| w.set_block(p, reg.lookup(n).unwrap());
    set(&mut world, CTRL, PROCESS_SAMPLE_CTRL);
    set(&mut world, CTRL.offset([0, -1, 0]), "base:shell_t1");
    set(&mut world, CTRL.offset([0, 0, -1]), "base:port_item_in");
    set(&mut world, CTRL.offset([0, 0, 1]), "base:port_energy_t1");
    set(&mut world, CTRL.offset([0, 0, 2]), "base:cable_t1");
    set(&mut world, CTRL.offset([0, 0, 3]), "base:generator");
    set(&mut world, CTRL.offset([-1, 0, 0]), "base:port_supply");
    for k in 1..=3 {
        set(&mut world, CTRL.offset([k, 0, 0]), "base:shell_t1");
    }
    set(&mut world, CTRL.offset([4, 0, 0]), "base:port_item_out");
    let events = world.drain_events();
    structs.apply(&world, &events);
    shop.factory.on_events(&world, &events);
    site.apply(
        &mut shop.factory,
        &world,
        &events,
        |p| structs.formed_info(p),
        |p| structs.formed_ports(p, &world),
        |p| structs.report(p).cloned(),
    );
    let coal = shop.items().id("coal").unwrap().0;
    let ingot = shop.items().id("iron_ingot").unwrap().0;
    let gear = shop.items().id("gear").unwrap().0;
    let gear_recipe = shop
        .recipes_at(CTRL)
        .into_iter()
        .find(|r| r.outputs == [(gear, 1)])
        .expect("press gear recipe")
        .id;
    shop.with_machine(CTRL, |m| m.set_recipe_choice(Some(gear_recipe)));
    mw_mod_power::site::insert_fuel(&mut shop.factory, CTRL.offset([0, 0, 3]), coal, 10);
    shop.with_machine(CTRL.offset([0, 0, -1]), |m| m.input.insert(ingot, 2));

    // 无耗材 -> 停工且不开批次。
    shop.advance(1_000).unwrap();
    assert_eq!(
        site.view_at(CTRL).unwrap().stall,
        ProcessStall::MissingSupply
    );
    assert_eq!(shop.read_machine(CTRL, |m| m.batches().len()), Some(0));

    // 补 1 个煤到耗材口 -> 开工并完成，耗材缓冲归零。
    shop.with_machine(CTRL.offset([-1, 0, 0]), |m| m.input.insert(coal, 1));
    shop.advance(3_000).unwrap();
    assert_eq!(
        shop.read_machine(CTRL.offset([4, 0, 0]), |m| m.output.count(gear)),
        Some(1)
    );
    assert_eq!(site.view_at(CTRL).unwrap().supply_buf, 0);
}

#[test]
fn pipes_connect_to_item_and_fluid_ports() {
    let mut rig = Rig::new();
    rig.build_sample(3, true);
    rig.pick_gear();
    let ingot = rig.item_id("iron_ingot");
    let gear = rig.item_id("gear");
    let coal = rig.item_id("coal");
    let water = rig.state.industry.shop.fluid_id("water").unwrap();
    let p_in = CTRL.offset([0, 0, -1]);
    let p_out = CTRL.offset([4, 0, 0]);
    let p_sup = CTRL.offset([-1, 0, 0]);
    let p_fi0 = CTRL.offset([0, 1, 0]);
    let p_fi1 = CTRL.offset([-1, 1, 0]);
    let p_fo0 = CTRL.offset([-1, -1, 0]);
    // 物品入口：箱子 -> 传送管 -> 物品入口；耗材口同理（避开 p_fi1）。
    rig.set(p_in.offset([0, 0, -2]), "base:chest");
    rig.set(p_in.offset([0, 0, -1]), "base:pipe_t0");
    rig.set(p_sup.offset([-2, 0, 0]), "base:chest");
    rig.set(p_sup.offset([-1, 0, 0]), "base:pipe_t0");
    rig.set(p_out.offset([1, 0, 0]), "base:pipe_t0");
    rig.set(p_out.offset([2, 0, 0]), "base:pipe_t0");
    rig.set(p_out.offset([3, 0, 0]), "base:chest");
    // 两路流体入口与一路流体出口分别接独立储罐与流体管。
    rig.set(p_fi0.offset([0, 1, 0]), "base:fluid_pipe_t0");
    rig.set(p_fi0.offset([0, 2, 0]), "base:tank");
    rig.set(p_fi1.offset([-1, 0, 0]), "base:fluid_pipe_t0");
    rig.set(p_fi1.offset([-2, 0, 0]), "base:tank");
    rig.set(p_fo0.offset([-1, 0, 0]), "base:fluid_pipe_t0");
    rig.set(p_fo0.offset([-2, 0, 0]), "base:tank");
    rig.flush();
    assert!(rig.state.conduits.set_arrow(
        &rig.world,
        p_out.offset([2, 0, 0]),
        p_out.offset([3, 0, 0])
    ));
    assert!(rig.state.conduits.set_arrow(
        &rig.world,
        p_fo0.offset([-1, 0, 0]),
        p_fo0.offset([-2, 0, 0])
    ));
    rig.flush();

    give_chest(&mut rig, p_in.offset([0, 0, -2]), ingot, 2);
    give_chest(&mut rig, p_sup.offset([-2, 0, 0]), coal, 1);
    fill_tank(&mut rig, p_fi0.offset([0, 2, 0]), water, 400);
    fill_tank(&mut rig, p_fi1.offset([-2, 0, 0]), water, 300);
    rig.state
        .industry
        .with_machine(CTRL, |m| {
            m.tanks_out[0].write().unwrap().fill(water, 250).unwrap();
        })
        .unwrap();
    for _ in 0..10 {
        rig.state.advance(1_000).unwrap();
    }
    let out_chest = rig
        .containers
        .chest_at(&rig.world, p_out.offset([3, 0, 0]))
        .expect("out chest");
    assert_eq!(chest_count(&out_chest, gear), 1);
    assert!(
        rig.state
            .industry
            .read_machine(p_sup, |m| m.input.count(coal))
            .unwrap()
            >= 1,
        "supply port receives coal via pipe"
    );
    let (t0, t1) = rig
        .state
        .industry
        .read_machine(CTRL, |m| {
            (
                m.tanks_in[0].read().unwrap().amount(),
                m.tanks_in[1].read().unwrap().amount(),
            )
        })
        .unwrap();
    assert_eq!(
        (t0, t1),
        (400, 300),
        "numbered fluid pipes deliver independently"
    );
    let fo_tank = rig
        .containers
        .tanks()
        .tank_at(&rig.world, p_fo0.offset([-2, 0, 0]))
        .expect("fluid out tank");
    assert_eq!(
        fo_tank.read().unwrap().amount(),
        250,
        "fluid_out pipe drains to external tank"
    );
}

#[test]
fn process_step_size_is_deterministic() {
    let run = |step: u64, count: usize| {
        let mut rig = Rig::new();
        rig.build_sample(3, true);
        let ingot = rig.item_id("iron_ingot");
        let water = rig.state.industry.shop.fluid_id("water").unwrap();
        rig.state
            .industry
            .with_machine(CTRL.offset([0, 0, -1]), |m| m.input.insert(ingot, 4))
            .unwrap();
        rig.state
            .industry
            .with_machine(CTRL.offset([-1, 1, 0]), |m| {
                m.tanks_in[0].write().unwrap().fill(water, 600).unwrap();
            })
            .unwrap();
        for _ in 0..count {
            rig.state.advance(step).unwrap();
        }
        rig.state
            .industry
            .read_machine(CTRL, |m| {
                let b = m.batches();
                let prog = b.first().map(|x| x.progress_ms);
                (
                    b.len(),
                    prog,
                    m.input.items(),
                    m.output.items(),
                    m.tanks_in[1].read().unwrap().amount(),
                    m.energy_used(),
                )
            })
            .unwrap()
    };
    let one = run(2_500, 1);
    let mid = run(100, 25);
    let fine = run(10, 250);
    assert_eq!(one, mid);
    assert_eq!(mid, fine);
}
