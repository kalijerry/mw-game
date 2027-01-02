//! 联机的遗迹宝箱与钓鱼：撬开与提竿都由服务端裁决。

use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
    LiveClient, LOOK_NONE,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};

const TICKET: [u8; 32] = [52; 32];
const CHEST: [Coord; 3] = [2, 1, 0];
const WATER: [Coord; 3] = [0, 0, 2];

async fn use_block(c: &LiveClient, op: u64, pos: [Coord; 3]) -> Result<()> {
    let cmd = AuthorityCommand::Use {
        pos,
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    };
    c.submit_command(Mode::Tcp, OpId(op), &cmd).await?;
    Ok(())
}

async fn heard(c: &LiveClient, word: &str) -> Result<bool> {
    let (_, batch) = c.fetch_chat(Mode::Tcp, 0, 64).await?;
    Ok(batch.messages.iter().any(|m| m.text.contains(word)))
}

#[tokio::test]
async fn a_sealed_chest_fills_once_and_a_bite_can_be_reeled_in() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let mut blocks = Registry::new();
    for name in [
        "base:stone",
        "base:water",
        "base:chest",
        "base:ruin_sealed_chest",
    ] {
        blocks
            .register(BlockDef::solid(name, 1))
            .map_err(|e| anyhow!(e))?;
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        seed: 11,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(&dir, &blocks, meta)?;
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
    put(WATER, "base:water");
    put(CHEST, "base:ruin_sealed_chest");
    store.begin_batch();
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    modules
        .build(WorldConfig::default())
        .unwrap()
        .save(&mut store)
        .unwrap();
    store.flush()?;

    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, ChunkPos::new(0, 0, 0))?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let mut cfg = AuthorityConfig::new(&dir, grants);
    cfg.tick_ms = 500;
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());

    let (_, sealed) = c.fetch_container(Mode::Tcp, CHEST).await?;
    assert_eq!(sealed.data, None);
    use_block(&c, 1, CHEST).await?;
    let (_, opened) = c.fetch_container(Mode::Tcp, CHEST).await?;
    assert!(opened.data.is_some(), "撬开后是装了东西的箱子");

    c.submit_server_command(Mode::Tcp, OpId(2), "/give fishing_rod 1")
        .await?;
    let (slot, _) = held(&c, "fishing_rod").await?;
    let select = AuthorityCommand::Inv {
        kind: 3,
        slot: slot.ok_or_else(|| anyhow!("rod"))?,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    };
    c.submit_command(Mode::Tcp, OpId(3), &select).await?;
    use_block(&c, 4, WATER).await?;
    assert!(heard(&c, "抛竿了").await?);
    // 每刻半秒：最长等 15 秒，咬钩窗口 2 秒。
    for _ in 0..40 {
        if heard(&c, "咬钩了").await? {
            break;
        }
        auth.tick()?;
    }
    use_block(&c, 5, WATER).await?;
    assert!(heard(&c, "钓到").await?);
    assert_eq!(caught_count(&c).await?, 1);
    Ok(())
}

#[tokio::test]
async fn cast_line_survives_server_restart_and_reels_in() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let mut blocks = Registry::new();
    for name in ["base:stone", "base:water"] {
        blocks
            .register(BlockDef::solid(name, 1))
            .map_err(|e| anyhow!(e))?;
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        seed: 23,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(&dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    let put = |chunk: &mut Chunk, at: [Coord; 3], name: &str| {
        let [x, y, z] = at.map(|c| c as u8);
        chunk.set(LocalPos::new(x, y, z), blocks.lookup(name).expect("named"));
    };
    for x in 0..16 {
        for z in 0..16 {
            put(&mut chunk, [x, 0, z], "base:stone");
        }
    }
    put(&mut chunk, WATER, "base:water");
    store.begin_batch();
    store.put(ChunkPos::new(0, 0, 0), &chunk);
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    modules
        .build(WorldConfig::default())
        .unwrap()
        .save(&mut store)
        .unwrap();
    store.flush()?;

    let id = Identity::load_or_create(&home.path().join("id"))?;
    let make_grants = || -> Result<AuthorityGrants> {
        let mut g = AuthorityGrants::new();
        g.grant(hash_ticket(&TICKET), PlayerId(7), 1, ChunkPos::new(0, 0, 0))?;
        g.grant_commands(PlayerId(7), [CommandPerm::Give]);
        Ok(g)
    };
    let mut cfg = AuthorityConfig::new(&dir, make_grants()?);
    cfg.tick_ms = 500;
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let c = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());

    c.submit_server_command(Mode::Tcp, OpId(1), "/give fishing_rod 1")
        .await?;
    use_block(&c, 2, WATER).await?;
    assert!(heard(&c, "抛竿了").await?);
    auth.save_at_boundary(&dir)?;
    drop(c);
    drop(auth);

    // 重启服务端：玩家未重新抛竿，重连等待咬钩后直接提竿应钓到生鱼。
    let mut cfg2 = AuthorityConfig::new(&dir, make_grants()?);
    cfg2.tick_ms = 500;
    let auth2 = AuthorityService::open(cfg2)?;
    let server2 = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth2.clone());
    let c2 = LiveClient::new(
        server2.local_addr(),
        Trust::Pinned(id.fingerprint()),
        TICKET,
    );
    tokio::spawn(server2.run());

    // 重连后先发一次选择槽位，让服务端登记本玩家在线并推进咬钩提醒。
    let keep = AuthorityCommand::Inv {
        kind: 3,
        slot: 0,
        slot2: 0,
        button: 0,
        expect_rev: 0,
    };
    c2.submit_command(Mode::Tcp, OpId(3), &keep).await?;
    for _ in 0..40 {
        if heard(&c2, "咬钩了").await? {
            break;
        }
        auth2.tick()?;
    }
    use_block(&c2, 4, WATER).await?;
    assert!(heard(&c2, "钓到一条生鱼").await?);
    assert_eq!(held(&c2, "raw_fish").await?.1, 1);
    Ok(())
}

async fn held(c: &LiveClient, item: &str) -> Result<(Option<u16>, u32)> {
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let reg = mw_sandbox::builtin().map_err(|e| anyhow!("{e:?}"))?.0;
    let inv = mw_player_store::decode_inv(&reg, &snap.data)?;
    let id = reg.id(item).ok_or_else(|| anyhow!("item {item}"))?;
    let slots = inv.inv.slots();
    let slot = slots
        .iter()
        .position(|s| s.as_ref().is_some_and(|s| s.item == id));
    let total = slots
        .iter()
        .flatten()
        .filter(|s| s.item == id)
        .map(|s| s.count)
        .sum();
    Ok((slot.map(|s| s as u16), total))
}

async fn caught_count(c: &LiveClient) -> Result<u32> {
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let reg = mw_sandbox::builtin().map_err(|e| anyhow!("{e:?}"))?.0;
    let inv = mw_player_store::decode_inv(&reg, &snap.data)?;
    let rod = reg
        .id("fishing_rod")
        .ok_or_else(|| anyhow!("fishing_rod"))?;
    let total = inv
        .inv
        .slots()
        .iter()
        .flatten()
        .filter(|s| s.item != rod)
        .map(|s| s.count)
        .sum();
    Ok(total)
}
