//! 致密核多步链在权威服务端上走通：慢压一个坯、烧出一枚储能核让任务书打勾，窗口带着专用页面。

use anyhow::{anyhow, Context, Result};
use mw_coord::Coord;
use mw_factory_host::MachineWindow;
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        CommandPerm, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_packs::SitePage;
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::{path::Path, sync::Arc};

const TICKET: [u8; 32] = [89; 32];
const AT: ChunkPos = ChunkPos::new(0, 0, 0);
/// 分级压机，旁边一座去应力炉；约束烧结炉。
const PRESS: [Coord; 3] = [9, 4, 2];
const FURNACE: [Coord; 3] = [7, 4, 2];
/// 两台设备共用的电源。
const SOURCE: [Coord; 3] = [8, 4, 2];

fn packs() -> Vec<mw_runtime::PackManifest> {
    let mut all = mw_packs::builtin().manifests();
    all.retain(|m| {
        [
            "machine",
            "logistics",
            "structure",
            "power",
            "fluidfield",
            "endgame",
        ]
        .contains(&m.id)
    });
    all
}

fn make_save(dir: &Path) -> Result<()> {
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
        spawn: Some([7, 1, 0]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    for x in 3..11u8 {
        for z in 0..3 {
            chunk.set(LocalPos::new(x, 0, z), stone);
        }
    }
    for (at, name) in layout() {
        let name = format!("base:{name}");
        let block = blocks.lookup(&name).context(name)?;
        let [x, y, z] = at.map(|v| v as u8);
        chunk.set(LocalPos::new(x, y, z), block);
    }
    store.begin_batch();
    store.put(AT, &chunk);
    store.flush()?;
    Ok(())
}

/// 空冷器经顶上的冷却水管接到烧结炉；五档电缆从底下把两台设备连起来。
fn layout() -> Vec<([Coord; 3], &'static str)> {
    let mut all = vec![
        (PRESS, "dense_press"),
        ([10, 4, 2], "relief_oven"),
        (FURNACE, "constraint_furnace"),
        (SOURCE, "creative_source"),
        ([4, 4, 2], "air_cooler_bank_t4"),
        ([4, 3, 2], "cable_t4"),
        ([4, 3, 1], "creative_source"),
    ];
    all.extend((4..=7).map(|x| ([x, 5, 2], "cooling_water_main")));
    all.extend((7..=9).map(|x| ([x, 3, 2], "cable_t5")));
    all
}

/// 压好一个坯、烧出一枚储能核、一次就过，各一条任务；裂坯那条不该动。
const BOOK: &str = r#"{
  "chapters": [{"id": "test:dense", "title": "致密核"}],
  "quests": [
    {"id": "test:a_slow", "chapter": "test:dense", "title": "慢压", "pos": [0, 0],
      "tasks": [{"type": "signal", "key": "dense:slow", "count": 1}]},
    {"id": "test:b_storage", "chapter": "test:dense", "title": "储能向", "pos": [2, 0],
      "tasks": [{"type": "signal", "key": "dense:storage", "count": 1}]},
    {"id": "test:c_clean", "chapter": "test:dense", "title": "一次就过", "pos": [4, 0],
      "tasks": [{"type": "signal", "key": "dense:clean", "count": 1}]},
    {"id": "test:d_cracked", "chapter": "test:dense", "title": "裂坯", "pos": [6, 0],
      "tasks": [{"type": "signal", "key": "dense:cracked", "count": 1}]}]
}"#;

struct Up {
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

impl Up {
    async fn start(dir: &Path, id: &Identity) -> Result<Self> {
        let mut grants = AuthorityGrants::new();
        grants.grant(hash_ticket(&TICKET), PlayerId(9), 1, AT)?;
        grants.grant_commands(PlayerId(9), [CommandPerm::Give]);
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

    fn ticks(&self, n: u32) -> Result<()> {
        for _ in 0..n {
            self.auth.tick()?;
        }
        Ok(())
    }

    async fn use_source_once(&self, op: u64) -> Result<()> {
        let cmd = AuthorityCommand::Factory {
            pos: SOURCE,
            kind: 5,
            item: "use".into(),
            count: 1,
            expect_rev: 0,
        };
        if let Err(e) = self.client.submit_command(Mode::Tcp, OpId(op), &cmd).await {
            let chat = self.client.fetch_chat(Mode::Tcp, 0, 32).await.ok();
            return Err(anyhow!("Factory Use(SOURCE) failed: {e:?}; chat={chat:?}"));
        }
        Ok(())
    }

    async fn insert(&self, op: u64, pos: [Coord; 3], item: &str, count: u32) -> Result<()> {
        let cmd = AuthorityCommand::Factory {
            pos,
            kind: 0,
            item: item.into(),
            count,
            expect_rev: 0,
        };
        self.client
            .submit_command(Mode::Tcp, OpId(op), &cmd)
            .await?;
        Ok(())
    }

    /// 机器窗口里附的专用页面。
    async fn page(&self, at: [Coord; 3]) -> Result<SitePage> {
        let snap = self.client.fetch_machine(Mode::Tcp, at).await?.1;
        let data = snap.data.context("没有窗口")?;
        let window = MachineWindow::decode(&data).map_err(|e| anyhow!("{e:?}"))?;
        SitePage::decode(&window.page).map_err(|e| anyhow!("{e:?}"))
    }

    /// 完成过的任务。
    async fn quests_done(&self) -> Result<Vec<String>> {
        let snap = self.client.quest_sync(Mode::Tcp, 0, None).await?.1;
        let progress = serde_json::to_value(&snap.progress)?;
        let entries = progress["entries"].as_object().cloned().unwrap_or_default();
        Ok(entries
            .into_iter()
            .filter(|(id, e)| id.starts_with("test:") && e["rounds"].as_u64() == Some(1))
            .map(|(id, _)| id)
            .collect())
    }
}

#[tokio::test]
async fn a_blank_and_a_core_tick_their_quests() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    std::fs::write(dir.join("quests.json"), BOOK)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = Up::start(&dir, &id).await?;
    up.ticks(4)?;
    // 电缆是五档，创造电源从四档切一次才接得上。
    up.use_source_once(1).await?;
    let mut op = 2u64;
    for (at, item, n) in [
        (PRESS, "clean_iron", 1_000),
        (PRESS, "powder_sleeve", 1),
        (FURNACE, "dense_blank_coal", 1),
    ] {
        let give = format!("/give {item} {n}");
        up.client
            .submit_server_command(Mode::Tcp, OpId(op), &give)
            .await?;
        up.insert(op + 1, at, item, n)
            .await
            .with_context(|| item.to_owned())?;
        op += 2;
    }
    up.ticks(100)?;
    assert!(up.quests_done().await?.is_empty());
    let page = up.page(PRESS).await?;
    assert_eq!(page.kind, "dense_press");
    assert!(page.actions.iter().any(|a| a.key == "dense_pace"));
    let page = up.page(FURNACE).await?;
    assert_eq!(page.kind, "constraint_furnace");
    let state = page.rows.iter().find(|r| r.0 == "endgame_state");
    let running = mw_packs::SiteValue::Key("running".into());
    assert_eq!(state.map(|r| &r.1), Some(&running), "{page:?}");
    // 一根五档电缆只够先供烧结炉：烧结二百四十秒，压制连退火二百九十秒，前后脚走。
    up.ticks(11_500)?;
    let press = up.page(PRESS).await?;
    let done = up.quests_done().await?;
    assert_eq!(
        done,
        ["test:a_slow", "test:b_storage", "test:c_clean"],
        "{:?}",
        press.rows
    );
    up.handle.abort();
    Ok(())
}
