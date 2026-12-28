//! 大船过慢线路：十一万格分段收全，改一格只多收几十字节，两边对得上。
//! 线路往返 250 毫秒、丢包 3%，QUIC 和 TCP 各走一遍。
//!
//! 挖放这一半用一千多格的船：现在的车队还不让改超过上限的载具（放开上限见 #5882）。
//! 十一万格分段途中有改动的情形在 `mw-fleet` 的 `block_sync` 里核对。
mod garage;
mod support;

use anyhow::{ensure, Context, Result};
use garage::{blocks, make_save, Me, FLOOR};
use mw_coord::Coord;
use mw_fleet::{Catalog, Fleet, Playback, SpaceKey, Spaces, Tune};
use mw_network::{
    authority::{LiveClient, PlayerPose},
    identity::Identity,
    netsim,
    trust::Trust,
    Mode, Server,
};
use mw_save::{DirStore, Writer};
use mw_space_store::SaveLedger;
use mw_world::{BlockId, BlockPos, BlockRegistry, AIR};
use std::path::Path;
use std::time::{Duration, Instant};
use support::life::A;

const SHIP: SpaceKey = SpaceKey(0);
/// 离出生点两格，够得着。
const AT: [f64; 3] = [14.0, (FLOOR + 1) as f64, 0.0];

/// 600×19×40 的船：四层甲板加两面船帮，十一万格。
fn hull() -> Vec<[Coord; 3]> {
    let mut out = Vec::new();
    for x in 0..600 {
        for y in 0..19 {
            for z in 0..40 {
                if y % 6 == 0 || z == 0 || z == 39 {
                    out.push([x, y, z]);
                }
            }
        }
    }
    out
}

/// 8×10×16 的实心块，1280 格，停得进场地。
fn lump() -> Vec<[Coord; 3]> {
    let rows = (0..8).flat_map(|x| (0..10).map(move |y| (x, y)));
    rows.flat_map(|(x, y)| (0..20).map(move |z| [x, y, z]))
        .collect()
}

/// 一辆停着的载具的附加数据：朝北，不动。
fn note() -> Vec<u8> {
    let mut w = Writer::new();
    w.str("vehicle").u8(2).u8(0);
    let turn = [0.0, 0.0, 0.0, 1.0];
    for v in AT.iter().chain(&turn).chain(&[0.0; 6]) {
        w.u64(v.to_bits());
    }
    w.u64(0).str("");
    w.u32(0).u32(0).u32(0).u8(1).u8(0);
    w.u32(0).u32(0).bytes(&[]);
    w.finish()
}

fn add_ship(dir: &Path, shape: &[[Coord; 3]]) -> Result<()> {
    let blocks = blocks()?;
    let plank = blocks.lookup("base:planks").context("planks")?;
    // 有核心才算一辆车，没有的停稳后会当残骸放回地面。
    let core = blocks.lookup("base:vehicle_core").context("core")?;
    let cells: Vec<(BlockPos, BlockId)> = shape
        .iter()
        .map(|&[x, y, z]| {
            let id = if [x, y, z] == [1, 0, 1] { core } else { plank };
            (BlockPos::new(x, y, z), id)
        })
        .collect();
    let mut spaces = Spaces::new();
    spaces.restore(SHIP, &cells, note());
    let mut store = DirStore::open(dir, &blocks)?;
    spaces.save(&mut store, &mut SaveLedger::default(), &blocks)?;
    Ok(())
}

/// 客户端手里的那一份。
struct Mirror {
    fleet: Fleet,
    spaces: Spaces,
    playback: Playback,
    catalog: Catalog,
}

impl Mirror {
    /// 问一次收一次，返回有没有带方块。
    async fn round(&mut self, client: &LiveClient, mode: Mode) -> Result<bool> {
        let frame = client.vehicles().fetch(mode, &self.playback.ask()).await;
        let frame = frame.context("问载具")?;
        let blocks = blocks()?;
        let find = |n: &str| blocks.lookup(n);
        self.playback.take(
            &mut self.fleet,
            &mut self.spaces,
            &self.catalog,
            &frame,
            &find,
        );
        Ok(frame.vehicles.iter().any(|v| v.blocks.is_some()))
    }

    fn len(&self) -> usize {
        self.spaces.get(SHIP).map_or(0, |s| s.cells().len())
    }

    fn empty_at(&self, [x, y, z]: [Coord; 3]) -> bool {
        let space = self.spaces.get(SHIP);
        space.is_some_and(|s| s.get(BlockPos::new(x, y, z)) == AIR)
    }
}

/// 服务端、存档里的一艘船，和隔着慢线路问它的客户端。
struct Sea {
    me: Me,
    /// 人站的地方。慢线路上收得久，要不时报一下，三秒多没动静服务端就当掉线了。
    feet: PlayerPose,
    far: LiveClient,
    mirror: Mirror,
    serving: tokio::task::JoinHandle<Result<()>>,
    proxy: netsim::Proxy,
    _home: tempfile::TempDir,
}

impl Sea {
    async fn open(mode: Mode, shape: &[[Coord; 3]]) -> Result<Self> {
        let home = tempfile::tempdir()?;
        let dir = home.path().join("save");
        make_save(&dir)?;
        add_ship(&dir, shape)?;
        let id = Identity::load_or_create(&home.path().join("id"))?;
        let mut me = Me::join(&dir, &id, 1).await?;
        let feet = me.stand(PlayerPose::default()).await?;
        let side = Server::bind("127.0.0.1:0".parse()?, Mode::Auto, &id)
            .await?
            .with_authority(me.up.auth.clone());
        let server = side.local_addr();
        let serving = tokio::spawn(async move { side.run().await.map_err(anyhow::Error::from) });
        let line = netsim::Line {
            rtt_ms: 250,
            loss: 0.03,
            server_up_mbps: 0.0,
            client_up_mbps: 0.0,
        };
        let proxy = match mode {
            Mode::Tcp => netsim::tcp(server, line).await?,
            _ => netsim::udp(server, line).await?,
        };
        let far = LiveClient::new(proxy.addr, Trust::Pinned(id.fingerprint()), A);
        let registry = blocks()?;
        let mirror = Mirror {
            fleet: Fleet::new(Tune::default()),
            spaces: Spaces::new(),
            playback: Playback::default(),
            catalog: Catalog::read(&registry, registry.len(), |_| false),
        };
        Ok(Self {
            me,
            feet,
            far,
            mirror,
            serving,
            proxy,
            _home: home,
        })
    }

    async fn round(&mut self, mode: Mode) -> Result<bool> {
        self.feet = self.me.stand(self.feet).await?;
        self.mirror.round(&self.far, mode).await
    }

    fn received(&self) -> u64 {
        self.far.session().traffic().peek("vehicles").received
    }

    /// 从头收到整船到手，返回问了几次。
    async fn fill(&mut self, mode: Mode) -> Result<usize> {
        let mut rounds = 0;
        while self.mirror.playback.known().is_empty() {
            self.round(mode).await?;
            rounds += 1;
            ensure!(rounds < 60, "收不全");
        }
        Ok(rounds)
    }

    fn close(self) {
        self.serving.abort();
        self.me.up.handle.abort();
        drop(self.proxy);
    }
}

async fn whole(mode: Mode) -> Result<()> {
    let shape = hull();
    let mut sea = Sea::open(mode, &shape).await?;
    let start = Instant::now();
    let rounds = sea.fill(mode).await?;
    println!(
        "{mode:?}：整船 {} 格 {rounds} 段 {} 字节 {:?}",
        shape.len(),
        sea.received(),
        start.elapsed()
    );
    ensure!(rounds > 1 && sea.mirror.len() == shape.len());
    ensure!(!sea.round(mode).await?, "没变还带着方块");
    sea.close();
    Ok(())
}

async fn edits(mode: Mode) -> Result<()> {
    let shape = lump();
    let mut sea = Sea::open(mode, &shape).await?;
    sea.fill(mode).await?;
    // 周围加载齐了车才醒，冻着的车改不了。
    sea.me.ticks(40)?;
    sea.round(mode).await?;
    sea.round(mode).await?;
    let before = sea.received();
    sea.round(mode).await?;
    let idle = sea.received() - before;
    let at = [0, 0, 9];
    sea.me.edit(SHIP.0, at, 6, None).await.context("挖")?;
    sea.me.ticks(1)?;
    let (before, start) = (sea.received(), Instant::now());
    ensure!(sea.round(mode).await?, "改了没带方块");
    let one = sea.received() - before;
    ensure!(sea.mirror.empty_at(at) && sea.mirror.len() == shape.len() - 1);
    println!(
        "{mode:?}：{} 格不变一次 {idle} 字节，改一格一次 {one} 字节 {:?}",
        shape.len(),
        start.elapsed()
    );
    ensure!(one.abs_diff(idle) < 64, "改一格多了 {one} - {idle} 字节");
    sea.close();
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn big_ships_cross_a_weak_line() -> Result<()> {
    for mode in [Mode::Quic, Mode::Tcp] {
        tokio::time::timeout(Duration::from_secs(120), whole(mode)).await??;
        tokio::time::timeout(Duration::from_secs(120), edits(mode)).await??;
    }
    Ok(())
}
