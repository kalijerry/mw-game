//! 实际联机命令、修订与存档。背包里的两发弹，退弹和重复操作均不能增减。

use anyhow::{Context, Result};
use mw_gun_deck::{GunAction, GunOrder, GunState};
use mw_network::{
    authority::{AuthorityCommand, VehicleView},
    identity::Identity,
    Mode,
};
use mw_session::OpId;
use mw_world::{BlockPos, Coord};

mod garage;
#[allow(dead_code)]
mod support;
use garage::{blocks, car, held, loose, make_save_with, write_save, Me, CORE};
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

fn deck_cell(vehicle: &VehicleView, at: [Coord; 3]) -> Option<&str> {
    let blocks = vehicle.blocks.as_ref()?.blocks();
    let (_, name) = blocks.cells.iter().find(|(cell, _)| *cell == at)?;
    blocks.names.get(usize::from(*name)).map(String::as_str)
}

#[tokio::test]
async fn high_explosive_dents_a_steel_plate_and_breaks_the_next_plank() -> Result<()> {
    const TARGET: [Coord; 3] = [9, 7, 1];
    const PLATE: [Coord; 3] = [0, 2, 1];
    const EXPOSED: [Coord; 3] = [1, 2, 1];
    const SUPPORT: [Coord; 3] = [1, 1, 1];
    const STEEL: &str = "base:steel_hull_welded";
    const PLANK: &str = "base:planks";

    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let target_cell = |offset: [Coord; 3], name| {
        let [x, y, z] = [0, 1, 2].map(|i| TARGET[i] + offset[i]);
        (BlockPos::new(x, y, z), name)
    };
    let mut extra = emplacement().to_vec();
    extra.extend(car().into_iter().map(|(at, name)| {
        let name = if at == [0; 3] {
            "base:vehicle_core:south"
        } else {
            name
        };
        target_cell(at, name)
    }));
    // 炮口朝 -Z。命中上面的钢板时，相邻一格的木板在爆圈内，斜下方的支撑在爆圈外。
    for (at, name) in [
        (PLATE, STEEL),
        ([0, 1, 1], STEEL),
        ([0, 0, 1], PLANK),
        (EXPOSED, PLANK),
        (SUPPORT, PLANK),
        ([1, 0, 1], PLANK),
    ] {
        extra.push(target_cell(at, name));
    }
    let mut blocks = blocks()?;
    mw_sandbox::construction::register_construction_blocks(&mut blocks)
        .map_err(anyhow::Error::msg)?;
    write_save(&dir, &blocks, [11, 4, 5], &extra, None)?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.send(0, 0, TARGET).await?;
    let target = me.look(None).await?.driving.context("目标载具未出发")?;
    me.send(0, 0, CORE).await?;
    me.ticks(3)?;
    let gun = turret(&me).await?;
    assert_ne!(gun.space, target);
    assert_eq!(gun.facing, 270_000);
    me.give("shell_light_he", 1).await?;
    send(&mut me, gun, GunAction::Load { he: true }).await?;
    me.ticks(90)?;

    let before = me.look(None).await?;
    let hull = before
        .vehicles
        .iter()
        .find(|v| v.key == target)
        .context("炮击前的目标")?;
    assert_eq!(hull.heading, mw_fleet::Heading::North);
    assert_eq!(deck_cell(hull, PLATE), Some(STEEL));
    assert_eq!(deck_cell(hull, EXPOSED), Some(PLANK));
    assert_eq!(deck_cell(hull, SUPPORT), Some(PLANK));
    assert!(before.armor_deltas.is_empty(), "未开火时装甲应完好");

    send(&mut me, gun, GunAction::Fire).await?;
    let (_, fired) = me.up.client.fetch_guns(Mode::Tcp).await?;
    let shell = fired.shells.first().context("实弹未出膛")?.id;
    me.ticks(6)?;
    let (_, landed) = me.up.client.fetch_guns(Mode::Tcp).await?;
    let hit = landed
        .events
        .iter()
        .find(|e| e.id == shell)
        .context("没有这发弹的落点")?;
    assert_eq!((hit.kind, hit.space), (2, target), "{hit:?}");

    let after = me.look(None).await?;
    let hull = after
        .vehicles
        .iter()
        .find(|v| v.key == target)
        .context("炮击后的目标")?;
    assert_eq!(
        deck_cell(hull, PLATE),
        Some(STEEL),
        "普通碎块结算不能挖掉钢板"
    );
    assert_eq!(deck_cell(hull, EXPOSED), None, "爆圈内的普通木板应碎掉");
    assert_eq!(deck_cell(hull, SUPPORT), Some(PLANK), "爆圈外的支撑应保留");
    let view = after
        .armor_deltas
        .iter()
        .find(|d| d.key == target)
        .context("未收到装甲损伤")?;
    let damage = mw_fleet::unpack_armor_delta(view, &mw_fleet::armor_budget(2))?;
    assert!(
        damage
            .cells
            .iter()
            .any(|&(cell, damage)| cell.map(Coord::from) == PLATE && damage.dent_q != 0),
        "{damage:?}"
    );
    let drops = loose(&mut me, &blocks).await?;
    let planks: u32 = drops
        .iter()
        .filter(|drop| drop.item == "base:plank")
        .map(|drop| drop.count)
        .sum();
    assert_eq!(planks, 1, "{drops:?}");
    me.up.handle.abort();
    Ok(())
}
