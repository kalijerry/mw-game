//! 权威服务端工业终局通关端到端集成测试。
//!
//! 在真实 `mw-network` 权威服务下验证：
//! 1. 放置 `warp_gate_core`，经 `creative_source`（切至五档 2430 ≥ 1000）→ `cable_t5` 提供五档供电；
//! 2. 投入 4 个跃迁门分段与 10 个 `star_core_fuel`；
//! 3. 推进游戏时间完成 10 秒充能，发出幂等 `factory_victory:<at_ms>:<medals_csv>` 系统通知且含 `base:medal_warp_gate`；
//! 4. 四段验收和试点火各让任务书上的一条打勾；
//! 5. 存盘重启重读后继续推进游戏时间，不再重复广播 `factory_victory:`。

use anyhow::{anyhow, Context, Result};
use mw_coord::Coord;
use mw_network::{
    authority::{
        hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService,
        ChatKind, CommandPerm, LiveClient,
    },
    identity::Identity,
    trust::Trust,
    Mode, Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::{path::Path, sync::Arc};

const TICKET: [u8; 32] = [88; 32];
const AT: ChunkPos = ChunkPos::new(0, 0, 0);
const SOURCE: [Coord; 3] = [1, 1, 2];
const CABLE_T5: [Coord; 3] = [2, 1, 2];
const GATE: [Coord; 3] = [3, 1, 2];
const VICTORY_PREFIX: &str = "factory_victory:";
const WARP_MEDAL: &str = "base:medal_warp_gate";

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
        spawn: Some([0, 1, 2]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    for x in 0..6u8 {
        chunk.set(LocalPos::new(x, 0, 2), stone);
    }
    for (at, name) in [
        (SOURCE, "base:creative_source"),
        (CABLE_T5, "base:cable_t5"),
        (GATE, "base:warp_gate_core"),
    ] {
        let block = blocks.lookup(name).context(name)?;
        let [x, y, z] = at.map(|v| v as u8);
        chunk.set(LocalPos::new(x, y, z), block);
    }
    store.begin_batch();
    store.put(AT, &chunk);
    store.flush()?;
    Ok(())
}

/// 四段都验收过、试点火成功，各一条任务。
const BOOK: &str = r#"{
  "chapters": [{"id": "test:gate", "title": "跃迁门"}],
  "quests": [
    {"id": "test:checked", "chapter": "test:gate", "title": "验收", "pos": [0, 0],
      "tasks": [{"type": "signal", "key": "gate:segment_checked", "count": 4}]},
    {"id": "test:trial", "chapter": "test:gate", "title": "试点火", "pos": [2, 0],
      "tasks": [{"type": "signal", "key": "gate:trial", "count": 1}]}]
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

    async fn restart(self, dir: &Path) {
        self.auth.save_at_boundary(dir).unwrap();
        self.handle.abort();
        drop(self.client);
        drop(self.auth);
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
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

    async fn insert_gate(&self, op: u64, item: &str, count: u32) -> Result<()> {
        let cmd = AuthorityCommand::Factory {
            pos: GATE,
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

    async fn victory_notices(&self) -> Result<Vec<String>> {
        let (_, batch) = self.client.fetch_chat(Mode::Tcp, 0, 64).await?;
        Ok(batch
            .messages
            .into_iter()
            .filter(|m| m.kind == ChatKind::System && m.text.starts_with(VICTORY_PREFIX))
            .map(|m| m.text)
            .collect())
    }
}

#[tokio::test]
async fn warp_gate_victory_broadcasts_once_and_persists_across_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    std::fs::write(dir.join("quests.json"), BOOK)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = Up::start(&dir, &id).await?;
    up.ticks(4)?;

    // 将 creative_source 从默认四档切至五档（输出 2430，够跃迁门末级充能的 2000）。
    up.use_source_once(1).await?;

    let mut op = 2u64;
    for (item, count) in [
        ("warp_seg_structure", 1u32),
        ("warp_seg_power", 1),
        ("warp_seg_control", 1),
        ("warp_seg_assembly", 1),
        ("star_core_fuel", 10),
    ] {
        let give = format!("/give {item} {count}");
        up.client
            .submit_server_command(Mode::Tcp, OpId(op), &give)
            .await?;
        op += 1;
        up.insert_gate(op, item, count).await?;
        op += 1;
    }

    assert!(up.quests_done().await?.is_empty());
    // 推进 165 秒游戏时间（3,300 × 50ms），覆盖吸收、验收、试点火与充能。
    up.ticks(3_300)?;
    assert_eq!(up.quests_done().await?, ["test:checked", "test:trial"]);
    let notices = up.victory_notices().await?;
    assert_eq!(
        notices.len(),
        1,
        "expected single victory notice: {notices:?}"
    );
    let notice = &notices[0];
    let rest = notice
        .strip_prefix(VICTORY_PREFIX)
        .context("missing factory_victory prefix")?;
    let (at_raw, medals_csv) = rest.split_once(':').context("missing medals separator")?;
    let _at_ms: u64 = at_raw.parse().context("invalid victory timestamp")?;
    assert!(
        medals_csv.split(',').any(|m| m == WARP_MEDAL),
        "missing {WARP_MEDAL} in {notice}"
    );

    // 再次推进游戏时间不得重复广播。
    up.ticks(100)?;
    assert_eq!(up.victory_notices().await?.len(), 1);

    // 存盘重启后继续推进游戏时间，不得重复发出通关广播。
    up.restart(&dir).await;
    let reloaded = Up::start(&dir, &id).await?;
    reloaded.ticks(120)?;
    assert!(
        reloaded.victory_notices().await?.is_empty(),
        "restarted server must not re-broadcast factory_victory"
    );
    reloaded.handle.abort();
    Ok(())
}
