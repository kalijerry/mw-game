//! 自定义服务端玩法包：内容登记、方块与生物回调、固定步长、拒绝不留改动。

mod actors;
mod blocks;
mod probe;

use anyhow::Result;
use mw_coord::Coord;
use mw_mod_drops::DropsModule;
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
    LiveClient, ServerPacks, LOOK_NONE,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use probe::BLOCK;
use std::path::Path;
use std::sync::Arc;

const TICKET: [u8; 32] = [61; 32];
pub const HOME: ChunkPos = ChunkPos::new(0, 0, 0);
pub const EAST: ChunkPos = ChunkPos::new(1, 0, 0);
pub const AT: [Coord; 3] = [1, 1, 0];

/// 存档自带物品名表（不含包里的物品），`names` 是开档时的方块表。
pub fn make_save(dir: &Path, names: &[&str]) -> Result<Registry> {
    let mut blocks = Registry::new();
    for name in names {
        blocks
            .register(BlockDef::solid(name, 1))
            .map_err(anyhow::Error::msg)?;
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: [("items.names".into(), "base:sand,base:cobble".into())].into(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), BlockId(1));
    if let Some(id) = blocks.lookup(BLOCK) {
        chunk.set(LocalPos::new(1, 1, 0), id);
    }
    let mut east = Chunk::default();
    for x in 0..8 {
        for z in 0..8 {
            chunk.set(LocalPos::new(x, 0, z), BlockId(1));
            east.set(LocalPos::new(x, 0, z), BlockId(1));
        }
    }
    // 出生点旁两格高的墙（下面一格可能被包方块盖掉），用来挡视线。
    chunk.set(LocalPos::new(1, 2, 0), BlockId(1));
    store.begin_batch();
    store.put(HOME, &chunk);
    store.put(EAST, &east);
    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    modules
        .build(WorldConfig::default())
        .map_err(|e| anyhow::anyhow!("{e:?}"))?
        .save(&mut store)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    store.flush()?;
    Ok(blocks)
}

pub async fn start(home: &Path, packs: ServerPacks) -> Result<(Arc<AuthorityService>, LiveClient)> {
    let id = Identity::load_or_create(&home.join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, HOME)?;
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, EAST)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give, CommandPerm::Creative]);
    let mut cfg = AuthorityConfig::new(home.join("save"), grants);
    cfg.server_packs = packs;
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth.clone());
    let trust = Trust::Pinned(id.fingerprint());
    let client = LiveClient::new(server.local_addr(), trust, TICKET);
    tokio::spawn(server.run());
    Ok((auth, client))
}

pub const USE: AuthorityCommand = AuthorityCommand::Use {
    pos: AT,
    face: 2,
    hand: 0,
    look: LOOK_NONE,
    expect_chunk_rev: 0,
};

pub const DIG: AuthorityCommand = AuthorityCommand::Break {
    pos: AT,
    face: 2,
    expect_chunk_rev: 0,
};

/// 目标格的方块和地上各种掉落的数量。
pub async fn scene(
    c: &LiveClient,
    op: u64,
    blocks: &Registry,
) -> Result<(BlockId, Vec<(String, u32)>)> {
    let (_, _, view) = c
        .fetch_scene(Mode::Tcp, OpId(op), HOME, None, blocks, None)
        .await?;
    let drops = view
        .drops()
        .map(|d| (d.item.to_string(), d.count))
        .collect();
    Ok((view.scene().chunk.get(LocalPos::new(1, 1, 0)), drops))
}
