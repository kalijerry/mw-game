//! 重核热线在权威服务端上走通：打靶、分离、稳定化各让任务书上的一条打勾，窗口带着专用页面。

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
/// 靶站；束线往 +z，热线往 -x。
const TARGET: [Coord; 3] = [8, 1, 2];
const FIXER: [Coord; 3] = [4, 1, 2];
const SOURCE: [Coord; 3] = [9, 2, 2];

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
    let mut chunks = [Chunk::default(), Chunk::default()];
    for x in 3..11u8 {
        for z in 0..3 {
            chunks[0].set(LocalPos::new(x, 0, z), stone);
        }
    }
    // 束线照玩家的样子一格格放，见 `lay_beam`。
    for (at, name) in layout().into_iter().filter(|(_, n)| !of_beam(n)) {
        let name = format!("base:{name}");
        let block = blocks.lookup(&name).context(name)?;
        let [x, y, z] = at.map(|v| v as u8);
        chunks[usize::from(z / 16)].set(LocalPos::new(x, y, z % 16), block);
    }
    store.begin_batch();
    for (z, chunk) in (0..).zip(&chunks) {
        store.put(ChunkPos::new(0, 0, z), chunk);
    }
    store.flush()?;
    Ok(())
}

/// 靶站、分离室、稳定化装置一行，电缆在上面一层，二十个加速腔凑足二百兆电子伏。
fn layout() -> Vec<([Coord; 3], &'static str)> {
    let mut all = vec![
        (TARGET, "heavy_target_station"),
        ([7, 1, 2], "transfer_tube"),
        ([6, 1, 2], "nuclide_splitter"),
        ([5, 1, 2], "transfer_tube"),
        (FIXER, "nuclide_fixer"),
        (SOURCE, "creative_source"),
    ];
    all.extend((4..=8).map(|x| ([x, 2, 2], "cable_t7")));
    let mut z = TARGET[2];
    for n in 1..=20 {
        z += 1;
        all.push(([8, 1, z], "beam_cavity"));
        if n % 3 == 0 {
            z += 1;
            all.push(([8, 1, z], "beam_quad"));
        }
    }
    // 泵组和配电柜都有三格宽，隔着束线各站一边，一台管前后各两格。
    for side in (5..=z + 2).step_by(5) {
        all.push(([10, 1, side], "plant_pump"));
        all.push(([6, 1, side], "plant_power"));
    }
    all.push(([8, 1, z + 1], "beam_source_proton"));
    all
}

/// 束线只认开服后放下的方块，或者存档里记过的。
fn of_beam(name: &str) -> bool {
    name.starts_with("beam_") || name.starts_with("plant_") || name == "heavy_target_station"
}

/// 打靶、分离、稳定化各一条任务。
const BOOK: &str = r#"{
  "chapters": [{"id": "test:hot", "title": "热线"}],
  "quests": [
    {"id": "test:a_shot", "chapter": "test:hot", "title": "打靶", "pos": [0, 0],
      "tasks": [{"type": "signal", "key": "hot_line:shot", "count": 1}]},
    {"id": "test:b_split", "chapter": "test:hot", "title": "分离", "pos": [2, 0],
      "tasks": [{"type": "signal", "key": "hot_line:split", "count": 1}]},
    {"id": "test:c_fixed", "chapter": "test:hot", "title": "稳定化", "pos": [4, 0],
      "tasks": [{"type": "signal", "key": "hot_line:fixed", "count": 1}]}]
}"#;

struct Up {
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

impl Up {
    async fn start(dir: &Path, id: &Identity) -> Result<Self> {
        let mut grants = AuthorityGrants::new();
        // 束线有二十多格长，伸到隔壁区块。
        grants.grant(hash_ticket(&TICKET), PlayerId(9), 1, AT)?;
        grants.grant(hash_ticket(&TICKET), PlayerId(9), 1, ChunkPos::new(0, 0, 1))?;
        grants.grant_commands(PlayerId(9), [CommandPerm::Give, CommandPerm::SetBlock]);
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
async fn each_step_of_the_hot_line_ticks_its_quest() -> Result<()> {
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
    for ([x, y, z], name) in layout().into_iter().filter(|(_, n)| of_beam(n)) {
        let set = format!("/setblock {x} {y} {z} base:{name}");
        up.client
            .submit_server_command(Mode::Tcp, OpId(op), &set)
            .await
            .context(set)?;
        // 每人五秒最多三十条指令，这里按这个速度发。
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        op += 1;
    }
    up.ticks(2)?;
    for (pos, item) in [
        (TARGET, "heavy_target_thin"),
        (TARGET, "light_ion_ampoule"),
        (FIXER, "neutron_capsule"),
    ] {
        let give = format!("/give {item} 1");
        up.client
            .submit_server_command(Mode::Tcp, OpId(op), &give)
            .await?;
        up.insert(op + 1, pos, item, 1).await?;
        op += 2;
    }
    assert!(up.quests_done().await?.is_empty());
    let page = up.page(TARGET).await?;
    assert_eq!(page.kind, "heavy_target_station");
    assert!(page.actions.iter().any(|a| a.key == "hot_run:2"));
    up.ticks(1_000)?;
    let done = up.quests_done().await?;
    assert_eq!(done, ["test:a_shot", "test:b_split", "test:c_fixed"]);
    up.handle.abort();
    Ok(())
}
