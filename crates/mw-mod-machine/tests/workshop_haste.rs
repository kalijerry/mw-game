//! 按区域加速：只缩短加速期间开工的批次，撤掉以后回到原工时，推进步长不影响结果。
use mw_machine::{register_machine_blocks, ItemIo, Machine, MachineState};
use mw_mod_machine::{HasteZone, Workshop};
use mw_world::{BlockPos, BlockRegistry, Chunk, Coord, Registry, World, AIR};

const CRUSHER: BlockPos = BlockPos::new(3, 1, 1);

fn zone(center: Coord) -> HasteZone {
    HasteZone {
        center: BlockPos::new(center, 1, 1),
        radius: 4,
        pct: 10,
    }
}

/// 发电机、电缆、粉碎机排成一行，带 1 块煤和 6 份铜矿。
fn factory() -> Workshop {
    let mut blocks = Registry::new();
    register_machine_blocks(&mut blocks).unwrap();
    let mut shop = Workshop::new(&blocks).unwrap();
    let mut world = World::new();
    world.insert_chunk(CRUSHER.chunk(), Chunk::filled(AIR));
    world.drain_events();
    let generator = BlockPos::new(1, 1, 1);
    for (p, name) in [
        (generator, "base:generator"),
        (BlockPos::new(2, 1, 1), "base:cable"),
        (CRUSHER, "base:crusher"),
    ] {
        world.set_block(p, blocks.lookup(name).unwrap());
    }
    let events = world.drain_events();
    shop.factory.on_events(&world, &events);
    let coal = shop.items().id("coal").unwrap().0;
    let f = &mut shop.factory;
    f.power.insert_fuel(f.plant.grid_mut(), generator, coal, 1);
    let ore = shop.items().id("copper_ore").unwrap().0;
    shop.with_machine(CRUSHER, |m| m.insert(ore, 6));
    shop
}

fn state(shop: &Workshop) -> MachineState {
    shop.read_machine(CRUSHER, Machine::capture).unwrap()
}

fn duration(shop: &Workshop) -> u64 {
    state(shop).batches[0].mode.duration_ms
}

#[test]
fn only_batches_started_inside_the_zone_are_shorter() {
    let mut shop = factory();
    shop.advance(50).unwrap();
    let base = duration(&shop);
    let mut shop = factory();
    shop.set_haste(&[zone(100)]);
    shop.advance(50).unwrap();
    assert_eq!(duration(&shop), base, "范围外不加速");
    shop.set_haste(&[zone(5)]);
    assert_eq!(duration(&shop), base, "在制批次不改");
    shop.advance(base).unwrap();
    let fast = (base * 100).div_ceil(110);
    assert_eq!(duration(&shop), fast);
    shop.set_haste(&[]);
    shop.advance(fast).unwrap();
    assert_eq!(duration(&shop), base);
}

#[test]
fn step_size_does_not_change_the_hastened_result() {
    let run = |step: u64| {
        let mut shop = factory();
        shop.set_haste(&[zone(5)]);
        let mut left = 3_000;
        while left > 0 {
            let ms = step.min(left);
            shop.advance(ms).unwrap();
            left -= ms;
        }
        state(&shop)
    };
    assert_eq!(run(3_000), run(17));
}
