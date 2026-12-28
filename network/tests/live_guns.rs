//! 实际联机命令、修订与存档。背包里的两发弹，退弹和重复操作均不能增减。

use anyhow::{Context, Result};
use mw_gun_deck::{GunAction, GunOrder, GunState};
use mw_network::{authority::AuthorityCommand, identity::Identity, Mode};
use mw_session::OpId;
use mw_world::BlockPos;

mod garage;
#[allow(dead_code)]
mod support;
use garage::{held, make_save_with, Me, CORE};
use support::death::crash;

const AP: &str = "shell_light_ap";

fn emplacement() -> [(BlockPos, &'static str); 5] {
    [
        (BlockPos::new(9, 7, 8), "base:gun_loader"),
        (BlockPos::new(9, 8, 8), "base:gun_ring_light"),
        (BlockPos::new(9, 9, 8), "base:planks"),
        (BlockPos::new(9, 9, 7), "base:gun_barrel"),
        (BlockPos::new(9, 9, 6), "base:gun_barrel"),
    ]
}

async fn turret(me: &Me) -> Result<GunState> {
    let (_, frame) = me.up.client.fetch_guns(Mode::Tcp).await?;
    assert_eq!(frame.turrets.len(), 1, "{frame:?}");
    Ok(frame.turrets[0])
}

fn order(t: GunState, action: GunAction) -> AuthorityCommand {
    AuthorityCommand::Gun(GunOrder {
        space: t.space,
        ring: t.ring,
        action,
    })
}

async fn send(me: &mut Me, t: GunState, action: GunAction) -> Result<()> {
    me.op += 1;
    me.up
        .client
        .submit_command(Mode::Tcp, OpId(me.op), &order(t, action))
        .await?;
    Ok(())
}

#[tokio::test]
async fn shot_spends_one_and_survives_replay_and_save() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let extra = emplacement();
    make_save_with(&dir, [12, 4, 9], &extra, None)?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.send(0, 0, CORE).await?;
    me.ticks(3)?;
    let t = turret(&me).await?;
    assert_eq!((t.breech, t.barrel, t.facing), (0, 2, 270_000));
    let load = GunAction::Load { he: false };
    assert!(send(&mut me, t, load).await.is_err());
    me.give(AP, 2).await?;
    assert!(send(&mut me, t, GunAction::Load { he: true })
        .await
        .is_err());
    send(&mut me, t, load).await?;
    assert!(send(&mut me, t, GunAction::Fire).await.is_err());
    send(&mut me, t, GunAction::Unload).await?;
    assert_eq!(held(&me, AP).await?, 2);
    send(&mut me, t, load).await?;
    send(
        &mut me,
        t,
        GunAction::Aim {
            yaw: 1500,
            pitch: 0,
        },
    )
    .await?;
    let start = turret(&me).await?;
    assert_eq!((start.breech, start.left), (1, 480));
    me.ticks(90)?;
    let loaded = turret(&me).await?;
    assert_eq!((loaded.left, loaded.yaw), (0, 1500));
    assert_eq!(held(&me, AP).await?, 2);
    send(&mut me, t, GunAction::Fire).await?;
    let client = &me.up.client;
    client
        .submit_command(Mode::Tcp, OpId(me.op), &order(t, GunAction::Fire))
        .await?;
    let (_, frame) = client.fetch_guns(Mode::Tcp).await?;
    assert_eq!(frame.shells.len(), 1);
    assert_eq!(turret(&me).await?.breech, 0);
    assert_eq!(held(&me, AP).await?, 1);
    crash(me.up).await;
    let mut me = Me::join(&dir, &id, 100).await?;
    me.ticks(3)?;
    assert_eq!(held(&me, AP).await?, 1);
    let t = turret(&me).await?;
    send(&mut me, t, load).await.context("重开后仍可装填")?;
    me.up.auth.save_at_boundary(&dir)?;
    crash(me.up).await;
    let me = Me::join(&dir, &id, 200).await?;
    me.ticks(3)?;
    assert_eq!(held(&me, AP).await?, 1);
    assert_eq!(turret(&me).await?.breech, 0);
    me.up.handle.abort();
    Ok(())
}

#[tokio::test]
async fn an_edit_keeps_the_same_gun_loaded_but_removing_the_barrel_retires_it() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut extra = emplacement().to_vec();
    extra.push((BlockPos::new(9, 9, 5), "base:planks"));
    make_save_with(&dir, [11, 4, 6], &extra, None)?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.send(0, 0, CORE).await?;
    me.ticks(3)?;
    let t = turret(&me).await?;
    me.give(AP, 1).await?;
    let load = GunAction::Load { he: false };
    send(&mut me, t, load).await?;
    me.ticks(85)?;
    assert!(send(&mut me, t, GunAction::Fire).await.is_err(), "本船遮挡");
    assert_eq!(held(&me, AP).await?, 1);
    let pos = |n| [t.ring[0], t.ring[1] + 1, t.ring[2] - n];
    me.edit(t.space, pos(3), 0, None).await?;
    me.ticks(1)?;
    let after = turret(&me).await?;
    assert_eq!((after.breech, after.left), (1, 0));
    // 装填后可以把弹药从背包拿走，射击时必须重新核实。
    let throw = AuthorityCommand::Throw {
        from: 0,
        count: 1,
        aim: mw_actions::encode_aim(0., 0.),
    };
    me.op += 1;
    me.up
        .client
        .submit_command(Mode::Tcp, OpId(me.op), &throw)
        .await?;
    assert_eq!(held(&me, AP).await?, 0);
    assert!(send(&mut me, t, GunAction::Fire).await.is_err());
    assert_eq!(turret(&me).await?.breech, 1);
    me.edit(t.space, pos(2), 0, None).await?;
    me.ticks(1)?;
    let (_, frame) = me.up.client.fetch_guns(Mode::Tcp).await?;
    assert!(frame.turrets.is_empty() && frame.shells.is_empty());
    assert!(send(&mut me, t, load).await.is_err());
    assert_eq!(held(&me, AP).await?, 0);
    me.up.handle.abort();
    Ok(())
}
