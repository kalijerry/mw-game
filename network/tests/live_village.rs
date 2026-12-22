//! 联机村民：请来扣邀请函，买卖收付物品和工分，送走只限创造，崩溃后照日志重做。

use anyhow::{anyhow, Result};
use mw_network::{
    authority::{AuthorityCommand, LiveClient, PlayerMove, PlayerPose, WildlifeClient},
    identity::Identity,
    Mode,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::OpId;
use mw_village::VillageState;
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;

#[allow(dead_code)]
mod support;
use support::death::{crash, held, Up};
use support::give;
use support::life::{grants, start_with};

const HOME: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };

/// 一块石板地。
fn make_save(dir: &Path) -> Result<()> {
    let mut blocks = Registry::new();
    let stone = BlockDef::solid("base:stone", 1);
    blocks.register(stone).map_err(|e| anyhow!(e))?;
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:copper_ore".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    for x in 0..16u8 {
        for z in 0..16u8 {
            chunk.set(LocalPos::new(x, 0, z), blocks.lookup("base:stone").unwrap());
        }
    }
    store.begin_batch();
    store.put(HOME, &chunk);
    store.flush()?;
    Ok(())
}

async fn villagers(c: &LiveClient) -> Result<Vec<u64>> {
    let mut mirror = WildlifeClient::default();
    c.fetch_wildlife(Mode::Tcp, &mut mirror, &[HOME]).await?;
    let view = mirror.view().ok_or_else(|| anyhow!("no view"))?;
    let mut ids: Vec<u64> = view
        .actors
        .into_iter()
        .filter(|a| a.kind == "base:villager")
        .map(|a| a.id)
        .collect();
    ids.sort_unstable();
    Ok(ids)
}

async fn village(c: &LiveClient) -> Result<VillageState> {
    VillageState::decode(&c.fetch_village(Mode::Tcp).await?).map_err(|e| anyhow!(e))
}

fn cmd(op: u8, id: u64, pos_mm: [i32; 3], offer: &str) -> AuthorityCommand {
    AuthorityCommand::Village {
        op,
        id,
        pos_mm,
        offer: offer.into(),
    }
}

async fn send(c: &LiveClient, op: u64, cmd: AuthorityCommand) -> Result<()> {
    c.submit_command(Mode::Tcp, OpId(op), &cmd)
        .await
        .map_err(|e| anyhow!("command {op}: {e}"))?;
    Ok(())
}

async fn stand(c: &LiveClient) -> Result<()> {
    let (_, here) = c.update_presence(Mode::Tcp, PlayerMove::default()).await?;
    let pose = PlayerPose {
        feet: [0.5, 1.0, 0.6],
        ..here.pose
    };
    let walk = PlayerMove {
        lease: here.lease,
        sequence: 1,
        pose: Some(pose),
    };
    c.update_presence(Mode::Tcp, walk).await?;
    Ok(())
}

#[tokio::test]
async fn villagers_move_in_trade_and_survive_a_crash() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let u: Up = start_with(&dir, &id, grants(false)?, |_| ()).await?.0;
    let c = &u.client;
    stand(c).await?;

    let spots = [[2500, 1000, 600], [3500, 1000, 600], [1500, 1000, 1600]];
    // 手里没有邀请函请不来。
    assert!(send(c, 1, cmd(0, 0, spots[0], "")).await.is_err());
    give(c, 2, "village_invite", 3).await?;
    send(c, 3, cmd(0, 0, spots[0], "")).await?;
    send(c, 4, cmd(0, 0, spots[1], "")).await?;
    send(c, 14, cmd(0, 0, spots[2], "")).await?;
    assert_eq!(held(c, "village_invite").await?, 0);
    let ids = villagers(c).await?;
    assert_eq!(ids.len(), 3);
    let (farmer, mason, smith) = (ids[0], ids[1], ids[2]);
    assert!(village(c).await?.member(mason).is_some());

    give(c, 5, "cobble", 32).await?;
    // 农人不收石料。
    assert!(send(c, 6, cmd(1, farmer, [0; 3], "mason_cobble"))
        .await
        .is_err());
    send(c, 7, cmd(1, mason, [0; 3], "mason_cobble")).await?;
    assert_eq!(held(c, "cobble").await?, 0);
    assert_eq!(village(c).await?.coins, 3);
    // 没货卖不成，工分不变。
    assert!(send(c, 8, cmd(1, mason, [0; 3], "mason_cobble"))
        .await
        .is_err());
    send(c, 9, cmd(1, smith, [0; 3], "smith_torch")).await?;
    assert!(held(c, "torch").await? > 0);
    assert_eq!(village(c).await?.coins, 0);
    assert!(send(c, 10, cmd(1, smith, [0; 3], "smith_torch"))
        .await
        .is_err());
    // 生存模式送不走。
    assert!(send(c, 11, cmd(2, farmer, [0; 3], "")).await.is_err());

    // 没做过边界存档就崩溃：村民记录、工分和背包照日志一起回来。
    give(c, 12, "cobble", 32).await?;
    send(c, 13, cmd(1, mason, [0; 3], "mason_cobble")).await?;
    crash(u).await;
    let u: Up = start_with(&dir, &id, grants(false)?, |_| ()).await?.0;
    let c = &u.client;
    stand(c).await?;
    let state = village(c).await?;
    assert_eq!(state.coins, 3);
    assert!(state.member(farmer).is_some() && state.member(mason).is_some());
    assert_eq!(held(c, "cobble").await?, 0);
    assert!(held(c, "torch").await? > 0);
    u.handle.abort();
    Ok(())
}
