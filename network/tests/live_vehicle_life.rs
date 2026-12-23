//! 联机时生物和小船站在载具上：服务端按摩擦带着走，位置随载具查询告诉客户端。

use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_network::{
    authority::{AuthorityCommand, VehicleFrame},
    identity::Identity,
    Mode,
};
use mw_runtime::{
    actors_save::encode_actor_names, ActorBook, ActorPose, ActorSpec, Handle, NameTable, Residency,
    Writer,
};
use mw_save::{DirStore, StateStore};
use mw_session::OpId;
use std::path::Path;

mod garage;
#[allow(dead_code)]
mod support;
use garage::{blocks, make_save, Me, CORE};

/// 车尾右侧，甲板顶上。
const SPOT: [Coord; 3] = [
    CORE[0] * 1_000 + 1_500,
    CORE[1] * 1_000,
    CORE[2] * 1_000 + 1_300,
];

fn put_creature(dir: &Path) -> Result<u64> {
    let names = NameTable::from_names(vec!["base:wanderer".into()]).unwrap();
    let kind = Handle(0);
    let spec = ActorSpec {
        half_width_mm: 350,
        height_mm: 1_200,
        speed_mm_s: 1_400,
        residency: Residency::Persistent,
    };
    let mut book = ActorBook::new();
    let pose = ActorPose {
        pos_mm: SPOT,
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    };
    let id = book.spawn(kind, spec, pose, 0);
    let mut w = Writer::new();
    book.encode(&mut w);
    let mut store = DirStore::open(dir, &blocks()?)?;
    store.write_state("actors", &w.finish())?;
    store.write_state("actor_names", &encode_actor_names(&names))?;
    Ok(id)
}

fn stood(frame: &VehicleFrame, id: u64) -> Result<[f32; 3]> {
    let r = frame.riders.iter().find(|r| r.id == id);
    let r = r.context("不在车上")?;
    assert_eq!(r.space, frame.vehicles[0].key);
    Ok(r.at)
}

#[tokio::test]
async fn a_creature_and_a_boat_ride_the_deck_and_survive_a_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let creature = put_creature(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut me = Me::join(&dir, &id, 1).await?;
    me.give("boat", 1).await?;
    let place = AuthorityCommand::Boat {
        op: 0,
        id: 0,
        pos_mm: [SPOT[0] - 2_000, SPOT[1], SPOT[2]],
    };
    me.op += 1;
    let c = &me.up.client;
    c.submit_command(Mode::Tcp, OpId(me.op), &place).await?;
    me.ticks(2)?;
    assert!(me.look(None).await?.riders.is_empty(), "车还是地上的方块");

    me.send(0, 0, CORE).await?;
    me.ticks(4)?;
    let frame = me.look(None).await?;
    assert_eq!(frame.riders.len(), 2, "{:?}", frame.riders);
    let boat = frame.riders.iter().map(|r| r.id).find(|r| *r != creature);
    let boat = boat.context("船")?;
    let car = frame.vehicles[0].clone();
    // 站在开着的车上的船现在可以骑乘，并跟着车一起移动，还能正常下船。
    me.op += 1;
    let ride = AuthorityCommand::Boat {
        op: 1,
        id: boat,
        pos_mm: [0; 3],
    };
    let c = &me.up.client;
    let asked = c.submit_command(Mode::Tcp, OpId(me.op), &ride).await;
    assert!(asked.is_ok(), "甲板上的船应能上船：{asked:?}");

    me.drive(&car, 0.4, 60).await?;
    let frame = me.look(None).await?;
    let gone = car.pose.at[2] - frame.vehicles[0].pose.at[2];
    assert!(gone > 6.0, "没开起来：{gone}");
    let floor = car.core.context("core")?[1] as f32;
    for who in [creature, boat] {
        let at = stood(&frame, who)?;
        assert!((at[1] - floor).abs() < 0.05, "{who} 离甲板 {at:?}");
    }

    // 温和减速停稳后下船，船仍留在甲板上；停档重开后还站在车上原来的地方。
    me.drive(&car, 0.0, 60).await?;
    me.op += 1;
    let leave = AuthorityCommand::Boat {
        op: 2,
        id: boat,
        pos_mm: [0; 3],
    };
    let left = me
        .up
        .client
        .submit_command(Mode::Tcp, OpId(me.op), &leave)
        .await;
    assert!(left.is_ok(), "甲板上的船应能下船：{left:?}");
    me.ticks(2)?;
    let before = stood(&me.look(None).await?, boat)?;
    assert!(
        (before[1] - floor).abs() < 0.05,
        "下船后船离甲板 {before:?}"
    );
    me.up.auth.save_at_boundary(&dir)?;
    support::death::crash(me.up).await;
    let me = Me::join(&dir, &id, 100).await?;
    me.ticks(4)?;
    let after = stood(&me.look(None).await?, boat)?;
    let near = |(a, b): (&f32, &f32)| (a - b).abs() < 0.1;
    assert!(before.iter().zip(&after).all(near), "{before:?} {after:?}");
    me.up.handle.abort();
    Ok(())
}
