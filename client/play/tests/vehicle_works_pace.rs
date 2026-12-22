//! 量耗时：很多辆载具各带一屋子机器，同时开着。
#![cfg(feature = "factory")]
#[allow(dead_code)] // 场地工具只用到一部分。
mod cargo_yard;

use cargo_yard::{idle, Yard, FLOOR};
use glam::Vec3;
use mw_world::BlockPos;

/// 量耗时用：30 辆车，每辆 20 台粉碎机、一台发电机和电线。`--release -- --ignored --nocapture`。
#[test]
#[ignore = "只在量耗时的时候跑"]
fn thirty_workshops_on_wheels() {
    let dir = std::env::temp_dir().join(format!("mw-works-pace-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut y = Yard::open(&dir, None, Vec3::new(0.5, FLOOR as f32 + 9.0, 20.5));
    for x in -22..22 {
        for z in -22..22 {
            y.set(BlockPos::new(x, FLOOR, z), "base:stone");
        }
    }
    let cores: Vec<BlockPos> = (0..30)
        .map(|i| BlockPos::new(-19 + i % 6 * 7, FLOOR + 2, -14 + i / 6 * 7))
        .collect();
    for core in &cores {
        for x in -2i32..=2 {
            for z in -2i32..=2 {
                y.set(core.offset([x, 0, z]), "base:planks");
                let kind = match (x, z) {
                    (0, 0) => "base:generator",
                    (0, _) => "base:cable_t1",
                    _ => "base:crusher",
                };
                y.set(core.offset([x, 1, z]), kind);
                if (x.abs(), z.abs()) == (2, 2) {
                    y.set(core.offset([x, -1, z]), "base:vehicle_wheel");
                }
            }
        }
        y.set(*core, "base:vehicle_core");
    }
    y.run(&idle(), 5);
    let coal = y.item("coal");
    for core in &cores {
        let shop = y.game.industry().unwrap();
        shop.add_fuel(core.offset([0, 1, 0]), "coal", 60);
        for (x, z) in (-2..=2).flat_map(|x| (-2..=2).map(move |z| (x, z))) {
            if x != 0 {
                let put = shop.with_machine(core.offset([x, 1, z]), |m| m.input.insert(coal.0, 60));
                assert_eq!(put, Some(60));
            }
        }
    }
    let pace = |y: &mut Yard| {
        y.run(&idle(), 120);
        let from = std::time::Instant::now();
        y.run(&idle(), 300);
        from.elapsed().as_secs_f64() * 1000.0 / 300.0
    };
    println!("停在地上，每帧 {:.2} 毫秒", pace(&mut y));
    let mut worst = 0.0f64;
    let from = std::time::Instant::now();
    let mut keys = Vec::new();
    for core in &cores {
        let from = std::time::Instant::now();
        keys.push(y.game.launch_vehicle(*core).unwrap());
        y.run(&idle(), 1);
        y.game.leave_vehicle();
        worst = worst.max(from.elapsed().as_secs_f64() * 1000.0);
    }
    println!(
        "出发 30 辆共 {:.0} 毫秒，最慢一辆 {worst:.1} 毫秒",
        from.elapsed().as_secs_f64() * 1000.0
    );
    println!("全部在车上，每帧 {:.2} 毫秒", pace(&mut y));
    assert_eq!(y.game.vehicles().len(), 30);
    drop(y);
    let _ = std::fs::remove_dir_all(dir);
}
