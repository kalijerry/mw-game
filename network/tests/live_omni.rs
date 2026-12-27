//! 联机的万象仪：插核心、复制样本、取出核心都由服务端办，件数守恒，重开服务端还在。

use anyhow::{anyhow, Context, Result};
use mw_coord::Coord;
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
    LiveClient,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;

const TICKET: [u8; 32] = [57; 32];
const OMNI: [Coord; 3] = [1, 1, 0];
const HOME: ChunkPos = ChunkPos::new(0, 0, 0);
const FORGE: &str = "omni_core_factory";

async fn open(dir: &Path, id: &Identity) -> Result<(Arc<AuthorityService>, LiveClient)> {
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, HOME)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants))?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());
    Ok((auth, c))
}

async fn give(c: &LiveClient, op: u64, item: &str) -> Result<()> {
    let line = format!("/give {item} 1");
    c.submit_server_command(Mode::Tcp, OpId(op), &line).await?;
    Ok(())
}

async fn omni(c: &LiveClient, op: u64, verb: &str) -> Result<()> {
    let [x, y, z] = OMNI;
    let cmd = AuthorityCommand::Intent {
        system: "omni".into(),
        verb: verb.into(),
        arg: format!("{x} {y} {z}"),
    };
    c.submit_command(Mode::Tcp, OpId(op), &cmd).await?;
    Ok(())
}

async fn count(c: &LiveClient, item: &str) -> Result<u32> {
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let items = mw_sandbox::builtin().map_err(|e| anyhow!("{e:?}"))?.0;
    let inv = mw_player_store::decode_inv(&items, &snap.data)?;
    Ok(inv.inv.count(items.id(item).context("item")?))
}

fn world(dir: &Path) -> Result<()> {
    let mut blocks = Registry::new();
    blocks
        .register(BlockDef::solid("base:stone", 1))
        .map_err(|e| anyhow!(e))?;
    mw_sandbox::omni::register_omni_block(&mut blocks).map_err(|e| anyhow!(e))?;
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        seed: 11,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    let mut put = |at: [Coord; 3], name: &str| {
        let [x, y, z] = at.map(|c| c as u8);
        chunk.set(LocalPos::new(x, y, z), blocks.lookup(name).expect("named"));
    };
    for x in 0..16 {
        for z in 0..16 {
            put([x, 0, z], "base:stone");
        }
    }
    put(OMNI, mw_sandbox::omni::OMNI_BLOCK);
    store.begin_batch();
    store.put(HOME, &chunk);
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    modules
        .build(WorldConfig::default())
        .unwrap()
        .save(&mut store)
        .unwrap();
    store.flush()?;
    Ok(())
}

#[tokio::test]
async fn cores_unlock_copying_come_back_whole_and_survive_a_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    world(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let (auth, c) = open(&dir, &id).await?;

    // 没插核心时复制和取出都被拒，什么也不多。
    give(&c, 1, FORGE).await?;
    assert!(omni(&c, 2, "copy").await.is_err());
    assert!(omni(&c, 3, "remove").await.is_err());
    assert_eq!(count(&c, FORGE).await?, 1);
    omni(&c, 6, "insert").await.context("insert")?;
    assert_eq!(count(&c, FORGE).await?, 0);

    give(&c, 7, "iron_ingot").await?;
    omni(&c, 8, "copy").await.context("copy")?;
    assert_eq!(count(&c, "iron_ingot").await?, 2);
    assert!(omni(&c, 9, "copy").await.is_err(), "冷却中");
    assert_eq!(count(&c, "iron_ingot").await?, 2);

    // 重开后核心还插着；取出原样退回，复制随即失效。
    auth.save_at_boundary(&dir)?;
    drop((auth, c));
    let (auth, c) = open(&dir, &id).await?;
    // 重开后先随便发一条命令让玩家入场。
    give(&c, 20, "stone").await?;
    omni(&c, 21, "remove").await.context("remove")?;
    assert_eq!(count(&c, FORGE).await?, 1);
    // 手上换成铁锭也复制不了：已经没有核心。
    assert!(omni(&c, 22, "copy").await.is_err());
    assert!(omni(&c, 23, "remove").await.is_err());
    assert_eq!(count(&c, FORGE).await?, 1);
    drop(auth);
    Ok(())
}
