//! 联机时车上的掉落物：漏出车底落到地面上；停回地上时一件不丢地迁出。

use anyhow::{Context, Result};
use mw_coord::{coord, Coord};
use mw_network::identity::Identity;
use mw_world::BlockPos;

mod garage;
#[allow(dead_code)]
mod support;
use garage::{blocks, held, loose, make_save, make_save_with, Me, CORE, FLOOR};

#[tokio::test]
async fn a_drop_on_the_deck_falls_through_a_new_hole_to_the_ground() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let (mut me, blocks) = (Me::join(&dir, &id, 1).await?, blocks()?);
    me.send(0, 0, CORE).await?;
    let car = me.look(None).await?.vehicles[0].clone();
    let core = car.core.context("core")?;
    let beside = |d: [Coord; 3]| [0, 1, 2].map(|i| core[i] + d[i]);
    me.drive(&car, 0.0, 2).await?;

    // 挖下发动机：掉在它下面的甲板上，归这辆车。
    me.edit(car.key, beside([0, 0, -2]), 0, None).await?;
    me.ticks(40)?;
    let aboard = loose(&mut me, &blocks).await?;
    assert!(
        matches!(aboard[..], [ref d] if d.space_id == Some(car.key)),
        "{aboard:?}"
    );
    let engine = aboard[0].id;

    // 再挖掉掉落物水平足迹覆盖的甲板木板（弹出带初速可能压在接缝上）：掉落物从洞里漏出去，落在真实地面上。
    let [lx, _, lz] = aboard[0].local_pos_mm;
    let mut holes = std::collections::BTreeSet::new();
    for x in [(lx - 150).div_euclid(1_000), (lx + 150).div_euclid(1_000)] {
        for z in [(lz - 150).div_euclid(1_000), (lz + 150).div_euclid(1_000)] {
            holes.insert([x, coord(-1), z]);
        }
    }
    if holes.is_empty() {
        holes.insert([coord(0), coord(-1), coord(-2)]);
    }
    for cell in holes {
        me.edit(car.key, beside(cell), 0, None).await?;
    }
    me.ticks(90)?;
    let fell = loose(&mut me, &blocks).await?;
    let d = fell.iter().find(|d| d.id == engine).context("掉落物没了")?;
    assert_eq!((d.space_id, d.count), (None, 1), "{d:?}");
    let ground = i64::from(FLOOR) * 1_000 + 1_125;
    assert!((d.pos_mm[1] - ground).abs() < 250, "{d:?}");
    me.up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn parking_moves_every_drop_off_the_car_without_loss() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let plank = BlockPos::new(CORE[0] + coord(1), CORE[1], CORE[2] - coord(2));
    let spawn = [12, i64::from(FLOOR), 9];
    make_save_with(&dir, spawn, &[(plank, "base:planks")], None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let (mut me, blocks) = (Me::join(&dir, &id, 1).await?, blocks()?);
    me.send(0, 0, CORE).await?;
    let car = me.look(None).await?.vehicles[0].clone();
    let core = car.core.context("core")?;
    let beside = |d: [Coord; 3]| [0, 1, 2].map(|i| core[i] + d[i]);
    me.drive(&car, 0.0, 2).await?;
    me.edit(car.key, beside([0, 0, -2]), 0, None).await?;
    me.edit(car.key, beside([1, 0, -2]), 0, None).await?;
    me.ticks(40)?;
    let before = loose(&mut me, &blocks).await?;
    assert_eq!(before.len(), 2, "{before:?}");
    assert!(before.iter().all(|d| d.space_id == Some(car.key)));

    me.send(3, car.key, [0; 3]).await?;
    assert!(me.look(None).await?.vehicles.is_empty());
    let after = loose(&mut me, &blocks).await?;
    assert!(after.iter().all(|d| d.space_id.is_none()), "{after:?}");
    let carried = held(&me, "plank").await? + held(&me, "vehicle_engine").await?;
    assert_eq!(after.iter().map(|d| d.count).sum::<u32>() + carried, 2);
    me.up.handle.abort();
    Ok(())
}
