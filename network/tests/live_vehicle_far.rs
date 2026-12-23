//! 联机载具在很远的地方：出发、开、存档重开、停回地上，都和近处一样。
//!
//! 坐标是 32 位时毫米位置只到两百多万格，64 位时一直测到将近一千亿格。

use anyhow::{anyhow, Context, Result};
use mw_coord::{Coord, WIDE};
use mw_network::identity::Identity;
use std::sync::atomic::Ordering;

mod garage;
#[allow(dead_code)]
mod support;
use garage::{car, make_save_with, planks_on_disk, Me, CORE, EAST, FLOOR};
use support::death::crash;

/// 往东多少个区块。
const FAR: i64 = if WIDE { 6_243_750_000 } else { 125_000 };

#[tokio::test]
async fn a_car_at_either_edge_of_the_world_drives_and_survives_a_crash() -> Result<()> {
    // 场地的位置是全进程共用的，两头要一前一后地测。
    for side in [FAR, -FAR] {
        trip(side)
            .await
            .with_context(|| format!("往东 {side} 个区块"))?;
    }
    Ok(())
}

async fn trip(far: i64) -> Result<()> {
    EAST.store(far, Ordering::Relaxed);
    let east = far * 16;
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let spawn = [east + 12, i64::from(FLOOR), 9];
    make_save_with(&dir, spawn, &[], None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let planks = car().values().filter(|n| **n == "base:planks").count();

    let mut me = Me::join(&dir, &id, 1).await?;
    me.send(0, 0, [east as Coord + CORE[0], CORE[1], CORE[2]])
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
