//! 双客户端 `MWD2` 独立服测试场地与辅助句柄。

use mw_net::{
    DropFrame, Mode, NetSession, PlayerId, PlayerPose, RemoteChunkSource, RemoteConfig,
    SessionEvent, SessionState, Trust,
};
use mw_network::authority::{
    hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm, DropFeedEvent,
};
use mw_network::{identity::Identity, Server};
use mw_save::ChunkStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, LocalPos, Registry};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) const TICKET_A: [u8; 32] = [31; 32];
pub(crate) const TICKET_B: [u8; 32] = [32; 32];

pub(crate) struct Peer {
    pub(crate) session: NetSession,
    pub(crate) drops: BTreeMap<u64, (String, u32, [Coord; 3])>,
    pub(crate) dim: String,
    pub(crate) chunk_updates: u64,
    pub(crate) active_frames: u64,
    pub(crate) saw_collect: bool,
    pub(crate) saw_dim_change: bool,
    pub(crate) spawned: u64,
    pub(crate) connected: bool,
    pub(crate) srv_ok: u64,
    pub(crate) presences: u64,
}

impl Peer {
    pub(crate) fn open(
        addr: std::net::SocketAddr,
        pin: &str,
        ticket: [u8; 32],
        reg: Arc<Registry>,
    ) -> Self {
        let (source, req_rx) = RemoteChunkSource::pair();
        let cfg = RemoteConfig {
            addr,
            trust: Trust::Pinned(pin.to_owned()),
            ticket,
            mode: Mode::Tcp,
            expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
            appearance_pack: None,
        };
        Self {
            session: NetSession::connect_with_source(cfg, reg, source, req_rx),
            drops: BTreeMap::new(),
            dim: String::new(),
            chunk_updates: 0,
            active_frames: 0,
            saw_collect: false,
            saw_dim_change: false,
            spawned: 0,
            connected: false,
            srv_ok: 0,
            presences: 0,
        }
    }

    fn apply_drop_frame(&mut self, frame: &DropFrame) {
        self.dim = frame.dim.clone();
        self.active_frames += u64::from(frame.active_moving);
        if frame.full {
            self.drops.clear();
        }
        for id in &frame.removed {
            self.drops.remove(id);
        }
        for e in &frame.upserts {
            self.drops.insert(
                e.id,
                (frame.items[e.item_slot as usize].clone(), e.count, e.pos_mm),
            );
        }
        for ev in &frame.events {
            self.saw_collect |= matches!(ev, DropFeedEvent::Collected { .. });
        }
    }

    pub(crate) fn drain(&mut self) {
        for ev in self.session.poll_events() {
            match ev {
                SessionEvent::StateChanged(SessionState::Connected { .. }) => self.connected = true,
                SessionEvent::StateChanged(SessionState::Disconnected { reason }) => {
                    panic!("unexpected disconnect: {reason}");
                }
                SessionEvent::Spawn { .. } => self.spawned += 1,
                SessionEvent::Presence { .. } => self.presences += 1,
                SessionEvent::ChunkUpdated { .. } => self.chunk_updates += 1,
                SessionEvent::Drops(f) => self.apply_drop_frame(&f),
                SessionEvent::DimensionChanged { .. } => self.saw_dim_change = true,
                SessionEvent::ServerCommandResult { ok, message, .. } => {
                    assert!(ok, "server command failed: {message}");
                    self.srv_ok += 1;
                }
                _ => {}
            }
        }
    }

    pub(crate) fn set_stand(&self, feet: [f64; 3]) {
        self.session.set_pose(Some(PlayerPose {
            feet,
            ..Default::default()
        }));
        let [x, y, z] = feet.map(|v| v.floor() as Coord);
        let c = BlockPos::new(x, y, z).chunk();
        let mut loaded = Vec::with_capacity(27);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    loaded.push(ChunkPos::new(c.x + dx, c.y + dy, c.z + dz));
                }
            }
        }
        self.session.set_loaded_chunks(loaded);
    }

    pub(crate) fn total_count(&self) -> u32 {
        self.drops.values().map(|(_, n, _)| *n).sum()
    }
}

pub(crate) fn build_save(dir: &Path, reg: &Registry) {
    let meta = mw_save::WorldMeta {
        spawn: Some([4, 2, 4]),
        ..Default::default()
    };
    let mut store = mw_save::DirStore::create(dir, reg, meta).unwrap();
    let stone = reg.lookup("base:stone").unwrap();
    let dirt = reg.lookup("base:dirt").unwrap();
    for x in 0..=1 {
        for y in 0..=1 {
            for z in 0..=1 {
                let mut chunk = Chunk::default();
                if y == 0 {
                    for lx in 0..16 {
                        for lz in 0..16 {
                            chunk.set(LocalPos::new(lx, 1, lz), stone);
                            chunk.set(LocalPos::new(lx, 14, lz), stone);
                        }
                    }
                    chunk.set(LocalPos::new(15, 15, 15), stone);
                } else if x == 0 && z == 0 {
                    chunk.set(LocalPos::new(2, 0, 2), stone);
                    chunk.set(LocalPos::new(2, 1, 2), dirt);
                } else if x == 1 && z == 1 {
                    chunk.set(LocalPos::new(0, 0, 0), dirt);
                }
                if y == 0 && x == 1 && z == 1 {
                    chunk.set(LocalPos::new(0, 15, 0), stone);
                }
                store.put(ChunkPos::new(x, y, z), &chunk);
            }
        }
    }
    store.flush().unwrap();
}

pub(crate) fn start_srv(
    rt: &tokio::runtime::Runtime,
    dir: &Path,
    id: &Identity,
) -> (
    std::net::SocketAddr,
    Arc<AuthorityService>,
    tokio::task::JoinHandle<()>,
) {
    let mut grants = AuthorityGrants::new();
    for (ticket, pid) in [(TICKET_A, PlayerId(1)), (TICKET_B, PlayerId(2))] {
        for x in 0..=1 {
            for y in 0..=1 {
                for z in 0..=1 {
                    grants
                        .grant(hash_ticket(&ticket), pid, 1, ChunkPos::new(x, y, z))
                        .unwrap();
                }
            }
        }
        grants.grant_commands(
            pid,
            [
                CommandPerm::Give,
                CommandPerm::SetBlock,
                CommandPerm::Tp,
                CommandPerm::Dim,
                CommandPerm::Creative,
            ],
        );
    }
    grants.set_host(PlayerId(1), true);
    let auth = AuthorityService::open(AuthorityConfig::new(dir, grants)).unwrap();
    let (addr, task) = rt.block_on(async {
        let server = Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Tcp, id)
            .await
            .unwrap()
            .with_authority(auth.clone());
        let addr = server.local_addr();
        auth.spawn_ticker(Duration::from_millis(50));
        let task = tokio::spawn(async move {
            let _ = server.run().await;
        });
        (addr, task)
    });
    (addr, auth, task)
}

pub(crate) fn pump_until(
    a: &mut Peer,
    b: &mut Peer,
    secs: u64,
    mut done: impl FnMut(&Peer, &Peer) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        a.drain();
        b.drain();
        if done(a, b) {
            return;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    panic!(
        "timeout; a={:?} b={:?} dim={}/{} sp={}/{} ok={}/{} pres={}/{} dimch={}/{}",
        a.drops,
        b.drops,
        a.dim,
        b.dim,
        a.spawned,
        b.spawned,
        a.srv_ok,
        b.srv_ok,
        a.presences,
        b.presences,
        a.saw_dim_change,
        b.saw_dim_change
    );
}
