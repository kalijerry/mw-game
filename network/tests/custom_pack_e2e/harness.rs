//! `custom_pack_e2e` 联机测试夹具：存档创建、双客户端开服与命令辅助。

use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_mod_drops::DropsModule;
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
    LiveClient, ServerPacks, LOOK_NONE,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_runtime::{MissingPackPolicy, ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;
use std::sync::Arc;

use crate::mod_pack::SHRINE;

pub const TICKET_A: [u8; 32] = [71; 32];
pub const TICKET_B: [u8; 32] = [72; 32];
pub const HOME: ChunkPos = ChunkPos::new(0, 0, 0);
pub const FLOOR: [Coord; 3] = [1, 0, 0];
pub const PLACED: [Coord; 3] = [1, 1, 0];

pub type Started = (
    Arc<AuthorityService>,
    LiveClient,
    LiveClient,
    tokio::task::JoinHandle<Result<()>>,
);

pub fn make_save(dir: &Path) -> Result<()> {
    let mut blocks = Registry::new();
    blocks
        .register(BlockDef::solid("base:stone", 1))
        .map_err(anyhow::Error::msg)?;
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    for x in 0..8 {
        for z in 0..8 {
            chunk.set(LocalPos::new(x, 0, z), BlockId(1));
        }
    }
    store.begin_batch();
    store.put(HOME, &chunk);
    let mut modules = ModuleSet::new();
    modules.add(DropsModule);
    modules
        .build(WorldConfig::default())
        .map_err(|e| anyhow::anyhow!("{e:?}"))?
        .save(&mut store)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    store.flush()?;
    Ok(())
}

pub async fn start(
    home: &Path,
    packs: ServerPacks,
    missing_policy: MissingPackPolicy,
) -> Result<Started> {
    let id = Identity::load_or_create(&home.join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET_A), PlayerId(1), 1, HOME)?;
    grants.grant(hash_ticket(&TICKET_B), PlayerId(2), 1, HOME)?;
    grants.grant_commands(PlayerId(1), [CommandPerm::Give, CommandPerm::Creative]);
    grants.grant_commands(PlayerId(2), [CommandPerm::Give, CommandPerm::Creative]);
    let mut cfg = AuthorityConfig::new(home.join("save"), grants);
    cfg.server_packs = packs;
    cfg.missing_pack_policy = missing_policy;
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Tcp, &id)
        .await?
        .with_authority(auth.clone());
    let addr = server.local_addr();
    let handle = tokio::spawn(server.run());
    let trust = Trust::Pinned(id.fingerprint());
    let a = LiveClient::new(addr, trust.clone(), TICKET_A);
    let b = LiveClient::new(addr, trust, TICKET_B);
    Ok((auth, a, b, handle))
}

pub async fn block_at(
    c: &LiveClient,
    op: u64,
    blocks: &Registry,
    pos: [Coord; 3],
) -> Result<BlockId> {
    let (_, _, view) = c
        .fetch_scene(Mode::Tcp, OpId(op), HOME, None, blocks, None)
        .await?;
    Ok(view
        .scene()
        .chunk
        .get(LocalPos::new(pos[0] as u8, pos[1] as u8, pos[2] as u8)))
}

pub fn use_at(pos: [Coord; 3], face: u8) -> AuthorityCommand {
    AuthorityCommand::Use {
        pos,
        face,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 0,
    }
}

pub fn break_at(pos: [Coord; 3]) -> AuthorityCommand {
    AuthorityCommand::Break {
        pos,
        face: 2,
        expect_chunk_rev: 0,
    }
}

pub fn client_registry() -> Registry {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    reg.register(BlockDef::solid(SHRINE, 1)).unwrap();
    reg
}

pub async fn select_slot(c: &LiveClient, op: u64, slot: u8) -> Result<()> {
    c.submit_command(
        Mode::Tcp,
        OpId(op),
        &AuthorityCommand::Inv {
            kind: 3,
            slot: slot.into(),
            slot2: 0,
            button: 0,
            expect_rev: 0,
        },
    )
    .await?;
    Ok(())
}

pub async fn slot_of(
    c: &LiveClient,
    key: &str,
    items: &mw_items::ItemRegistry,
) -> Result<Option<u8>> {
    let (_, snap) = c.fetch_inventory(Mode::Tcp).await?;
    let inv = mw_player_store::decode_inv(items, &snap.data)?;
    let want = items.id(key).context("missing item")?;
    Ok((0..inv.inv.slots().len() as u8).find(|&s| {
        inv.inv
            .get(s as usize)
            .is_some_and(|st| st.item == want && st.count > 0)
    }))
}
