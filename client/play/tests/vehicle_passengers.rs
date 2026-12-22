//! 载具无论带着什么都能开：在车上转不起来的方块原样跟着走，里面的东西一件不少。
#![cfg(feature = "factory")]
#[allow(dead_code)] // 场地工具只用到一部分。
mod cargo_yard;

use cargo_yard::{click, idle, Yard, CORE, FLOOR};
use glam::Vec3;
use mw_play::{Mode, Survival};
use mw_player::FrameInput;
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::path::PathBuf;

/// 占好几格、在车上转不起来的机器。
const BIG: &str = "base:assembler_t4";
const SPOT: [i32; 3] = [0, 1, -2];
const DIAL: [i32; 3] = [1, 1, -2];

fn yard(name: &str) -> (PathBuf, Yard) {
    let dir = std::env::temp_dir().join(format!("mw-riders-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let y = Yard::open(&dir, None, Vec3::new(0.5, FLOOR as f32 + 5.0, 16.5));
    (dir, y)
}

/// 五乘五的空甲板，四个轮子。
fn bare(y: &mut Yard) {
    y.build();
    for at in [cargo_yard::CHEST, cargo_yard::FIRE, cargo_yard::BENCH] {
        y.set(CORE.offset(at), "base:air");
    }
    y.run(&idle(), 2);
}

/// 停稳了再放回地面。
fn park(y: &mut Yard, key: mw_space_store::SpaceKey) -> BlockPos {
    for _ in 0..600 {
        if let Ok(core) = y.game.park_vehicle(key) {
            return core;
        }
        y.run(&idle(), 1);
    }
    panic!("停不下来：{:?}", y.game.park_vehicle(key));
}

fn creative(y: &mut Yard, frames: u32) {
    for _ in 0..frames {
        let mut s = Survival {
            inv: &mut y.inv,
            items: &y.items,
            mode: Mode::Creative,
        };
        y.game.frame_with(&idle(), 1.0 / 60.0, &mut s);
    }
}

#[test]
fn every_block_with_a_window_rides_along_and_comes_back() {
    let (dir, mut y) = yard("all");
    bare(&mut y);
    let blocks = y.game.registry();
    let ids = (0..blocks.len() as u32).map(BlockId);
    let kinds: Vec<_> = ids
        .filter_map(|id| {
            let def = blocks.def(id)?;
            let first = def.state.is_none_or(|s| s.first == id);
            let fill = matches!(blocks.body(id), Some(mw_world::Body::Fill(_)));
            let core = def.name.starts_with("base:vehicle_core");
            (def.usable && first && !fill && !core).then(|| (id, def.name.clone()))
        })
        .collect();
    let mut core = CORE;
    let mut rode = 0;
    for (id, name) in &kinds {
        let id = *id;
        y.game.set_block(core.offset(SPOT), id);
        y.run(&idle(), 2);
        if y.game.block(core.offset(SPOT)) != Some(id) {
            continue; // 单独放不住，或立刻换了样子。
        }
        // 上一种留在原地的，清场时可能洒了东西。
        let before = y.game.loose_items().count();
        let key = y.game.launch_vehicle(core);
        let key = key.unwrap_or_else(|e| panic!("{name}：{e}"));
        y.run(&idle(), 3);
        y.game.leave_vehicle();
        let [a, b, c] = SPOT;
        let aboard = y.game.space_block(key, BlockPos::new(a, b, c));
        if aboard == Some(id) {
            rode += 1;
        }
        y.run(&idle(), 2);
        let loose = y.game.loose_items().count();
        assert_eq!(loose, before, "{name}：没有掉出多余的东西");
        core = park(&mut y, key);
        y.run(&idle(), 2);
        if aboard == Some(id) {
            let back = y.game.block(core.offset(SPOT));
            let same = back.and_then(|b| y.game.registry().def(b)).map(|d| &d.name);
            // 信号件亮着还是灭着会自己变。
            let plain = |n: &String| {
                let n = n.trim_end_matches("_on");
                n.trim_end_matches("_busy").to_owned()
            };
            assert_eq!(same.map(plain), Some(plain(name)), "停车后还是它");
        } else {
            println!("留在原地：{name}");
        }
        assert!(y.game.vehicles().is_empty(), "{name}");
        // 整块场地清掉，换下一种。
        for h in 1..12 {
            for x in -10..=10 {
                for z in -8..=10 {
                    let at = core.offset([x, h, z]);
                    if y.game.block(at) != Some(mw_world::AIR) {
                        y.set(at, "base:air");
                    }
                }
            }
        }
        y.run(&idle(), 2);
        let feet = Vec3::new(0.5, FLOOR as f32 + 12.0, 16.5);
        y.game.player_mut().teleport(feet);
    }
    println!("跟着走的 {rode} 种");
    assert!(rode > 300, "{rode}");
    let _ = std::fs::remove_dir_all(dir);
}

/// 背包和地上一共多少。
fn mine(y: &Yard, item: mw_items::ItemId) -> u32 {
    y.inv.inv.count(item) + y.loose(item)
}

#[test]
fn an_idle_machine_parks_with_everything_it_held() {
    for made in [Mode::Creative, Mode::Survival] {
        let (dir, mut y) = yard("keep");
        bare(&mut y);
        y.set(CORE.offset(SPOT), BIG);
        y.run(&idle(), 3);
        if made == Mode::Creative {
            creative(&mut y, 2);
        }
        let coal = y.item("coal");
        let shop = y.game.industry().unwrap();
        let before = shop.with_machine(CORE.offset(SPOT), |m| {
            assert_eq!(m.input.insert(coal.0, 40), 40);
            m.set_recipe_choice(Some(7));
            m.capture()
        });
        let key = y.game.launch_vehicle(CORE).expect("不再拦住起步");
        match made {
            Mode::Creative => creative(&mut y, 60),
            Mode::Survival => drop(y.run(&idle(), 60)),
        }
        assert_eq!(mine(&y, coal), 0, "东西在车上替他收着");
        // 存两次：停放着的内容每次都要写进去。
        for _ in 0..2 {
            y.game.save().unwrap();
            let near = y.game.player().body.pos;
            let Yard { game, inv, .. } = y;
            drop(game);
            y = Yard::open(&dir, Some(inv), near);
            y.run(&idle(), 5);
        }
        assert_eq!(mine(&y, coal), 0);
        let core = park(&mut y, key);
        y.run(&idle(), 5);
        assert_eq!(mine(&y, coal), 0, "还在机器里，不用重新装");
        let shop = y.game.industry().unwrap();
        let after = shop.read_machine(core.offset(SPOT), |m| m.capture());
        assert_eq!(
            after.map(|s| (s.input, s.choice)),
            before.map(|s| (s.input, s.choice))
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn fluid_and_settings_last_through_a_ride_and_a_save() {
    let (dir, mut y) = yard("tank");
    bare(&mut y);
    y.set(CORE.offset(SPOT), "base:tank");
    y.set(CORE.offset(DIAL), "base:charge_priority_controller");
    y.run(&idle(), 3);
    let tank = y.game.tank_at(CORE.offset(SPOT)).unwrap();
    tank.write().unwrap().fill(1, 9_000).unwrap();
    let grid = &mut y.game.industry().unwrap().shop.factory;
    assert!(grid.set_controller(CORE.offset(DIAL), 3));
    let key = y.game.launch_vehicle(CORE).unwrap();
    y.run(&idle(), 30);
    y.game.save().unwrap();
    let near = y.game.player().body.pos;
    let Yard { game, inv, .. } = y;
    drop(game);
    let mut y = Yard::open(&dir, Some(inv), near);
    let core = park(&mut y, key);
    y.run(&idle(), 5);
    let tank = y.game.tank_at(core.offset(SPOT)).unwrap();
    assert_eq!(tank.read().unwrap().contents(), Some((1, 9_000)));
    let power = &y.game.industry().unwrap().shop.factory.power;
    assert_eq!(power.controller_setting(core.offset(DIAL)), 3);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn only_devices_that_forget_are_named_when_setting_off() {
    for (name, forgets) in [
        ("base:tank", false),
        ("base:door_steel", false),
        ("base:smelter_controller_t1", true),
        ("base:pipe_filter", true),
    ] {
        let (dir, mut y) = yard("note");
        bare(&mut y);
        y.set(CORE.offset(SPOT), name);
        y.run(&idle(), 2);
        y.game.launch_vehicle(CORE).unwrap();
        let said = y.run(&idle(), 1).notices.join("\n");
        let lost = mw_play::i18n::tr("play.vehicle.loses");
        let tail = lost.split("{names}").last().unwrap();
        assert_eq!(said.contains(tail), forgets, "{name}：{said}");
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_big_machine_dug_aboard_leaves_nothing_behind() {
    let (dir, mut y) = yard("big");
    bare(&mut y);
    y.set(CORE.offset(SPOT), BIG);
    y.run(&idle(), 3);
    let coal = y.item("coal");
    let shop = y.game.industry().unwrap();
    shop.with_machine(CORE.offset(SPOT), |m| m.input.insert(coal.0, 40));
    let key = y.game.launch_vehicle(CORE).unwrap();
    y.run(&idle(), 30);
    y.game.leave_vehicle();
    y.fly(false);
    y.run(&idle(), 60);
    y.dig(key, SPOT);
    y.run(&idle(), 5);
    assert_eq!(mine(&y, coal), 40);
    let blocks = y.game.registry();
    for (x, h, z) in
        (-6..=6).flat_map(|x| (1..8).flat_map(move |h| (-8..=4).map(move |z| (x, h, z))))
    {
        let b = y.game.space_block(key, BlockPos::new(x, h, z));
        assert!(b.is_none_or(|b| blocks.body(b).is_none()), "{x} {h} {z}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn blocks_can_be_placed_and_dug_from_the_seat_while_moving() {
    let (dir, mut y) = yard("seat");
    bare(&mut y);
    let planks = y.item("plank");
    y.inv.inv.set(0, Some(mw_items::ItemStack::new(planks, 5)));
    let key = y.game.launch_vehicle(CORE).unwrap();
    y.run(&idle(), 30);
    let mut go = idle();
    go.movement.forward = 1.0;
    y.run(&go, 20);
    let [x, h, z] = y.game.vehicle_pose(key).unwrap().velocity;
    assert!(x.abs() + h.abs() + z.abs() > 0.5, "在开");
    assert_eq!(y.game.driving(), Some(key));
    y.aim(key, [0, 0, -2]);
    let place = FrameInput {
        movement: go.movement,
        ..click()
    };
    y.run(&place, 1);
    // 从座位上斜着看下去，先碰到近的那一格甲板。
    let spot = BlockPos::new(0, 1, -1);
    assert_eq!(
        y.game.space_block(key, spot),
        y.game.registry().lookup("base:planks"),
        "坐着、开着也能放"
    );
    assert_eq!(y.inv.inv.count(planks), 4);
    let mut dig = FrameInput {
        attack_held: true,
        movement: go.movement,
        ..idle()
    };
    for _ in 0..600 {
        y.aim(key, [0, 1, -1]);
        y.run(&dig, 1);
        if y.game.space_block(key, spot) == Some(mw_world::AIR) {
            dig.attack_held = false;
            break;
        }
    }
    assert!(!dig.attack_held, "坐着也能挖");
    assert_eq!(y.game.driving(), Some(key), "还在开");
    let _ = std::fs::remove_dir_all(dir);
}
