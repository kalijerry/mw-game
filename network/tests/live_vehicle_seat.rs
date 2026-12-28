//! 联机载具：车还在动时坐着挖放；停稳存档重开还在原处；停回地上一格不少。

use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_network::identity::Identity;
use mw_save::{ChunkStore, DirStore};
use mw_world::BlockRegistry;
use std::path::Path;

mod garage;
#[allow(dead_code)]
mod support;
use garage::{blocks, car, chunks, held, make_save, Me, CORE};
use support::death::crash;

/// 盘上石头地面以外的方块数。
fn built_on_disk(dir: &Path) -> Result<usize> {
    let blocks = blocks()?;
    let stone = blocks.lookup("base:stone").context("stone")?;
    let mut store = DirStore::open_readonly(dir, &blocks)?;
    let mut n = 0;
    for pos in chunks() {
        let chunk = store.get(pos)?.context("chunk")?;
        n += chunk
            .iter()
            .filter(|(_, b)| *b != stone && *b != mw_world::AIR)
            .count();
    }
    Ok(n)
}

#[tokio::test]
async fn the_driver_digs_and_places_while_the_car_is_still_moving() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.give("plank", 1).await?;
    me.send(0, 0, CORE).await?;
    let car_view = me.look(None).await?.vehicles[0].clone();
    let core = car_view.core.context("core")?;
    let beside = |d: [Coord; 3]| [0, 1, 2].map(|i| core[i] + d[i]);
    me.drive(&car_view, 1.0, 30).await?;
    let frame = me.look(None).await?;
    let v = frame.vehicles[0].pose.velocity;
    assert!(v[0].abs() + v[1].abs() + v[2].abs() > 0.5, "在开：{v:?}");
    assert_eq!(frame.driving, Some(car_view.key));

    let cells = |f: &mw_network::authority::VehicleFrame| {
        f.vehicles[0]
            .blocks
            .as_ref()
            .map(|b| b.blocks().cells.len())
    };
    // 坐着、开着：贴着旁边的地板放回挖掉的那一格。
    me.edit(car_view.key, beside([1, -1, -1]), 0, None).await?;
    assert_eq!(cells(&me.look(None).await?), Some(car().len() - 1));
    me.edit(car_view.key, beside([0, -1, -1]), 0, Some((0, 0)))
        .await?;
    let frame = me.look(None).await?;
    assert_eq!(cells(&frame), Some(car().len()), "坐着、开着也能放");
    assert_eq!(held(&me, "plank").await?, 0);
    assert_eq!(frame.driving, Some(car_view.key), "还在开");
    me.up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn a_saved_car_stays_put_and_parks_without_losing_a_block() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.send(0, 0, CORE).await?;
    let view = me.look(None).await?.vehicles[0].clone();
    me.drive(&view, 1.0, 30).await?;
    me.drive(&view, 0.0, 100).await?;
    let rest = me.look(None).await?.vehicles[0].pose.at;
    me.up.auth.save_at_boundary(&dir)?;
    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 100).await?;
    me.ticks(60)?;
    let frame = me.look(None).await?;
    let [again] = &frame.vehicles[..] else {
        anyhow::bail!("车没回来：{}", frame.vehicles.len());
    };
    assert_eq!(again.key, view.key);
    let at = again.pose.at;
    assert!(
        (0..3).all(|i| (at[i] - rest[i]).abs() < 0.05),
        "{rest:?} {at:?}"
    );

    me.send(3, view.key, [0; 3]).await?;
    assert!(me.look(None).await?.vehicles.is_empty());
    me.up.auth.save_at_boundary(&dir)?;
    assert_eq!(built_on_disk(&dir)?, car().len(), "一格不少");
    me.up.handle.abort();
    Ok(())
}
