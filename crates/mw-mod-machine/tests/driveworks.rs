//! 锻造和热处理：从钢锭走到磨齿齿轮和调质轴，再比摆法的好坏。

use mw_machine::ItemIo;
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

const HOME: BlockPos = BlockPos::new(2, 1, 4);

/// 电缆接着 `tool`，`next` 是紧挨着它另一侧的设备。
fn shop(tool: &str, next: Option<&str>) -> Workshop {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(HOME.chunk(), Chunk::filled(AIR));
    world.drain_events();
    // 电缆和发电板跟设备同档。
    let tier = &tool[tool.len() - 1..];
    let (panel, cable) = (
        format!("base:solar_panel_t{tier}"),
        format!("base:cable_t{tier}"),
    );
    let mut blocks = vec![
        (BlockPos::new(0, 1, 4), panel.as_str()),
        (BlockPos::new(1, 1, 3), panel.as_str()),
        (BlockPos::new(1, 2, 4), panel.as_str()),
        (BlockPos::new(1, 1, 4), cable.as_str()),
        (HOME, tool),
    ];
    blocks.extend(next.map(|b| (BlockPos::new(2, 1, 5), b)));
    for (pos, name) in blocks {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    shop.factory.on_events(&world, &events);
    shop
}

fn put(shop: &mut Workshop, items: &[(&str, u32)], fluid: Option<&str>) {
    for &(key, n) in items {
        let item = shop.items().id(key).unwrap().0;
        shop.with_machine(HOME, |m| ItemIo::insert(m, item, n))
            .unwrap();
    }
    if let Some(fluid) = fluid {
        let id = shop.fluid_id(fluid).unwrap();
        shop.with_machine(HOME, |m| {
            m.tanks_in[0].write().unwrap().fill(id, 4000).unwrap();
        })
        .unwrap();
    }
}

fn count(shop: &mut Workshop, key: &str) -> u64 {
    let item = shop.items().id(key).unwrap().0;
    shop.read_machine(HOME, |m| u64::from(m.output.count(item)))
        .unwrap()
}

/// 在 `tool` 上做一批，返回产出的 `out` 数。
fn run(tool: &str, items: &[(&str, u32)], fluid: Option<&str>, ms: u64, out: &str) -> u64 {
    let mut shop = shop(tool, None);
    // 装配机这类要先选配方的设备点上做 `out` 的那条。
    if shop.must_pick_at(HOME) {
        let made = shop.items().id(out).unwrap().0;
        let wanted = shop
            .recipes_at(HOME)
            .into_iter()
            .find(|r| r.outputs.first().is_some_and(|&(i, _)| i == made));
        shop.set_recipe_choice(HOME, Some(wanted.unwrap().id))
            .unwrap();
    }
    put(&mut shop, items, fluid);
    shop.advance(ms).unwrap();
    count(&mut shop, out)
}

/// 设备、投料、淬火油或切削液、产物、件数。
type Step = (
    &'static str,
    &'static [(&'static str, u32)],
    Option<&'static str>,
    &'static str,
    u64,
);

#[test]
fn steel_becomes_forgings_shafts_and_ground_gears() {
    let oil = Some("quench_oil");
    let cool = Some("cutting_coolant");
    let steps: [Step; 6] = [
        (
            "base:forge_furnace_t3",
            &[("ingot_steel", 4)],
            None,
            "hot_billet",
            4,
        ),
        (
            "base:die_press_t3",
            &[("hot_billet", 16), ("forging_die", 1)],
            None,
            "forging_steel",
            16,
        ),
        (
            "base:heat_treat_t3",
            &[("forging_steel", 2)],
            oil,
            "shaft_tempered",
            2,
        ),
        (
            "base:lathe_t2",
            &[("forging_steel", 4)],
            None,
            "gear_blank",
            4,
        ),
        (
            "base:heat_treat_t3",
            &[("gear_blank", 4), ("coke", 2)],
            oil,
            "gear_carburized",
            4,
        ),
        (
            "base:grinder_g1",
            &[("gear_carburized", 4)],
            cool,
            "gear_ground",
            4,
        ),
    ];
    for (tool, items, fluid, out, n) in steps {
        assert_eq!(run(tool, items, fluid, 40_000, out), n, "{out}");
    }
}

/// 压一批要 8 秒。
fn forged(next: Option<&str>, ms: u64) -> u64 {
    let mut press = shop("base:die_press_t3", next);
    put(&mut press, &[("hot_billet", 16), ("forging_die", 1)], None);
    press.advance(ms).unwrap();
    count(&mut press, "forging_steel")
}

#[test]
fn a_press_beside_its_furnace_takes_the_billets_hot() {
    assert_eq!(forged(None, 9_000), 0);
    assert_eq!(forged(Some("base:forge_furnace_t3"), 9_000), 16);
}

/// 磨一批要 8 秒。
fn ground(next: &str, ms: u64) -> u64 {
    let mut grinder = shop("base:grinder_g1", Some(next));
    put(
        &mut grinder,
        &[("gear_carburized", 4)],
        Some("cutting_coolant"),
    );
    grinder.advance(ms).unwrap();
    count(&mut grinder, "gear_ground")
}

#[test]
fn a_grinder_beside_the_press_is_shaken() {
    assert_eq!(ground("base:heat_treat_t3", 9_000), 4);
    assert_eq!(ground("base:die_press_t3", 9_000), 0);
    assert_eq!(ground("base:die_press_t3", 13_000), 4);
}

/// 总装一台驱动件：减速箱、联轴器、制动器和电机。
#[test]
fn the_drive_line_assembles_a_fourth_tier_drive() {
    let parts: &[(&str, u32)] = &[
        ("drive_t3", 1),
        ("motor_constant", 1),
        ("gearbox_t4", 1),
        ("coupling_t4", 1),
        ("brake_t4", 1),
        ("lubricating_grease", 1),
    ];
    assert_eq!(run("base:assembler_t3", parts, None, 60_000, "drive_t4"), 1);
}
