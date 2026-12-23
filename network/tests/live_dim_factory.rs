//! 各维度的工厂线走同一个游戏时钟：同坐标各摆一台带电粉碎机，玩家待在哪个维度、何时换维
//! 都不改变结果；存档重开后两边仍然一致。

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
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, Chunk, ChunkPos, LocalPos, Registry};
use std::{path::Path, sync::Arc};

const TICKET: [u8; 32] = [63; 32];
const AT: ChunkPos = ChunkPos::new(0, 0, 0);
/// 烧煤的发电机、电缆和粉碎机排成一行。
const POWER: [Coord; 3] = [1, 1, 2];
const CABLE: [Coord; 3] = [2, 1, 2];
const MILL: [Coord; 3] = [3, 1, 2];
const MAIN: &str = "base:overworld";
const DEEP: &str = "expedition:deep";

fn packs() -> Vec<mw_runtime::PackManifest> {
    let mut all = mw_packs::builtin().manifests();
    all.retain(|m| ["machine", "logistics", "structure", "power", "fluidfield"].contains(&m.id));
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
    let records = [
        ("dimensions", DEEP),
        ("dim.expedition-deep.generator.version", "1"),
        ("dim.expedition-deep.generator.preset", "standard"),
        ("dim.expedition-deep.spawn", "0 0 0"),
    ]
    .map(|(k, v)| (k.to_owned(), v.to_owned()));
    let meta = WorldMeta {
        spawn: Some([0, 0, 0]),
        records: records.into_iter().collect(),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(0, 0, 0), stone);
    store.begin_batch();
    store.put(AT, &chunk);
    store.in_dimension("expedition-deep", |s| s.put(AT, &chunk));
    store.flush()?;
    Ok(())
}

struct Up {
    auth: Arc<AuthorityService>,
    client: LiveClient,
    handle: tokio::task::JoinHandle<()>,
    op: u64,
}

impl Up {
    async fn start(dir: &Path, id: &Identity, op: u64) -> Result<Self> {
        let mut grants = AuthorityGrants::new();
        grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, AT)?;
        grants.grant_commands(
            PlayerId(7),
            [CommandPerm::Give, CommandPerm::Dim, CommandPerm::SetBlock],
        );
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
            op,
        })
    }

    async fn crash(self) {
        self.handle.abort();
        drop(self.client);
        drop(self.auth);
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    }

    fn ticks(&self, n: u32) -> Result<()> {
        for _ in 0..n {
            self.auth.tick()?;
        }
        Ok(())
    }

    async fn say(&mut self, line: &str) -> Result<()> {
        self.op += 1;
        self.client
            .submit_server_command(Mode::Tcp, OpId(self.op), line)
            .await
            .with_context(|| line.to_owned())?;
        Ok(())
    }

    async fn go(&mut self, dim: &str) -> Result<()> {
        self.say(&format!("/dim {dim}")).await?;
        self.client.fetch_spawn(Mode::Tcp).await?;
        Ok(())
    }

    /// 在当前维度摆好机器。
    async fn place(&mut self) -> Result<()> {
        for ([x, y, z], name) in [
            (POWER, "base:generator"),
            (CABLE, "base:cable_t1"),
            (MILL, "base:crusher"),
        ] {
            self.say(&format!("/setblock {x} {y} {z} {name}")).await?;
        }
        Ok(())
    }

    /// 给当前维度的发电机加煤（`kind` 1），给粉碎机放料（0）。
    async fn load(&mut self) -> Result<()> {
        for (pos, kind, count) in [(POWER, 1, 10), (MILL, 0, 6)] {
            let (_, snap) = self.client.fetch_machine(Mode::Tcp, pos).await?;
            let bytes = snap.data.with_context(|| format!("没有机器 {pos:?}"))?;
            let rev = MachineWindow::decode(&bytes).map_err(|e| anyhow!(e))?.rev;
            self.op += 1;
            let cmd = AuthorityCommand::Factory {
                pos,
                kind,
                item: "coal".into(),
                count,
                expect_rev: rev,
            };
            self.client
                .submit_command(Mode::Tcp, OpId(self.op), &cmd)
                .await
                .with_context(|| format!("load {pos:?}"))?;
        }
        Ok(())
    }

    /// 当前维度里粉碎机与发电机的窗口。工厂域修订随命令次数走，不参与比较。
    async fn read(&self) -> Result<[MachineWindow; 2]> {
        let mut out = Vec::new();
        for pos in [MILL, POWER] {
            let (_, snap) = self.client.fetch_machine(Mode::Tcp, pos).await?;
            let bytes = snap.data.with_context(|| format!("没有机器 {pos:?}"))?;
            let mut window = MachineWindow::decode(&bytes).map_err(|e| anyhow!(e))?;
            window.rev = 0;
            out.push(window);
        }
        out.try_into().map_err(|_| anyhow!("两台机器"))
    }

    /// 先后读主维度与深层维度，停在主维度。进深层维度后走一拍，让它的区块重新登记。
    async fn both(&mut self) -> Result<[[MachineWindow; 2]; 2]> {
        self.go(DEEP).await?;
        self.ticks(1)?;
        let deep = self.read().await.context("读深层")?;
        self.go(MAIN).await?;
        Ok([self.read().await.context("读主维度")?, deep])
    }
}

/// 两边同一时刻装好料，再按 `plan`（待在哪个维度、走几拍）推进。
async fn play(dir: &Path, id: &Identity, plan: &[(&str, u32)]) -> Result<Up> {
    make_save(dir)?;
    let mut up = Up::start(dir, id, 0).await?;
    up.ticks(2)?;
    up.say("/give coal 40").await?;
    up.go(DEEP).await?;
    up.place().await?;
    up.go(MAIN).await?;
    up.place().await?;
    // 走一拍让工厂认出机器，之后两边在同一拍里装料。
    up.ticks(1)?;
    up.go(DEEP).await?;
    up.load().await?;
    up.go(MAIN).await?;
    up.load().await?;
    for &(dim, n) in plan {
        up.go(dim).await?;
        up.ticks(n)?;
    }
    Ok(up)
}

#[tokio::test]
async fn industry_in_every_dimension_follows_one_clock_across_switches_and_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let id = Identity::load_or_create(&home.path().join("id"))?;

    // 基准：一直待在主维度，深层维度没人。
    let mut up = play(&home.path().join("stay"), &id, &[(MAIN, 200)]).await?;
    let reference = up.both().await?;
    let reference_next = up.both().await?;
    up.crash().await;
    assert!(
        reference[1][0].outputs.iter().any(|(_, n)| *n > 0),
        "没人的维度也在生产：{:?}",
        reference[1]
    );
    assert_eq!(reference[0], reference[1], "同样的布置、同样的拍数");

    // 来回换维，结果不变。
    let dir = home.path().join("switch");
    let plan = [(DEEP, 7), (MAIN, 53), (DEEP, 40), (MAIN, 1), (DEEP, 99)];
    let mut up = play(&dir, &id, &plan).await?;
    let before = up.both().await?;
    assert_eq!(before, reference);

    // 存档重开：两个维度各自读回，之后继续同步。
    up.auth.save_at_boundary(&dir)?;
    let op = up.op;
    up.crash().await;
    let mut up = Up::start(&dir, &id, op).await?;
    assert_eq!(up.both().await?, reference_next, "重开后接着原来的进度");
    up.ticks(60)?;
    let [main, deep] = up.both().await?;
    assert_eq!(main, deep);
    up.handle.abort();
    Ok(())
}
