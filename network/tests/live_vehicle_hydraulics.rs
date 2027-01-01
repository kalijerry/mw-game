//! 独服加载带水的船。两个真实客户端跨传输核对遥测，观察者掉线重连，停服读档后继续排水。
mod garage;
#[allow(dead_code)]
mod support;

use anyhow::{anyhow, Context, Result};
use mw_fleet::{
    decode_note, BallastControl, BlockUpdate, Catalog, Fleet, Heading, SpaceKey, Spaces, Tune,
    VehicleAsk, VehicleView, BALLAST, CORE, HATCH, PHYSICS_HZ, PUMP,
};
use mw_network::{
    authority::{hash_ticket, AuthorityGrants, LiveClient, PlayerMove, PlayerPose},
    identity::Identity,
    netsim,
    trust::Trust,
    Mode, Transport,
};
use mw_save::DirStore;
use mw_session::PlayerId;
use mw_space_store::SaveLedger;
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, Registry, World};
use std::{net::SocketAddr, path::Path};
use support::life::{start_with, A, P};

const OBSERVER: [u8; 32] = [61; 32];
const RTT_MS: u32 = 80;
const POWER: f32 = 64.0;
const DRAIN: BallastControl = BallastControl::Flow(-0.3125);
// 泵额定流量 1.5 格³/秒。水下以 5/8 流量灌半秒，出水后以 5/16 流量排水。
const FILLED: f32 = 1.5 * 0.625 * 0.5;
const DRY_MASS: f32 = 22.0 * 0.55 + 0.5 + 0.75 + 0.5 + 1.0;

/// 组装 3×3×3 空心船，顶面驾驶座、底面泵、两侧压载格和可通向中央空舱的舱口。
fn seed(dir: &Path) -> Result<(Registry, SpaceKey)> {
    let mut blocks = garage::blocks()?;
    for name in [BALLAST, PUMP, HATCH] {
        blocks
            .register(BlockDef::solid(name, 1))
            .map_err(|e| anyhow!(e))?;
    }
    let mut water = BlockDef::solid("base:water", 1);
    (water.solid, water.liquid) = (false, true);
    let water = blocks.register(water).map_err(|e| anyhow!(e))?;
    let catalog = Catalog::read(&blocks, blocks.len(), |_| false);
    // 避开船台原有小车的轮子，排水不应受到撞击或断裂干扰。
    let core = BlockPos::new(4, 8, 8);
    let mut world = World::new();
    world.insert_chunk(core.chunk(), Chunk::default());
    for x in -1..=1 {
        for y in -2..=0 {
            for z in -1..=1 {
                let name = match [x, y, z] {
                    [0, 0, 0] => CORE,
                    [0, -1, 0] => continue,
                    [0, -2, 0] => PUMP,
                    [-1, -1, 0] => BALLAST,
                    [1, -1, 0] => HATCH,
                    _ => "base:planks",
                };
                let pos = BlockPos::new(core.x + x, core.y + y, core.z + z);
                world.set_block(pos, blocks.lookup(name).context("缺船体方块")?);
            }
        }
    }
    let mut spaces = Spaces::new();
    let mut fleet = Fleet::new(Tune::default());
    let (key, moved) = fleet.launch(
        &mut world,
        &mut spaces,
        &catalog,
        (core, Heading::North),
        &|_, _| false,
    )?;
    assert_eq!(moved.len(), 26);
    world.insert_chunk(core.chunk(), Chunk::filled(water));
    assert!(fleet.supply_pumps(key, POWER));
    assert!(fleet.set_ballast(key, BallastControl::Flow(0.625)));
    for ms in (0..=500).step_by(50) {
        fleet.step(&world, &mut spaces, &catalog, ms);
    }
    let filled = fleet.ballast_status(key).context("注水时船被冻结")?;
    assert_eq!((filled.volume, filled.mass), (FILLED, FILLED));
    assert!(fleet.set_hatch(key, BlockPos::new(1, -1, 0), true));
    assert!(fleet.set_ballast(key, DRAIN));
    // 换到独服的干船台。造船台预灌的半秒不计入新世界时钟。
    garage::write_save(dir, &blocks, [12, 4, 9], &[], None)?;
    fleet.write_notes_at(&mut spaces, 0, "");
    let mut store = DirStore::open(dir, &blocks)?;
    spaces.save(&mut store, &mut SaveLedger::default(), &blocks)?;
    Ok((blocks, key))
}

async fn join(client: &LiveClient, mode: Mode, transport: Transport) -> Result<(u64, PlayerPose)> {
    let (used, init) = client.update_presence(mode, PlayerMove::default()).await?;
    assert_eq!(used, transport);
    client
        .update_presence(
            mode,
            PlayerMove {
                lease: init.lease,
                sequence: 1,
                pose: Some(init.pose),
            },
        )
        .await?;
    Ok((init.lease, init.pose))
}

async fn observer(addr: SocketAddr, id: &Identity) -> Result<(LiveClient, netsim::Proxy, u64)> {
    let link = netsim::udp(
        addr,
        netsim::Line {
            rtt_ms: RTT_MS,
            ..Default::default()
        },
    )
    .await?;
    let client = LiveClient::new(link.addr, Trust::Pinned(id.fingerprint()), OBSERVER);
    let (lease, _) = join(&client, Mode::Quic, Transport::Quic).await?;
    Ok((client, link, lease))
}

/// 每次查询都要整船，验证刚重连的客户端不依赖先前收到的方块页。
async fn compare(tcp: &LiveClient, quic: &LiveClient, key: SpaceKey) -> Result<(u64, VehicleView)> {
    let (a, b) = (tcp.vehicles(), quic.vehicles());
    let ask = VehicleAsk::default();
    let (mut left, right) = tokio::try_join!(a.fetch(Mode::Tcp, &ask), b.fetch(Mode::Quic, &ask))?;
    assert_eq!((&left.dim, left.now_ms), (&right.dim, right.now_ms));
    assert_eq!(left.vehicles, right.vehicles);
    assert_eq!(left.vehicles.len(), 1);
    let view = left.vehicles.pop().context("船不在视野内")?;
    assert_eq!(view.key, key.0);
    assert_eq!(view.core, Some([0; 3]));
    let Some(BlockUpdate::Page {
        after: None,
        last: true,
        blocks,
        ..
    }) = &view.blocks
    else {
        anyhow::bail!("缺船体全量快照");
    };
    assert_eq!(blocks.cells.len(), 26);
    for (at, name) in [
        ([-1, -1, 0], BALLAST),
        ([0, -2, 0], PUMP),
        ([1, -1, 0], HATCH),
    ] {
        let (_, index) = blocks
            .cells
            .iter()
            .find(|(p, _)| *p == at)
            .context("缺液压部件")?;
        assert_eq!(blocks.names[usize::from(*index)], name);
    }
    let telemetry = view.telemetry.context("船仍在冻结，未参与物理求解")?;
    assert!(!telemetry.asleep);
    let mass = DRY_MASS + remaining(left.now_ms);
    assert!(
        (telemetry.mass - mass).abs() <= 0.051,
        "{telemetry:?}，预期质量 {mass}"
    );
    Ok((left.now_ms, view))
}

fn remaining(ms: u64) -> f32 {
    // 120 Hz，每个物理步恰好排 1/256 格³。按实际边界时刻计入存档前补跑的拍数。
    FILLED - (ms * PHYSICS_HZ / 1000) as f32 / 256.0
}

fn inspect(dir: &Path, blocks: &Registry, ms: u64, view: &VehicleView) -> Result<()> {
    let mut store = DirStore::open_readonly(dir, blocks)?;
    let (spaces, _, missing) = Spaces::load(&mut store, blocks)?;
    assert!(missing.is_empty(), "{missing:?}");
    let space = spaces.get(SpaceKey(view.key)).context("独服存档丢船")?;
    let note = decode_note(space.note())
        .map_err(|e| anyhow!(e))?
        .context("载具记录丢失")?;
    assert_eq!(note.time_ms, Some(ms));
    assert_eq!(note.pose.at, view.pose.at);
    assert_eq!(note.pose.turn, view.pose.turn);
    let memory = note.memory.hydraulics.context("液压状态丢失")?;
    assert_eq!(memory.control(), DRAIN);
    assert_eq!(memory.available(), POWER);
    assert_eq!(memory.open_hatches(), &[[1, -1, 0]]);
    let status = memory.status();
    let expected = remaining(ms);
    assert!(expected > 0.0 && expected < FILLED);
    assert_eq!((status.volume, status.mass), (expected, expected));
    assert_eq!(status.capacity, 1.0);
    assert!((status.flow + 1.5 * 0.3125).abs() < 1e-6);
    assert_eq!(status.used_power, status.requested_power);
    assert!(status.used_power > 0.0);
    eprintln!(
        "独服 {ms} ms，压载 {status:?}，舱口 {:?}，双端总质量 {:?}，位置 {:?}",
        memory.open_hatches(),
        view.telemetry.map(|t| t.mass),
        view.pose.at
    );
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn live_pumps_survive_observer_reconnect_and_server_restart() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("yard");
    let id = Identity::load_or_create(&home.path().join("server-id"))?;
    let (blocks, key) = seed(&dir)?;
    let mut saved_ms = 0;
    for boot in 1..=2 {
        let mut grants = AuthorityGrants::new();
        for c in garage::chunks() {
            grants.grant(hash_ticket(&A), PlayerId(P), 1, c)?;
            grants.grant(hash_ticket(&OBSERVER), PlayerId(P + 1), 1, c)?;
        }
        let (up, addr) = start_with(&dir, &id, grants, |cfg| cfg.tick_ms = 50).await?;
        let ((primary, pose), (guest, link, lease)) = tokio::try_join!(
            join(&up.client, Mode::Tcp, Transport::Tcp),
            observer(addr, &id),
        )?;
        up.auth.tick()?;
        let (first_ms, first) = compare(&up.client, &guest, key).await?;
        assert_eq!(first_ms, saved_ms + 50);
        guest
            .update_presence(
                Mode::Quic,
                PlayerMove {
                    lease,
                    sequence: 2,
                    pose: None,
                },
            )
            .await?;
        drop((guest, link));
        for _ in 0..5 {
            up.auth.tick()?;
        }
        // 观察者重新握手时，直连端继续上报当前位置，维持真实在场租约。
        let keep = PlayerMove {
            lease: primary,
            sequence: 2,
            pose: Some(pose),
        };
        let (_, (guest, link, _)) = tokio::try_join!(
            up.client.update_presence(Mode::Tcp, keep),
            observer(addr, &id)
        )?;
        up.auth.save_at_boundary(&dir)?;
        let (ms, last) = compare(&up.client, &guest, key).await?;
        assert!(ms >= first_ms + 250);
        assert_ne!(last.pose.at, first.pose.at);
        assert!(last.telemetry.unwrap().mass < first.telemetry.unwrap().mass);
        assert!(link.server_bytes() > 0);
        eprintln!(
            "第 {boot} 次开服，TCP 与 QUIC 双端一致，观察者重连 RTT {RTT_MS} ms，下行 {} 字节",
            link.server_bytes()
        );
        drop((guest, link, up.client));
        up.handle.abort();
        let _ = up.handle.await;
        up.auth.close();
        drop(up.auth);
        inspect(&dir, &blocks, ms, &last)?;
        saved_ms = ms;
    }
    Ok(())
}
