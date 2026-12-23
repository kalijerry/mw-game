//! 联机时站在载具上丢东西：落在脚边的甲板上，跟着车走，崩溃重开后还在，捡得回来。近处和世界两头都一样。

use anyhow::{Context, Result};
use mw_coord::{Coord, WIDE};
use mw_network::authority::AuthorityCommand;
use mw_network::{identity::Identity, Mode};
use mw_session::OpId;
use std::sync::atomic::Ordering;

mod garage;
#[allow(dead_code)]
mod support;
use garage::{blocks, gather, held, loose, make_save_with, Me, CORE, EAST, FLOOR};
use support::death::crash;

/// 往东多少个区块。
const FAR: i64 = if WIDE { 6_243_750_000 } else { 125_000 };

#[tokio::test]
async fn a_pile_thrown_aboard_stays_aboard() -> Result<()> {
    // 场地的位置是全进程共用的，几处要一前一后地测。
    for side in [0, FAR, -FAR] {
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
    make_save_with(&dir, [east + 12, i64::from(FLOOR), 9], &[], None)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let blocks = blocks()?;

    let mut me = Me::join(&dir, &id, 1).await?;
    me.give("cobble", 20).await?;
    me.send(0, 0, [east as Coord + CORE[0], CORE[1], CORE[2]])
        .await?;
    let car = me.look(None).await?.vehicles[0].clone();
    me.drive(&car, 0.0, 2).await?;

    toss(&mut me).await?;
    assert_eq!(held(&me, "cobble").await?, 17);
    me.drive(&car, 0.0, 30).await?;
    let on = loose(&mut me, &blocks).await?;
    let [pile] = &on[..] else {
        anyhow::bail!("该有一堆：{on:?}");
    };
    assert_eq!(pile.space_id, Some(car.key), "{pile:?}");
    assert_eq!(gather(&mut me, &blocks).await?, 1);
    assert_eq!(held(&me, "cobble").await?, 20);

    // 再丢一次就崩溃，重开后那堆还在车上。
    toss(&mut me).await?;
    me.up.auth.save_at_boundary(&dir)?;
    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 100).await.context("重开")?;
    me.ticks(2)?;
    me.drive(&car, 0.0, 40).await?;
    let on = loose(&mut me, &blocks).await?;
    let spaces: Vec<_> = on.iter().map(|d| d.space_id).collect();
    assert_eq!(spaces, [Some(car.key)], "{on:?}");
    me.up.handle.abort();
    Ok(())
}

/// 低头往脚边丢三个。
async fn toss(me: &mut Me) -> Result<()> {
    me.op += 1;
    let throw = AuthorityCommand::Throw {
        from: 0,
        count: 3,
        aim: mw_actions::encode_aim(std::f32::consts::PI, -1.4),
    };
    let op = OpId(me.op);
    me.up.client.submit_command(Mode::Tcp, op, &throw).await?;
    Ok(())
}
