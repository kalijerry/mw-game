//! 联机时载具停在站台边，流体对接口自己加液和抽液：正送着崩溃重开，一毫升不多不少；开走就停。

use anyhow::{anyhow, ensure, Context, Result};
use mw_coord::{coord, Coord};
use mw_factory_host::{TankWindow, POUR_ML};
use mw_fleet::{pocket, SpaceKey};
use mw_mod_logistics::site::Tanks;
use mw_network::{authority::VehicleView, identity::Identity, Mode};
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, World, AIR};
use std::path::Path;

mod garage;
#[allow(dead_code)]
mod support;
use garage::{blocks_with_machines, write_save, Me, CORE, FLOOR};
use support::death::crash;

/// 坐标相对核心。车的右边一供一受，站台隔一格正对着。
const OUT: [i32; 3] = [1, 0, 0];
const IN: [i32; 3] = [1, 0, -1];
const SHED_IN: [i32; 3] = [3, 0, 0];
const SHED_OUT: [i32; 3] = [3, 0, -1];
/// 车上和站台原来各有多少毫升。
const ABOARD: u32 = 2_500;
const STATION: u32 = 16_000;

fn at(core: [Coord; 3], d: [i32; 3]) -> BlockPos {
    let [x, y, z] = [0, 1, 2].map(|i| core[i] + coord(d[i]));
    BlockPos::new(x, y, z)
}

/// 摆好四个口，两个供液口里先装上液体。
fn save(dir: &Path) -> Result<()> {
    let blocks = blocks_with_machines()?;
    let extra = [
        (at(CORE, OUT), "base:dock_fluid_out:east"),
        (at(CORE, IN), "base:dock_fluid_in:east"),
        (at(CORE, SHED_IN), "base:dock_fluid_in:west"),
        (at(CORE, SHED_OUT), "base:dock_fluid_out:west"),
    ];
    let spawn = [12, i64::from(FLOOR), 9];
    write_save(dir, &blocks, spawn, &extra, None)?;
    let mut world = World::new();
    let mut tanks = Tanks::new(&blocks);
    for (d, name, ml) in [(OUT, extra[0].1, ABOARD), (SHED_OUT, extra[3].1, STATION)] {
        let pos = at(CORE, d);
        if world.block(pos).is_none() {
            world.insert_chunk(pos.chunk(), Chunk::filled(AIR));
        }
        world.set_block(pos, blocks.lookup(name).context("block")?);
        let tank = tanks.tank_at(&world, pos).context("tank")?;
        let filled = tank.write().unwrap().fill(1, ml);
        ensure!(filled == Ok(ml), "口装不下 {ml}");
    }
    let mut store = DirStore::open(dir, &blocks)?;
    store.begin_batch();
    let failed = tanks.save_state(&mut store);
    ensure!(failed.is_empty(), "{failed:?}");
    store.flush()?;
    Ok(())
}

async fn inside(me: &Me, at: BlockPos) -> Result<u32> {
    let at = [at.x, at.y, at.z];
    let (_, snap) = me.up.client.fetch_machine(Mode::Tcp, at).await?;
    let bytes = snap.data.with_context(|| format!("{at:?} 没有罐"))?;
    let win = TankWindow::decode(&bytes).map_err(|e| anyhow!(e))?;
    Ok(win.cells[usize::from(win.at)].amount)
}

/// 车上供、车上受、站台受、站台供，各有多少毫升。
async fn all(me: &Me, car: &VehicleView) -> Result<[u32; 4]> {
    let core = car.core.context("core")?;
    let pouch = |d| pocket(SpaceKey(car.key), at(core, d));
    Ok([
        inside(me, pouch(OUT)).await?,
        inside(me, pouch(IN)).await?,
        inside(me, at(CORE, SHED_IN)).await?,
        inside(me, at(CORE, SHED_OUT)).await?,
    ])
}

#[tokio::test]
async fn a_tanker_fills_and_drains_until_it_drives_away() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.ticks(20)?;
    let still = inside(&me, at(CORE, SHED_OUT)).await?;
    assert_eq!(still, STATION, "还没出发");
    me.send(0, 0, CORE).await?;
    let car = me.look(None).await?.vehicles[0].clone();
    // 车身弹几下才停稳，送了两批就动手。
    me.drive(&car, 0.0, 2).await?;
    let mut now = all(&me, &car).await?;
    for _ in 0..60 {
        if now[1] >= POUR_ML * 2 {
            break;
        }
        me.drive(&car, 0.0, 2).await?;
        now = all(&me, &car).await?;
    }
    let gauge = me.look(None).await?.gauge;
    assert!(gauge.fills && gauge.drains && !gauge.loads, "{gauge:?}");
    let [out, got, drained, left] = now;
    assert_eq!((out, drained), (0, ABOARD), "没有抽完");
    assert!(got >= POUR_ML && left > 0, "正加到一半：{got} {left}");
    assert_eq!(got + left, STATION);

    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 1000).await?;
    let car = me.look(None).await?.vehicles[0].clone();
    assert_eq!(all(&me, &car).await?, now, "重放出来的不一样");

    // 重新坐上去开走，不再加。
    me.send(1, car.key, [0; 3]).await?;
    me.drive(&car, 1.0, 60).await?;
    let away = all(&me, &car).await?;
    assert_eq!(away[1] + away[3], STATION);
    me.drive(&car, 0.0, 40).await?;
    assert_eq!(all(&me, &car).await?, away);
    assert_eq!(me.look(None).await?.gauge, Default::default(), "开走就断开");
    me.up.handle.abort();
    Ok(())
}
