//! 联机载具在离原点两百万格处：出发、开、存档重开、停回地上，都和近处一样。
//!
//! 更远处玩家自己的位置还装不下（毫米坐标是 32 位），等坐标换宽以后再往外测。

use anyhow::{anyhow, Context, Result};
use mw_coord::coord;
use mw_network::identity::Identity;
use std::sync::atomic::Ordering;

mod garage;
#[allow(dead_code)]
mod support;
use garage::{car, make_save_with, planks_on_disk, Me, CORE, EAST, FLOOR};
use support::death::crash;

/// 往东多少个区块。
const FAR: i32 = 125_000;

#[tokio::test]
async fn a_car_two_million_blocks_out_drives_and_survives_a_crash() -> Result<()> {
    EAST.store(FAR, Ordering::Relaxed);
    let east = FAR * 16;
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let spawn = [i64::from(east) + 12, i64::from(FLOOR), 9];
    make_save_with(&dir, spawn, &[], None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let planks = car().values().filter(|n| **n == "base:planks").count();

    let mut me = Me::join(&dir, &id, 1).await?;
    me.send(0, 0, [coord(east) + CORE[0], CORE[1], CORE[2]])
        .await?;
    let first = me.look(None).await?;
    let car = first.vehicles.first().context("没出发")?.clone();
    assert_eq!(first.driving, Some(car.key));

    let at = me.drive(&car, 1.0, 60).await?;
    let gone = me.look(None).await?.vehicles[0].pose.at;
    let side = gone[0] - car.pose.at[0];
    assert!(gone[2] < car.pose.at[2] - 6.0, "没开起来：{gone:?}");
    assert!(side.abs() < 0.2, "直着开却偏了 {side} 格");
    assert_eq!(at.aboard.map(|a| a.space), Some(car.key));

    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 100).await?;
    me.ticks(2)?;
    let frame = me.look(None).await?;
    let [car] = &frame.vehicles[..] else {
        return Err(anyhow!("车没回来：{}", frame.vehicles.len()));
    };
    me.ticks(40)?;
    me.send(3, car.key, [0; 3]).await?;
    assert!(me.look(None).await?.vehicles.is_empty());
    me.up.auth.save_at_boundary(&dir)?;
    assert_eq!(planks_on_disk(&dir)?, planks);
    me.up.handle.abort();
    Ok(())
}
