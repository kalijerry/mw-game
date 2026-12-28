//! 联机大件运输：真实连接给发运场放料和车、客户端看页面，件到就位座，重开后还在。

use anyhow::{anyhow, Context, Result};
use mw_coord::Coord;
use mw_factory_host::{MachineWindow, JOBS};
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

const TICKET: [u8; 32] = [64; 32];
const HOME: [Coord; 3] = [2, 1, 2];
const PAD: [Coord; 3] = [22, 1, 2];

fn packs() -> Vec<mw_runtime::PackManifest> {
    mw_packs::builtin().manifests()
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
        spawn: Some([0, 0, 0]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut floor = Chunk::default();
    floor.set(LocalPos::new(0, 0, 0), stone);
    store.begin_batch();
    // 授权范围里的区块都要有：测试世界没有地形生成器。
    for x in -3..=4 {
        for (y, z) in (-3..=3).flat_map(|y| (-3..=3).map(move |z| (y, z))) {
            let at = ChunkPos::new(x, y, z);
            store.put(at, &floor);
        }
    }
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
        for x in -1..=2 {
            let at = ChunkPos::new(x, 0, 0);
            grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, at)?;
        }
        grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
        let mut cfg = AuthorityConfig::new(dir, grants);
        cfg.packs = packs();
        let auth = AuthorityService::open(cfg)?;
        let server = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, id)
            .await?
            .with_authority(auth.clone());
        let pinned = Trust::Pinned(id.fingerprint());
        let client = LiveClient::new(server.local_addr(), pinned, TICKET);
        let handle = tokio::spawn(async move {
            let _ = server.run().await;
        });
        Ok(Self {
            auth,
            client,
            handle,
        })
    }

    async fn stop(self) {
        self.handle.abort();
        drop(self.client);
        drop(self.auth);
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    }

    async fn command(&self, op: u64, kind: u8, item: &str, count: u32) -> Result<()> {
        let cmd = AuthorityCommand::Factory {
            pos: HOME,
            kind,
            item: item.into(),
            count,
            expect_rev: 0,
        };
        let c = &self.client;
        c.submit_command(Mode::Tcp, OpId(op), &cmd)
            .await
            .with_context(|| item.to_string())?;
        Ok(())
    }

    /// 客户端打开 `at` 处机器窗口。
    async fn window(&self, at: [Coord; 3]) -> Result<MachineWindow> {
        let (_, snap) = self.client.fetch_machine(Mode::Tcp, at).await?;
        let bytes = snap.data.context("这里没有机器")?;
        MachineWindow::decode(&bytes).map_err(|e| anyhow!(e))
    }

    async fn banks_at_pad(&self) -> Result<u32> {
        let out = self.window(PAD).await?.outputs;
        let banks = out.iter().filter(|(k, _)| k.ends_with("transformer_t4"));
        Ok(banks.map(|&(_, n)| n).sum())
    }
}

#[tokio::test]
async fn a_remote_player_ships_a_transformer_bank() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = Up::start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    up.auth.stage(|s| {
        for x in HOME[0] + 1..PAD[0] {
            for z in 0..3 {
                // 下面是空的，要用钢桥面才托得住。
                s.put([x, HOME[1], HOME[2] + z], "haul_deck")?;
            }
        }
        s.put(HOME, "haul_yard")?;
        s.put(PAD, "haul_pad")?;
        s.put([PAD[0], PAD[1], PAD[2] + 6], "haul_crane_heavy")?;
        s.beats(20)
    })?;

    let loads = JOBS[0].inputs.iter().copied();
    let mut op = 0;
    for (key, n) in loads.chain([("haul_flatbed", 1)]) {
        op += 1;
        let line = format!("/give {key} {n}");
        up.client
            .submit_server_command(Mode::Tcp, OpId(op), &line)
            .await?;
        up.command(100 + op, 0, key, n).await?;
    }
    up.auth.stage(|s| s.beats(40))?;
    let page = up.window(HOME).await?.page;
    assert!(!page.is_empty(), "发运场窗口带页面");
    for _ in 0..30 {
        up.auth.stage(|s| s.beats(100))?;
        if up.banks_at_pad().await? == 4 {
            break;
        }
    }
    assert_eq!(up.banks_at_pad().await?, 4);

    up.auth.save_at_boundary(&dir)?;
    up.stop().await;
    let up = Up::start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    up.auth.stage(|s| s.beats(40))?;
    assert_eq!(up.banks_at_pad().await?, 4, "重开后货还在");
    up.stop().await;
    Ok(())
}
