//! 载具的流体对接口：停在站台边一头加液、一头抽液，总量不变；别种液体不混，读档以后接着送。
#![cfg(feature = "factory")]
#[allow(dead_code)] // 场地工具只用到一部分。
mod cargo_yard;

use cargo_yard::{bare, idle, Yard, CORE, FLOOR};
use glam::Vec3;
use mw_space_store::SpaceKey;
use mw_world::{coord, BlockPos};
use std::path::PathBuf;

/// 车上：储罐经流体管送进供液口；受液口在旁边一格。
const STORE: [i32; 3] = [-2, 1, 0];
const OUT: [i32; 3] = [2, 1, 0];
const IN: [i32; 3] = [2, 1, 1];
/// 站台离车身一格，受液口后面一根管子接到储罐。
const SHED_IN: [i32; 3] = [4, 1, 0];
const SHED_PIPE: [i32; 3] = [5, 1, 0];
const SHED: [i32; 3] = [6, 1, 0];
const SHED_OUT: [i32; 3] = [4, 1, 1];

fn yard(name: &str) -> (PathBuf, Yard) {
    let dir = std::env::temp_dir().join(format!("mw-pour-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut y = Yard::open(&dir, None, Vec3::new(0.5, FLOOR as f32 + 5.0, 16.5));
    bare(&mut y);
    y.set(CORE.offset(STORE), "base:tank");
    for x in -1..=1 {
        y.set(CORE.offset([x, 1, 0]), "base:fluid_pipe_t0");
    }
    y.set(CORE.offset(OUT), "base:dock_fluid_out:east");
    y.set(CORE.offset(IN), "base:dock_fluid_in:east");
    y.set(CORE.offset(SHED), "base:tank");
    y.set(CORE.offset(SHED_PIPE), "base:fluid_pipe_t0");
    y.set(CORE.offset(SHED_IN), "base:dock_fluid_in:west");
    y.set(CORE.offset(SHED_OUT), "base:dock_fluid_out:west");
    y.run(&idle(), 2);
    (dir, y)
}

fn fill(y: &mut Yard, at: BlockPos, fluid: u32, ml: u32) {
    let tank = y.game.tank_at(at).expect("储罐");
    let filled = tank.write().unwrap().fill(fluid, ml);
    assert_eq!(filled, Ok(ml));
}

fn held(y: &mut Yard, at: BlockPos) -> u32 {
    let tank = y.game.tank_at(at).expect("储罐");
    let n = tank.read().unwrap().amount();
    n
}

fn pouch(key: SpaceKey, d: [i32; 3]) -> BlockPos {
    mw_fleet::pocket(key, BlockPos::new(coord(d[0]), coord(d[1]), coord(d[2])))
}

#[test]
fn a_parked_tanker_fills_and_drains_at_the_station() {
    let (dir, mut y) = yard("station");
    fill(&mut y, CORE.offset(STORE), 1, 9_000);
    fill(&mut y, CORE.offset(SHED_OUT), 2, 15_000);
    y.run(&idle(), 60);
    let left = held(&mut y, CORE.offset(SHED_OUT));
    assert_eq!(left, 15_000, "还是普通方块时不对接");

    let key = y.game.launch_vehicle(CORE).expect("出发");
    y.run(&idle(), 60 * 2);
    let gauge = y.game.vehicle_dash().expect("坐着").gauge;
    assert!(gauge.fills && gauge.drains && !gauge.loads, "{gauge:?}");
    y.game.leave_vehicle();
    y.run(&idle(), 60 * 4);
    assert_eq!(held(&mut y, pouch(key, IN)), 15_000, "没有加上车");
    assert_eq!(held(&mut y, CORE.offset(SHED_OUT)), 0);
    y.run(&idle(), 60 * 30);
    assert_eq!(held(&mut y, CORE.offset(SHED)), 9_000, "没有抽进站台的罐");
    assert_eq!(held(&mut y, pouch(key, STORE)), 0);

    // 车上的受液口还装着二号液体，站台换成一号就不送，两边都不动。
    fill(&mut y, CORE.offset(SHED_OUT), 1, 5_000);
    y.run(&idle(), 60);
    assert_eq!(held(&mut y, CORE.offset(SHED_OUT)), 5_000);
    assert_eq!(held(&mut y, pouch(key, IN)), 15_000);

    // 站台的口拆了就不再抽，车上的留着；装回去接着抽。
    y.set(CORE.offset(SHED_IN), "base:air");
    y.run(&idle(), 2);
    fill(&mut y, pouch(key, OUT), 1, 6_000);
    y.run(&idle(), 60);
    assert_eq!(held(&mut y, pouch(key, OUT)), 6_000);
    y.set(CORE.offset(SHED_IN), "base:dock_fluid_in:west");
    y.run(&idle(), 60 * 20);
    assert_eq!(held(&mut y, pouch(key, OUT)), 0);
    // 站台的罐一共十二升，多出来的停在口和管子里。
    let shed = held(&mut y, CORE.offset(SHED)) + held(&mut y, CORE.offset(SHED_IN));
    assert!((14_000..=15_000).contains(&shed), "{shed}");
    drop(y);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn pouring_goes_on_after_a_reload() {
    let (dir, mut y) = yard("reload");
    let key = y.game.launch_vehicle(CORE).expect("出发");
    y.game.leave_vehicle();
    y.run(&idle(), 60 * 2);
    fill(&mut y, CORE.offset(SHED_OUT), 1, 16_000);
    y.run(&idle(), 30);
    let (left, got) = (
        held(&mut y, CORE.offset(SHED_OUT)),
        held(&mut y, pouch(key, IN)),
    );
    assert!(left > 0 && got > 0, "正送到一半：{left} {got}");
    y.game.save().unwrap();
    let near = y.game.player().body.pos;
    let Yard { game, inv, .. } = y;
    drop(game);
    let mut y = Yard::open(&dir, Some(inv), near.as_vec3());
    y.run(&idle(), 60 * 3);
    assert_eq!(held(&mut y, pouch(key, IN)), 16_000);
    assert_eq!(held(&mut y, CORE.offset(SHED_OUT)), 0);
    drop(y);
    let _ = std::fs::remove_dir_all(dir);
}
