//! 服务端农耕测试的共用存档、客户端与参考宿主。

use anyhow::Result;
use mw_coord::Coord;
use mw_mod_farm::host::{FarmHost, Grid, FARM_ITEMS_JSON, FARM_PLOTS_DOMAIN, FARM_RECIPES_JSON};
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
    LiveClient,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_runtime::local::Interval;
use mw_runtime::{ModuleSet, StateStore, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::environment::{Environment, WeatherRegistry, DEFAULT_DAY_MS};
use mw_world::{BlockDef, BlockId, BlockPos, Chunk, ChunkPos, LocalPos, Registry, WorldEvent};
use std::path::Path;
use std::sync::Arc;
mod drop_sum;
pub use drop_sum::crop;
pub use drop_sum::reference;

pub const TICKET: [u8; 32] = [51; 32];
pub const POS: ChunkPos = ChunkPos::new(0, 0, 0);
pub const DIRT: BlockId = BlockId(1);
pub const WATER: BlockId = BlockId(2);
pub const TICK_MS: u32 = 1000;
/// 耕地在 (2,0,0)，水在 (3,0,1)，都在灌溉范围内。
pub const FIELD: [Coord; 3] = [2, 0, 0];
pub const SEED: i64 = 11;

pub fn registry() -> Registry {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:dirt", 1)).unwrap();
    blocks.register(BlockDef::solid("base:water", 1)).unwrap();
    blocks
}

pub fn ground() -> Chunk {
    let mut chunk = Chunk::default();
    for x in 0..4 {
        chunk.set(LocalPos::new(x, 0, 0), DIRT);
    }
    chunk.set(LocalPos::new(3, 0, 1), WATER);
    chunk
}

/// 与服务端读到的世界一致的参考读数：区块与哪个编号是水。
pub struct Ref(Chunk);

impl Grid for Ref {
    fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        (pos == POS).then_some(&self.0)
    }
    fn is_water(&self, block: BlockId) -> bool {
        block == WATER
    }
}

pub fn bp() -> BlockPos {
    BlockPos::new(FIELD[0], FIELD[1], FIELD[2])
}

/// 建档。`farm_blocks` 为真时像单机存档一样带着农耕方块，`plots` 是已有的 `farm_plots` 域。
pub fn make_save(dir: &Path, farm_blocks: bool, plots: Option<Vec<u8>>) -> Result<Registry> {
    let mut blocks = registry();
    if farm_blocks {
        mw_mod_farm::host::register_blocks(&mut blocks).unwrap();
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        seed: SEED,
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = ground();
    if plots.is_some() {
        // 单机存档：苗已种下，阶段 1 方块在耕地上方。
        chunk.set(LocalPos::new(2, 0, 0), BlockId(3));
        chunk.set(LocalPos::new(2, 1, 0), BlockId(4));
    }
    store.begin_batch();
    store.put(POS, &chunk);
    if let Some(bytes) = plots {
        store.write_state(FARM_PLOTS_DOMAIN, &bytes)?;
    }
    let mut modules = ModuleSet::new();
    modules.add(mw_mod_drops::DropsModule);
    let world = modules.build(WorldConfig::default()).unwrap();
    world.save(&mut store).unwrap();
    store.flush()?;
    Ok(blocks)
}

pub struct Rig {
    pub _home: tempfile::TempDir,
    pub dir: std::path::PathBuf,
    pub blocks: Registry,
    pub auth: Arc<AuthorityService>,
    pub client: LiveClient,
    pub op: std::sync::atomic::AtomicU64,
}

pub async fn rig(farm_blocks: bool, plots: Option<Vec<u8>>) -> Result<Rig> {
    rig_with(farm_blocks, plots, true).await
}

pub async fn rig_with(farm_blocks: bool, plots: Option<Vec<u8>>, packs: bool) -> Result<Rig> {
    let packs = if packs {
        vec![mw_mod_farm::MANIFEST]
    } else {
        Vec::new()
    };
    rig_packs(farm_blocks, plots, packs).await
}

/// 指定开哪些玩法包。内容分片里的手持工具随机器包走。
pub async fn rig_packs(
    farm_blocks: bool,
    plots: Option<Vec<u8>>,
    packs: Vec<mw_runtime::PackManifest>,
) -> Result<Rig> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let mut blocks = make_save(&dir, farm_blocks, plots)?;
    if !farm_blocks {
        // 服务端会把农耕方块补进方块表末尾，客户端解码也按同样的顺序。
        mw_mod_farm::host::ensure_blocks(&mut blocks).unwrap();
    }
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, POS)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
    let mut cfg = AuthorityConfig::new(&dir, grants);
    cfg.tick_ms = TICK_MS;
    cfg.packs = packs;
    let auth = AuthorityService::open(cfg)?;
    let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
        .await?
        .with_authority(auth.clone());
    let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
    tokio::spawn(server.run());
    Ok(Rig {
        _home: home,
        dir,
        blocks,
        auth,
        client,
        op: 1000.into(),
    })
}

impl Rig {
    pub fn next(&self) -> OpId {
        OpId(self.op.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }

    pub async fn cmd(&self, cmd: AuthorityCommand) -> Result<()> {
        self.client
            .submit_command(Mode::Tcp, self.next(), &cmd)
            .await?;
        Ok(())
    }

    pub async fn give(&self, item: &str, count: u32) -> Result<()> {
        self.client
            .submit_server_command(Mode::Tcp, self.next(), &format!("/give {item} {count}"))
            .await?;
        Ok(())
    }

    pub async fn select(&self, slot: u16) -> Result<()> {
        self.cmd(AuthorityCommand::Inv {
            kind: 3,
            slot,
            slot2: 0,
            button: 0,
            expect_rev: 0,
        })
        .await
    }

    pub async fn use_block(&self, pos: [Coord; 3]) -> Result<()> {
        self.cmd(AuthorityCommand::Use {
            pos,
            face: 2,
            hand: 0,
            look: mw_network::authority::LOOK_NONE,
            expect_chunk_rev: 0,
        })
        .await
    }

    pub async fn block(&self, at: (u8, u8, u8)) -> Result<BlockId> {
        let (_, _, view) = self
            .client
            .fetch_scene(Mode::Tcp, self.next(), POS, None, &self.blocks, None)
            .await?;
        Ok(view.scene().chunk.get(LocalPos::new(at.0, at.1, at.2)))
    }
}
