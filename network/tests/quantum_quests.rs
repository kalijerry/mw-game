//! 量子机在权威服务端上走通：校准、算完一道配比题让任务书打勾，窗口带着专用页面，配比卡取得出来。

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

const TICKET: [u8; 32] = [88; 32];
const AT: ChunkPos = ChunkPos::new(0, 0, 0);
/// 专用求解柜；下面两级制冷和一个芯片座。
const CABINET: [Coord; 3] = [8, 4, 2];
const SOURCE: [Coord; 3] = [8, 6, 2];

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

/// 求解柜的塔，左边是空冷器和冷水机组：空冷器不用水，机组经一格冷管把冷水送到柜子。
fn layout() -> Vec<([Coord; 3], &'static str)> {
    vec![
        (CABINET, "quantum_annealer"),
        ([8, 3, 2], "dilution_stage"),
        ([8, 2, 2], "dilution_stage"),
        ([8, 1, 2], "chip_mount"),
        ([8, 5, 2], "cable_t7"),
        (SOURCE, "creative_source"),
        ([7, 4, 2], "cold_pipe"),
        ([6, 4, 2], "chiller_water_t4"),
        ([4, 4, 2], "air_cooler_bank_t4"),
        ([4, 5, 2], "cooling_water_pipe"),
        ([5, 5, 2], "cooling_water_pipe"),
        ([6, 5, 2], "cooling_water_pipe"),
        ([6, 3, 2], "cable_t4"),
        ([6, 3, 1], "creative_source"),
        ([4, 3, 2], "cable_t4"),
        ([4, 3, 1], "creative_source"),
    ]
}

/// 校准、算完一道配比题、由专用柜算完，各一条任务。
const BOOK: &str = r#"{
  "chapters": [{"id": "test:quantum", "title": "量子机"}],
  "quests": [
    {"id": "test:a_calibrated", "chapter": "test:quantum", "title": "校准", "pos": [0, 0],
      "tasks": [{"type": "signal", "key": "quantum:calibrated", "count": 1}]},
    {"id": "test:b_ratio", "chapter": "test:quantum", "title": "配比", "pos": [2, 0],
      "tasks": [{"type": "signal", "key": "quantum:ratio", "count": 1}]},
    {"id": "test:c_special", "chapter": "test:quantum", "title": "专用机", "pos": [4, 0],
      "tasks": [{"type": "signal", "key": "quantum:special", "count": 1}]}]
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
async fn a_solved_problem_ticks_its_quests_and_leaves_cards() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    std::fs::write(dir.join("quests.json"), BOOK)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = Up::start(&dir, &id).await?;
    up.ticks(4)?;
    // 电缆是七档，创造电源从四档切三次才接得上。
    for op in 1..=3 {
        up.use_source_once(op).await?;
    }
    let mut op = 4u64;
    for (item, n) in [("qubit_odd", 4), ("helium3_charge", 2), ("problem_tape", 1)] {
        let give = format!("/give {item} {n}");
        up.client
            .submit_server_command(Mode::Tcp, OpId(op), &give)
            .await?;
        up.insert(op + 1, CABINET, item, n).await?;
        op += 2;
    }
    up.ticks(100)?;
    assert!(up.quests_done().await?.is_empty());
    let page = up.page(CABINET).await?;
    assert_eq!(page.kind, "quantum_annealer");
    let state = page.rows.iter().find(|r| r.0 == "endgame_state");
    assert_eq!(
        state.map(|r| &r.1),
        Some(&mw_packs::SiteValue::Key("q_calibrating".into())),
        "{page:?}"
    );
    assert!(page.actions.iter().any(|a| a.key == "quantum_task:1"));
    // 校准三十秒，再算三百六十秒。
    up.ticks(8_000)?;
    let done = up.quests_done().await?;
    assert_eq!(
        done,
        ["test:a_calibrated", "test:b_ratio", "test:c_special"]
    );
    let page = up.page(CABINET).await?;
    assert!(page
        .actions
        .iter()
        .all(|a| !a.key.starts_with("quantum_task:")));
    up.handle.abort();
    Ok(())
}
