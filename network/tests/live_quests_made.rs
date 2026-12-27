//! “机器产出”任务条件：自家机器做出来的东西记进任务进度。

use anyhow::{anyhow, Context, Result};
use mw_coord::Coord;
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient, QuestSnapshot,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::{path::Path, sync::Arc};

const TICKET: [u8; 32] = [62; 32];
const AT: ChunkPos = ChunkPos::new(0, 0, 0);
/// 烧煤的发电机、中间一格电缆和粉碎机，排成一行。
const POWER: [Coord; 3] = [1, 1, 2];
const CABLE: [Coord; 3] = [2, 1, 2];
const MILL: [Coord; 3] = [3, 1, 2];

fn packs() -> Vec<mw_runtime::PackManifest> {
    let mut all = mw_packs::builtin().manifests();
    all.retain(|m| ["machine", "logistics", "structure", "power", "fluidfield"].contains(&m.id));
    all
}

fn make_save(dir: &Path, more: &[([Coord; 3], String)]) -> Result<()> {
    let mut blocks = Registry::new();
    let stone = blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let plan = mw_runtime::PackPlan { ordered: packs() };
    for stage in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        mw_packs::builtin()
            .register_blocks_at(&plan, stage, &mut blocks)
            .map_err(|e| anyhow!("{e}"))?;
    }
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), stone);
    let line = [
        (POWER, "base:generator"),
        (CABLE, "base:cable_t1"),
        (MILL, "base:crusher"),
    ];
    let line = line.map(|(at, name)| (at, name.to_owned()));
    for (at, name) in line.iter().chain(more) {
        let block = blocks.lookup(name).context(name.clone())?;
        let [x, y, z] = at.map(|v| v as u8);
        chunk.set(LocalPos::new(x, y, z), block);
    }
    store.begin_batch();
    store.put(AT, &chunk);
    store.flush()?;
    Ok(())
}

struct Up {
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

impl Up {
    async fn start(dir: &Path, id: &Identity) -> Result<Self> {
        let mut grants = AuthorityGrants::new();
        grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, AT)?;
        grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
        let mut cfg = AuthorityConfig::new(dir, grants);
        cfg.packs = packs();
        let auth = AuthorityService::open(cfg)?;
        let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
            .await?
            .with_authority(auth.clone());
        let client = LiveClient::new(server.local_addr(), Trust::Pinned(id.fingerprint()), TICKET);
        let handle = tokio::spawn(async move {
            let _ = server.run().await;
        });
        client.fetch_spawn(Mode::Tcp).await?;
        Ok(Self {
            auth,
            client,
            handle,
        })
    }

    async fn work(&self, op: u64, at: [Coord; 3], kind: u8, item: &str, count: u32) -> Result<()> {
        let cmd = AuthorityCommand::Factory {
            pos: at,
            kind,
            item: item.into(),
            count,
            expect_rev: 0,
        };
        let c = &self.client;
        c.submit_command(Mode::Tcp, OpId(op), &cmd).await?;
        Ok(())
    }

    fn ticks(&self, n: u32) -> Result<()> {
        for _ in 0..n {
            self.auth.tick()?;
        }
        Ok(())
    }

    async fn quests(&self) -> Result<QuestSnapshot> {
        Ok(self.client.quest_sync(Mode::Tcp, 0, None).await?.1)
    }
}

/// 记了几次完成；没记过为零。
fn rounds(snap: &QuestSnapshot, quest: &str) -> u64 {
    let progress = serde_json::to_value(&snap.progress).unwrap();
    progress["entries"][quest]["rounds"].as_u64().unwrap_or(0)
}

const BOOK: &str = r#"{
  "chapters": [{"id": "test:made", "title": "产出"}],
  "quests": [{"id": "test:powder", "chapter": "test:made", "title": "煤粉", "pos": [0, 0],
    "tasks": [{"type": "signal", "key": "made:powder_coal", "count": 4}]},
    {"id": "test:from_coal", "chapter": "test:made", "title": "用煤", "pos": [1, 0],
    "tasks": [{"type": "signal", "key": "made:powder_coal/coal", "count": 4}]},
    {"id": "test:from_iron", "chapter": "test:made", "title": "别的做法", "pos": [2, 0],
    "tasks": [{"type": "signal", "key": "made:powder_coal/ingot_iron", "count": 4}]}]
}"#;

#[tokio::test]
async fn what_my_machine_makes_advances_the_quest() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir, &[])?;
    std::fs::write(dir.join("quests.json"), BOOK)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = Up::start(&dir, &id).await?;
    up.ticks(2)?;
    let give = "/give coal 30";
    up.client
        .submit_server_command(Mode::Tcp, OpId(1), give)
        .await?;
    up.work(2, POWER, 1, "coal", 10).await?;
    // 读到机器的底数之后再开工。
    up.ticks(40)?;
    assert_eq!(rounds(&up.quests().await?, "test:powder"), 0);
    up.work(3, MILL, 0, "coal", 12).await?;
    up.ticks(600)?;
    let snap = up.quests().await?;
    assert_eq!(
        rounds(&snap, "test:powder"),
        1,
        "{:?}",
        serde_json::to_value(&snap.progress)
    );
    assert_eq!(rounds(&snap, "test:from_coal"), 1);
    assert_eq!(rounds(&snap, "test:from_iron"), 0);

    up.handle.abort();
    Ok(())
}

const KILN_BOOK: &str = r#"{
  "chapters": [{"id": "test:built", "title": "成形"}],
  "quests": [{"id": "test:kiln", "chapter": "test:built", "title": "窑", "pos": [0, 0],
    "tasks": [{"type": "signal", "key": "structure:formed/kiln"}]}]
}"#;

/// 照蓝图每格摆第一种方块，控制器放在 (5, 4, 5)。
fn kiln() -> Result<Vec<([Coord; 3], String)>> {
    let plan: serde_json::Value =
        serde_json::from_str(&mw_factory_host::structure_blueprints(&Registry::new())[0])?;
    let cells = plan["cells"].as_array().context("cells")?;
    let cell = |c: &serde_json::Value| {
        let at = [0, 1, 2].map(|i| c["at"][i].as_i64().unwrap() as Coord + [5, 4, 5][i]);
        let block = c["blocks"][0].as_str().context("blocks")?;
        Ok((at, block.to_owned()))
    };
    cells.iter().map(cell).collect()
}

#[tokio::test]
async fn a_formed_multiblock_advances_the_quest_once_across_restarts() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir, &kiln()?)?;
    std::fs::write(dir.join("quests.json"), KILN_BOOK)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = Up::start(&dir, &id).await?;
    // 玩家发过命令才算在场。
    let join = |op| {
        up.client
            .submit_server_command(Mode::Tcp, OpId(op), "/give coal 1")
    };
    join(1).await?;
    up.ticks(60)?;
    assert_eq!(rounds(&up.quests().await?, "test:kiln"), 1);
    up.auth.save_at_boundary(&dir)?;
    up.handle.abort();
    drop(up);
    let up = Up::start(&dir, &id).await?;
    up.client
        .submit_server_command(Mode::Tcp, OpId(2), "/give coal 1")
        .await?;
    up.ticks(60)?;
    assert_eq!(rounds(&up.quests().await?, "test:kiln"), 1);
    up.handle.abort();
    Ok(())
}
