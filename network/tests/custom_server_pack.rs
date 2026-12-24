//! 自定义服务端玩法包：内容登记、使用方块与挖掘回调、拒绝不留改动。

use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_items::{Catalog, DataError};
use mw_mod_drops::DropsModule;
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
    Handled, LiveClient, PackManifest, PackWorld, ServerPack, ServerPacks, ENGINE_VERSION,
    LOOK_NONE,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::path::Path;
use std::sync::{Arc, Mutex};

const TICKET: [u8; 32] = [61; 32];
const HOME: ChunkPos = ChunkPos::new(0, 0, 0);
const AT: [Coord; 3] = [1, 1, 0];
const BLOCK: &str = "probe:block";
const GEM: &str = "probe:gem";

#[derive(Default)]
struct Seen {
    used: Vec<(BlockPos, u8, Option<String>)>,
    broken: Vec<(BlockPos, String)>,
    reject: bool,
}

struct Probe(Arc<Mutex<Seen>>);

impl ServerPack for Probe {
    fn manifest(&self) -> PackManifest {
        PackManifest {
            id: "probe",
            version: ENGINE_VERSION,
            engine_min: ENGINE_VERSION,
            deps: &[],
            conflicts: &[],
            namespaces: &[],
            domains: &[],
        }
    }

    fn register_blocks(&self, registry: &mut Registry) -> Result<(), String> {
        registry.register(BlockDef::solid(BLOCK, 1))?;
        Ok(())
    }

    fn append_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        catalog.append(
            r#"{"items":[{"key":"probe:gem","name":"试件","category":"material","max_stack":64}]}"#,
            r#"{"recipes":[]}"#,
        )
    }

    fn on_use_block(
        &mut self,
        world: &mut dyn PackWorld,
        _player: u64,
        at: BlockPos,
        face: u8,
    ) -> Result<Handled, String> {
        let mut seen = self.0.lock().unwrap();
        seen.used.push((at, face, world.block(at)));
        world.drop_item(GEM, 2)?;
        world.tell("probe used");
        if seen.reject {
            return Err("probe says no".into());
        }
        Ok(Handled::Consumed)
    }

    fn on_break_block(
        &mut self,
        world: &mut dyn PackWorld,
        _player: u64,
        at: BlockPos,
        block: &str,
    ) -> Result<Handled, String> {
        let mut seen = self.0.lock().unwrap();
        seen.broken.push((at, block.to_owned()));
        world.drop_item(GEM, 1)?;
        if seen.reject {
            return Err("probe says no".into());
        }
        Ok(Handled::Consumed)
    }
}

/// 存档自带物品名表（不含包里的物品），`names` 是开档时的方块表。
fn make_save(dir: &Path, names: &[&str]) -> Result<Registry> {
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
    Ok(blocks)
}

async fn start(home: &Path, packs: ServerPacks) -> Result<(Arc<AuthorityService>, LiveClient)> {
    let id = Identity::load_or_create(&home.join("id"))?;
    let mut grants = AuthorityGrants::new();
    grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, HOME)?;
    grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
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

fn probe() -> (ServerPacks, Arc<Mutex<Seen>>) {
    let seen = Arc::new(Mutex::new(Seen::default()));
    let pack = Probe(seen.clone());
    (ServerPacks::new(vec![Box::new(pack)]), seen)
}

const USE: AuthorityCommand = AuthorityCommand::Use {
    pos: AT,
    face: 2,
    hand: 0,
    look: LOOK_NONE,
    expect_chunk_rev: 0,
};

const DIG: AuthorityCommand = AuthorityCommand::Break {
    pos: AT,
    face: 2,
    expect_chunk_rev: 0,
};

/// 目标格的方块和地上各种掉落的数量。
async fn scene(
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

#[tokio::test]
async fn use_block_receives_the_cell_and_can_reject() -> Result<()> {
    let home = tempfile::tempdir()?;
    let blocks = make_save(&home.path().join("save"), &["base:stone", BLOCK])?;
    let block = blocks.lookup(BLOCK).context("block")?;
    let (packs, seen) = probe();
    let (_auth, c) = start(home.path(), packs).await?;

    seen.lock().unwrap().reject = true;
    assert!(c.submit_command(Mode::Tcp, OpId(1), &USE).await.is_err());
    assert_eq!(scene(&c, 10, &blocks).await?, (block, vec![]));

    seen.lock().unwrap().reject = false;
    c.submit_command(Mode::Tcp, OpId(2), &USE).await?;
    let got = scene(&c, 11, &blocks).await?;
    assert_eq!(got, (block, vec![(GEM.to_owned(), 2)]));
    let cell = BlockPos::new(1, 1, 0);
    let call = (cell, 2, Some(BLOCK.to_owned()));
    assert_eq!(seen.lock().unwrap().used, [call.clone(), call]);
    let (_, chat) = c.fetch_chat(Mode::Tcp, 0, 16).await?;
    let said: Vec<&str> = chat.messages.iter().map(|m| m.text.as_str()).collect();
    assert_eq!(said, ["probe says no", "probe used"]);
    Ok(())
}

#[tokio::test]
async fn break_replaces_default_drops_and_rejection_keeps_the_block() -> Result<()> {
    let home = tempfile::tempdir()?;
    let blocks = make_save(&home.path().join("save"), &["base:stone", BLOCK])?;
    let block = blocks.lookup(BLOCK).context("block")?;
    let (packs, seen) = probe();
    let (auth, c) = start(home.path(), packs).await?;

    seen.lock().unwrap().reject = true;
    assert!(c.submit_command(Mode::Tcp, OpId(1), &DIG).await.is_err());
    assert_eq!(scene(&c, 10, &blocks).await?, (block, vec![]));

    seen.lock().unwrap().reject = false;
    c.submit_command(Mode::Tcp, OpId(2), &DIG).await?;
    let got = scene(&c, 11, &blocks).await?;
    assert_eq!(got, (BlockId(0), vec![(GEM.to_owned(), 1)]));
    let call = (BlockPos::new(1, 1, 0), BLOCK.to_owned());
    assert_eq!(seen.lock().unwrap().broken, [call.clone(), call]);
    auth.save_at_boundary(&home.path().join("save"))?;
    Ok(())
}

#[tokio::test]
async fn pack_content_is_appended_and_absent_without_the_pack() -> Result<()> {
    for with in [true, false] {
        let home = tempfile::tempdir()?;
        let dir = home.path().join("save");
        make_save(&dir, &["base:stone"])?;
        let packs = if with { probe().0 } else { Default::default() };
        let (auth, c) = start(home.path(), packs).await?;
        let given = c
            .submit_server_command(Mode::Tcp, OpId(1), "/give probe:gem 1")
            .await;
        assert_eq!(auth.requirements().ordered_ids().contains(&"probe"), with);
        auth.save_at_boundary(&dir)?;
        let mut stone = Registry::new();
        stone
            .register(BlockDef::solid("base:stone", 1))
            .map_err(anyhow::Error::msg)?;
        let store = DirStore::open_readonly(&dir, &stone)?;
        let added = store.missing_blocks().iter().any(|n| n == BLOCK);
        assert_eq!(added, with, "{:?}", store.missing_blocks());
        let applied = given
            .as_ref()
            .is_ok_and(|(_, r)| r.message.starts_with("gave"));
        assert_eq!(applied, with, "{given:?}");
    }
    Ok(())
}
