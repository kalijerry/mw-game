//! 联机供电接线验证：发电/计量/停电记录/负载同步、缺料与断线/非法载荷拒收、步长无关确定性与 64 位远坐标。

use anyhow::{anyhow, Context, Result};
use mw_coord::Coord;
use mw_factory_host::{MachineWindow, PowerFeed, WindowState};
use mw_network::authority::{
    hash_ticket, AuthorityCommand, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm,
    LiveClient,
};
use mw_network::{identity::Identity, trust::Trust, Mode, Server};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::{OpId, PlayerId};
use mw_world::{BlockDef, BlockRegistry, Chunk, ChunkPos, LocalPos, Registry};
use std::{path::Path, sync::Arc};

const TICKET: [u8; 32] = [73; 32];
const BAD_TICKET: [u8; 32] = [99; 32];
const FAR_X: Coord = 5_000_000_000;
const FAR_Z: Coord = -4_200_000_000;
const GEN: [Coord; 3] = [1, 1, 2];
const METER: [Coord; 3] = [2, 1, 2];
const MILL: [Coord; 3] = [3, 1, 2];
const RECORDER: [Coord; 3] = [2, 1, 3];
const LOOSE: [Coord; 3] = [0, 1, 4];

fn packs() -> Vec<mw_runtime::PackManifest> {
    let mut all = mw_packs::builtin().manifests();
    all.retain(|m| ["machine", "logistics", "structure", "power", "fluidfield"].contains(&m.id));
    all
}

fn make_save(dir: &Path, bx: Coord, bz: Coord, with_loose: bool) -> Result<ChunkPos> {
    let mut blocks = Registry::new();
    blocks.register(BlockDef::solid("base:stone", 1)).unwrap();
    let plan = mw_runtime::PackPlan { ordered: packs() };
    for s in [
        mw_packs::BlockStage::Foundation,
        mw_packs::BlockStage::Structures,
        mw_packs::BlockStage::Tail,
    ] {
        mw_packs::builtin()
            .register_blocks_at(&plan, s, &mut blocks)
            .map_err(|e| anyhow!("{e}"))?;
    }
    let chunk_pos = ChunkPos::new(bx.div_euclid(16), 0, bz.div_euclid(16));
    let meta = WorldMeta {
        spawn: Some([bx, 0, bz]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(dir, &blocks, meta)?;
    let mut chunk = Chunk::default();
    chunk.set(
        LocalPos::new(0, 0, 0),
        blocks.lookup("base:stone").context("stone")?,
    );
    let mut put = |o: [Coord; 3], name: &'static str| -> Result<()> {
        let lp = LocalPos::new(
            (bx + o[0]).rem_euclid(16) as u8,
            o[1] as u8,
            (bz + o[2]).rem_euclid(16) as u8,
        );
        chunk.set(lp, blocks.lookup(name).context(name)?);
        Ok(())
    };
    put(GEN, "base:generator")?;
    put(METER, "base:grid_meter")?;
    put(MILL, "base:crusher")?;
    put(RECORDER, "base:outage_recorder")?;
    if with_loose {
        put(LOOSE, "base:crusher")?;
    }
    store.begin_batch();
    store.put(chunk_pos, &chunk);
    store.flush()?;
    Ok(chunk_pos)
}

struct Rig {
    _home: tempfile::TempDir,
    auth: Arc<AuthorityService>,
    client: LiveClient,
    bad: LiveClient,
    handle: tokio::task::JoinHandle<()>,
}

impl Rig {
    async fn open(bx: Coord, bz: Coord, loose: bool, tick_ms: u32) -> Result<Self> {
        let home = tempfile::tempdir()?;
        let dir = home.path().join("save");
        let chunk = make_save(&dir, bx, bz, loose)?;
        let id = Identity::load_or_create(&home.path().join("id"))?;
        let mut grants = AuthorityGrants::new();
        grants.grant(hash_ticket(&TICKET), PlayerId(7), 1, chunk)?;
        grants.grant_commands(PlayerId(7), [CommandPerm::Give]);
        let mut cfg = AuthorityConfig::new(&dir, grants);
        (cfg.packs, cfg.tick_ms) = (packs(), tick_ms);
        let auth = AuthorityService::open(cfg)?;
        let srv = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
            .await?
            .with_authority(auth.clone());
        let trust = Trust::Pinned(id.fingerprint());
        let client = LiveClient::new(srv.local_addr(), trust.clone(), TICKET);
        let bad = LiveClient::new(srv.local_addr(), trust, BAD_TICKET);
        let handle = tokio::spawn(async move {
            let _ = srv.run().await;
        });
        client.fetch_spawn(Mode::Tcp).await?;
        let rig = Self {
            _home: home,
            auth,
            client,
            bad,
            handle,
        };
        rig.ticks(2)?;
        Ok(rig)
    }

    fn ticks(&self, n: u32) -> Result<()> {
        (0..n).try_for_each(|_| self.auth.tick())
    }

    async fn give(&self, op: u64, line: &str) -> Result<()> {
        let c = &self.client;
        c.submit_server_command(Mode::Tcp, OpId(op), line).await?;
        Ok(())
    }

    async fn op(
        &self,
        id: u64,
        pos: [Coord; 3],
        kind: u8,
        item: &str,
        count: u32,
        rev: u64,
    ) -> Result<()> {
        let c = AuthorityCommand::Factory {
            pos,
            kind,
            item: item.into(),
            count,
            expect_rev: rev,
        };
        self.client.submit_command(Mode::Tcp, OpId(id), &c).await?;
        Ok(())
    }

    async fn win(&self, pos: [Coord; 3]) -> Result<(u64, MachineWindow)> {
        let (_, s) = self.client.fetch_machine(Mode::Tcp, pos).await?;
        let b = s.data.context("window bytes")?;
        Ok((
            s.revision,
            MachineWindow::decode(&b).map_err(|e| anyhow!(e))?,
        ))
    }
}

fn sum(list: &[(String, u32)]) -> u32 {
    list.iter().map(|(_, n)| *n).sum()
}

fn at(bx: Coord, bz: Coord, o: [Coord; 3]) -> [Coord; 3] {
    [bx + o[0], o[1], bz + o[2]]
}

async fn run_power(
    bx: Coord,
    bz: Coord,
    tick_ms: u32,
    splits: &[u32],
) -> Result<(u64, u64, u32, u32)> {
    let rig = Rig::open(bx, bz, false, tick_ms).await?;
    let (gen, mill) = (at(bx, bz, GEN), at(bx, bz, MILL));
    rig.give(1, "/give coal 20").await?;
    rig.op(2, gen, 1, "coal", 6, 0).await?;
    rig.op(3, mill, 0, "coal", 8, 0).await?;
    for &n in splits {
        rig.ticks(n)?;
    }
    let fuel = rig.win(gen).await?.1.generator.context("gen")?.fuel.0;
    let mw = rig.win(mill).await?.1;
    rig.handle.abort();
    Ok((fuel, mw.energy, sum(&mw.inputs), sum(&mw.outputs)))
}

#[tokio::test]
async fn live_power_sync_meter_fuel_shortage_and_loose_disconnect() -> Result<()> {
    let rig = Rig::open(0, 0, true, 50).await?;
    rig.give(1, "/give coal 64").await?;

    // 未加燃料时发电机缺燃料闲置，接通负载无电暂停，独立未接线机器为 Loose。
    let (_, gw0) = rig.win(GEN).await?;
    let fuel0 = gw0.generator.context("gen")?.fuel.0;
    assert_eq!((gw0.state, gw0.reason, fuel0), (WindowState::Idle, 11, 0));
    rig.op(2, MILL, 0, "coal", 50, 0).await?;
    rig.op(3, LOOSE, 0, "coal", 2, 0).await?;
    rig.ticks(10)?;
    let mw0 = rig.win(MILL).await?.1;
    assert_eq!((mw0.state, sum(&mw0.outputs)), (WindowState::Paused, 0));
    let lw0 = rig.win(LOOSE).await?.1;
    assert_eq!((lw0.feed, sum(&lw0.outputs)), (PowerFeed::Loose, 0));

    // 加 1 份燃料：发电出力、计量表读数与粉碎机能耗同步更新。
    rig.op(4, GEN, 1, "coal", 1, 0).await?;
    rig.ticks(40)?;
    let gw1 = rig.win(GEN).await?.1;
    let g1 = gw1.generator.context("gen")?;
    assert_eq!(gw1.state, WindowState::Running);
    assert!(g1.output.0 > 0 && g1.fuel.0 > 0);
    let m1 = rig.win(METER).await?.1.meter.context("meter")?;
    assert!(m1.power > 0 || m1.health.demand > 0);
    assert!(rig.win(MILL).await?.1.energy > 0);

    // 负载仍在运转时耗尽单份燃料：发电机回到缺燃料闲置，停电记录仪记下停摆事件。
    let mut exhausted = false;
    for _ in 0..40 {
        rig.ticks(100)?;
        let gw2 = rig.win(GEN).await?.1;
        if gw2.generator.context("gen")?.fuel.0 == 0 {
            assert_eq!((gw2.state, gw2.reason), (WindowState::Idle, 11));
            exhausted = true;
            break;
        }
    }
    assert!(exhausted, "single coal fuel should exhaust under load");
    let outages = rig.win(RECORDER).await?.1.outages.context("outages")?;
    assert!(!outages.is_empty() && outages[0].pos == MILL);
    rig.handle.abort();
    Ok(())
}

#[tokio::test]
async fn live_power_rejects_bad_ticket_payloads_and_stale_revision() -> Result<()> {
    let rig = Rig::open(0, 0, false, 50).await?;
    rig.give(1, "/give coal 8").await?;
    rig.give(2, "/give stone 4").await?;
    assert!(rig.bad.fetch_machine(Mode::Tcp, GEN).await.is_err());

    rig.op(3, GEN, 1, "coal", 2, 0).await?;
    let (rev, gw) = rig.win(GEN).await?;
    let fuel0 = gw.generator.context("gen")?.fuel.0;
    assert!(fuel0 > 0);
    for (id, pos, kind, item, n, exp) in [
        (4, MILL, 1, "coal", 1, 0),
        (5, GEN, 1, "stone", 1, 0),
        (6, GEN, 1, "coal", 0, 0),
        (7, GEN, 1, "coal", 1, rev + 99),
        (8, GEN, 99, "coal", 1, 0),
    ] {
        assert!(rig.op(id, pos, kind, item, n, exp).await.is_err());
    }
    let (rev1, gw1) = rig.win(GEN).await?;
    let fuel1 = gw1.generator.as_ref().context("gen")?.fuel.0;
    assert_eq!((rev1, fuel1), (rev, fuel0));
    let enc = gw1.encode();
    assert!(MachineWindow::decode(&enc[..enc.len() - 1]).is_err());
    let mut bad = enc;
    bad.push(0xAA);
    assert!(MachineWindow::decode(&bad).is_err());
    rig.handle.abort();
    Ok(())
}

#[tokio::test]
async fn live_power_clock_step_size_determinism() -> Result<()> {
    let base = run_power(0, 0, 50, &[200]).await?;
    assert!(base.1 > 0 && base.3 > 0);
    assert_eq!(run_power(0, 0, 50, &[40, 60, 100]).await?, base);
    assert_eq!(run_power(0, 0, 20, &[500]).await?, base);
    assert_eq!(run_power(0, 0, 100, &[100]).await?, base);
    Ok(())
}

#[tokio::test]
async fn live_power_far_64bit_coord_determinism() -> Result<()> {
    assert!(i32::try_from(FAR_X).is_err() && i32::try_from(FAR_Z).is_err());
    let near = run_power(0, 0, 50, &[160]).await?;
    let far = run_power(FAR_X, FAR_Z, 50, &[160]).await?;
    assert!(far.1 > 0 && far.3 > 0);
    assert_eq!(far, near);
    Ok(())
}
