//! 还留在旧宿主上的两项：调节器设置随车保留（服务端没有读出设置的查询），坐着开车时用客户端输入挖放。
//! 整机、车上挖掉与出发点名见 `network/tests/live_vehicle_riders.rs`。
#![cfg(feature = "factory")]
#[allow(dead_code)] // 场地工具只用到一部分。
mod cargo_yard;

use cargo_yard::{bare, click, idle, park, Yard, CORE, FLOOR};
use glam::Vec3;
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry};
use std::path::PathBuf;

const SPOT: [i32; 3] = [0, 1, -2];
const DIAL: [i32; 3] = [1, 1, -2];

fn yard(name: &str) -> (PathBuf, Yard) {
    let dir = std::env::temp_dir().join(format!("mw-riders-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let y = Yard::open(&dir, None, Vec3::new(0.5, FLOOR as f32 + 5.0, 16.5));
    (dir, y)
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
    let mut y = Yard::open(&dir, Some(inv), near.as_vec3());
    let core = park(&mut y, key);
    y.run(&idle(), 5);
    let tank = y.game.tank_at(core.offset(SPOT)).unwrap();
    assert_eq!(tank.read().unwrap().contents(), Some((1, 9_000)));
    let power = &y.game.industry().unwrap().shop.factory.power;
    assert_eq!(power.controller_setting(core.offset(DIAL)), 3);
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
