//! 联机铁路：真实连接给车站放车和货、设线路，客户端读到列车在走，货到对面卸下，重开后车还在。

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
const HOME: [Coord; 3] = [2, 1, 2];
const FAR: [Coord; 3] = [28, 1, 2];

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

    /// 客户端这一刻看到的列车：车头位置（毫米）和车厢数。
    async fn train(&self) -> Result<Option<(u64, usize)>> {
        let marks = self.client.fetch_pipe_cargo(Mode::Tcp, HOME).await?;
        Ok(marks.trains.first().map(|t| (t.head, t.cars.len())))
    }

    async fn gravel_at_far(&self) -> Result<u32> {
        let (_, snap) = self.client.fetch_machine(Mode::Tcp, FAR).await?;
        let bytes = snap.data.context("对面没有车站")?;
        let w = MachineWindow::decode(&bytes).map_err(|e| anyhow!(e))?;
        let gravel = w.outputs.iter().filter(|(k, _)| k.ends_with("gravel"));
        Ok(gravel.map(|&(_, n)| n).sum())
    }
}

#[tokio::test]
async fn a_remote_player_runs_a_freight_line() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    make_save(&dir)?;
    let id = Identity::load_or_create(&home.path().join("id"))?;
    let up = Up::start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    up.auth.stage(|s| {
        for x in HOME[0] - 2..=FAR[0] + 2 {
            s.put([x, HOME[1], HOME[2] + 1], "rail_track:east")?;
        }
        s.put(HOME, "rail_station")?;
        s.put(FAR, "rail_station")?;
        s.put([HOME[0] + 1, HOME[1], HOME[2] - 1], "rail_chute")?;
        s.put([FAR[0] - 1, FAR[1], FAR[2] - 1], "rail_tippler")?;
        s.beats(20)
    })?;

    let gives = [
        "rail_loco_steam 1",
        "rail_wagon_bulk 2",
        "coal 64",
        "gravel 600",
    ];
    for (op, what) in (1..).zip(gives) {
        let line = format!("/give {what}");
        up.client
            .submit_server_command(Mode::Tcp, OpId(op), &line)
            .await?;
    }
    up.command(10, 6, "rline:5", 1).await?;
    up.command(11, 0, "rail_loco_steam", 1).await?;
    up.command(12, 0, "rail_wagon_bulk", 2).await?;
    up.command(13, 0, "coal", 64).await?;
    up.command(14, 0, "gravel", 600).await?;
    // 对面的站在伸手范围外，线路号和本站的水在服务端直接设。
    up.auth.stage(|s| {
        let state = s.factory()?;
        let far = mw_world::BlockPos::new(FAR[0], FAR[1], FAR[2]);
        anyhow::ensure!(state.set_rail(far, mw_factory_host::RailSetting::Line(5)));
        let water = state.industry.shop.fluid_id("water").context("没有水")?;
        let at = mw_world::BlockPos::new(HOME[0], HOME[1], HOME[2]);
        let poured = state.industry.with_machine(at, |station| {
            station.tanks_in[0].write().unwrap().fill(water, 16_000)
        });
        anyhow::ensure!(matches!(poured, Some(Ok(16_000))), "加不上水");
        Ok(())
    })?;

    let mut seen = Vec::new();
    for _ in 0..120 {
        up.auth.stage(|s| s.beats(20))?;
        if let Some(t) = up.train().await? {
            seen.push(t);
        }
        if up.gravel_at_far().await? == 600 {
            break;
        }
    }
    assert_eq!(up.gravel_at_far().await?, 600, "货没到对面: {seen:?}");
    let heads: std::collections::BTreeSet<_> = seen.iter().map(|t| t.0).collect();
    assert!(heads.len() > 2, "客户端看到车头在动: {seen:?}");
    assert!(seen.iter().all(|t| t.1 == 2), "{seen:?}");

    up.auth.save_at_boundary(&dir)?;
    up.stop().await;
    let up = Up::start(&dir, &id).await?;
    up.client.fetch_spawn(Mode::Tcp).await?;
    up.auth.stage(|s| s.beats(40))?;
    assert_eq!(up.train().await?.map(|t| t.1), Some(2), "重开后车还在");
    assert_eq!(up.gravel_at_far().await?, 600);
    up.stop().await;
    Ok(())
}
