//! 库网和传动的场景：左手边是库网（外接口、盘、无线接入点），正前方是一条传送带产线，
//! 右手边是采石机。都已经接好，进场就在动。

use crate::hosted::{at, fill, settle};
use anyhow::Result;
use mw_network::authority::Scene;

fn stock(scene: &mut Scene<'_>, x: i32, y: i32, z: i32, goods: &[&str]) -> Result<()> {
    for (slot, key) in goods.iter().enumerate() {
        scene.fill(at(x, y, z), slot, key, 64)?;
    }
    Ok(())
}

/// 终端、驱动器、外接口和箱子、无线接入点，一排接在一条线缆上。
fn network(scene: &mut Scene<'_>) -> Result<()> {
    for x in -7..=-3 {
        scene.put(at(x, 1, -7), "vault_line_light")?;
    }
    scene.put(at(-3, 1, -6), "vault_term_craft")?;
    scene.put(at(-4, 1, -6), "vault_rack")?;
    scene.put(at(-5, 1, -6), "vault_port_ext")?;
    scene.put(at(-5, 1, -5), "chest")?;
    scene.put(at(-7, 1, -6), "vault_wireless_point")?;
    // 线缆背面：库存信号口经信号线点灯。
    scene.put(at(-4, 1, -8), "vault_port_signal")?;
    scene.put(at(-4, 1, -9), "signal_wire")?;
    scene.put(at(-4, 1, -10), "signal_lamp")?;
    settle(scene, 10)?;
    scene.disk(at(-4, 1, -6), 0, "vault_disk_1")?;
    scene.port(at(-4, 1, -8), "base:vault_port_signal", "cobble")?;
    // 盘里先存一些：标题栏看得到磁盘占用，从盘架里拔出盘，这部分就从终端里消失。
    let term = at(-3, 1, -6);
    for (key, n) in [("plank", 256), ("dirt", 128), ("iron_ingot", 40)] {
        scene.vault_put(term, key, n)?;
    }
    stock(scene, -5, 1, -5, &["cobble", "torch"])
}

/// 箱子、机械臂、三格传送带、机械臂、箱子，风车挨着传送带带动。
fn belt(scene: &mut Scene<'_>) -> Result<()> {
    let line = [
        "chest",
        "robot_arm:west",
        "conveyor:west",
        "conveyor:west",
        "conveyor:west",
        "robot_arm:west",
        "chest",
    ];
    for (x, name) in (-1..).zip(line) {
        scene.put(at(x, 1, -9), name)?;
    }
    scene.put(at(2, 1, -10), "wind_hub")?;
    settle(scene, 10)?;
    stock(
        scene,
        -1,
        1,
        -9,
        &["plank", "copper_ingot", "iron_ingot", "cobble"],
    )
}

/// 采石机往西边的箱子里放货，风车挨着它。
fn quarry(scene: &mut Scene<'_>) -> Result<()> {
    scene.put(at(8, 1, -6), "quarry:east")?;
    scene.put(at(7, 1, -6), "chest")?;
    scene.put(at(8, 1, -7), "wind_hub")?;
    settle(scene, 10)?;
    Ok(())
}

pub(crate) fn storage(scene: &mut Scene<'_>) -> Result<()> {
    // 铺一层石板当地面，草不挡视线；采石机往下挖的也是它。
    fill(scene, -10..=12, 0..=0, -12..=1, "stone")?;
    network(scene)?;
    belt(scene)?;
    quarry(scene)
}
