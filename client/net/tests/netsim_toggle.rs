//! 端到端弱网模拟开关测试：真实服务端与真实 `NetSession`（QUIC 与 TCP）。
//!
//! 验证开启 250ms / 3% 丢包后本会话延迟读数升高、关闭后恢复；另一位直连玩家不受影响。

use mw_net::{
    netsim::{Config, Control, Line},
    Mode, NetSession, PackRequirements, PlayerId, RemoteChunkSource, RemoteConfig, SessionEvent,
    SessionState, Transport, Trust, ENGINE_VERSION,
};
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService},
    identity::Identity,
    Server,
};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_world::{BlockDef, BlockId, Chunk, ChunkPos, LocalPos, Registry};
use std::{
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};

struct TestServer {
    addr: SocketAddr,
    pin: String,
    reg: Arc<Registry>,
    tickets: [[u8; 32]; 2],
    _rt: tokio::runtime::Runtime,
    _tmp: tempfile::TempDir,
}

impl TestServer {
    fn start() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let save = tmp.path().join("world");
        let mut reg = Registry::new();
        reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        let pos = ChunkPos::new(0, 0, 0);
        let mut store = DirStore::create(&save, &reg, WorldMeta::default()).unwrap();
        let mut chunk = Chunk::default();
        chunk.set(LocalPos::new(0, 0, 0), BlockId(1));
        store.put(pos, &chunk);
        store.flush().unwrap();
        let reg = Arc::new(reg);
        let tickets = [[11u8; 32], [22u8; 32]];
        let mut grants = AuthorityGrants::new();
        grants
            .grant(hash_ticket(&tickets[0]), PlayerId(1), 1, pos)
            .unwrap();
        grants
            .grant(hash_ticket(&tickets[1]), PlayerId(2), 1, pos)
            .unwrap();
        let auth = AuthorityService::open(AuthorityConfig::new(&save, grants)).unwrap();
        let id = Identity::load_or_create(&tmp.path().join("id")).unwrap();
        let pin = id.fingerprint();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let addr = rt.block_on(async {
            let server = Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Auto, &id)
                .await
                .unwrap()
                .with_authority(auth.clone());
            let addr = server.local_addr();
            tokio::spawn(server.run());
            auth.spawn_ticker(Duration::from_millis(50));
            addr
        });
        Self {
            addr,
            pin,
            reg,
            tickets,
            _rt: rt,
            _tmp: tmp,
        }
    }

    fn connect(&self, ticket: [u8; 32], mode: Mode, netsim: Option<Control>) -> NetSession {
        let cfg = RemoteConfig {
            addr: self.addr,
            trust: Trust::Pinned(self.pin.clone()),
            ticket,
            mode,
            expected_packs: PackRequirements::empty(ENGINE_VERSION),
            appearance_pack: None,
        };
        let (source, req_rx) = RemoteChunkSource::pair();
        NetSession::connect_with_source_and_netsim(cfg, self.reg.clone(), source, req_rx, netsim)
    }
}

fn wait_rtt(
    session: &NetSession,
    want_transport: Transport,
    timeout: Duration,
    predicate: impl Fn(u32) -> bool,
) -> u32 {
    let deadline = Instant::now() + timeout;
    let mut last = None;
    while Instant::now() < deadline {
        for ev in session.poll_events() {
            if let SessionEvent::StateChanged(SessionState::Connected { transport, rtt_ms }) = ev {
                last = Some((transport, rtt_ms));
                if transport == want_transport && predicate(rtt_ms) {
                    return rtt_ms;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("未在超时内看到预期 RTT（最后一次：{last:?}）");
}

fn check_mode(server: &TestServer, mode: Mode, want: Transport) {
    let ctrl = Control::default();
    let victim = server.connect(server.tickets[0], mode, Some(ctrl.clone()));
    let bystander = server.connect(server.tickets[1], mode, None);

    // 初始关闭：直连往返应远低于 100ms，且未接入转发代理。
    let base_rtt = wait_rtt(&victim, want, Duration::from_secs(5), |rtt| rtt < 100);
    assert!(!victim.netsim_routed(), "{mode:?} 关闭时不应创建转发代理");
    let _ = wait_rtt(&bystander, want, Duration::from_secs(5), |rtt| rtt < 100);
    assert!(base_rtt < 100);

    // 开启 250ms / 3% 丢包：延迟读数随之升高，而直连旁观者不受影响。
    ctrl.set(Config {
        enabled: true,
        line: Line {
            rtt_ms: 250,
            loss: 0.03,
            server_up_mbps: 0.0,
            client_up_mbps: 0.0,
        },
    });
    let high_rtt = wait_rtt(&victim, want, Duration::from_secs(8), |rtt| rtt >= 180);
    assert!(victim.netsim_routed(), "{mode:?} 开启后应接入转发代理");
    assert!(high_rtt >= 180);
    bystander.notify_netsim_changed();
    let other_rtt = wait_rtt(&bystander, want, Duration::from_secs(5), |rtt| rtt < 100);
    assert!(other_rtt < 100, "其他直连玩家不应受模拟影响");

    // 关闭模拟：延迟读数恢复到直连水平。
    ctrl.set(Config::default());
    victim.notify_netsim_changed();
    let recovered = wait_rtt(&victim, want, Duration::from_secs(8), |rtt| rtt < 100);
    assert!(recovered < 100);
}

#[test]
fn netsim_toggle_affects_only_own_quic_and_tcp_connections() {
    let server = TestServer::start();
    check_mode(&server, Mode::Quic, Transport::Quic);
    check_mode(&server, Mode::Tcp, Transport::Tcp);
}
