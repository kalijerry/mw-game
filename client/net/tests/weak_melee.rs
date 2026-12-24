//! 弱网（默认 250ms 往返、1% 丢包）下量近战命中率。
//! 手动运行：
//! `cargo test --manifest-path client/Cargo.toml --locked -p mw-net --test weak_melee -- --ignored --nocapture`
//! `WEAK_RTT`、`WEAK_LOSS`、`WEAK_SECS` 改线路和时长，`WEAK_TCP=1` 走 TCP。
use mw_net::{
    Mode, NetSession, PlayerPose, RemoteChunkSource, RemoteConfig, SessionCmd, SessionEvent, Trust,
};
use mw_network::{
    authority::{AuthorityConfig, AuthorityGrants, AuthorityService},
    identity::Identity,
    netsim, Server,
};
use mw_play::VoxelGame;
use mw_scene::voxel::models::Models;
use mw_world::{BlockPos, Coord};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

const TICKET: [u8; 32] = [7; 32];
/// 只管下召唤指令的第二个玩家。指令会卡住发它的客户端几秒，不能由被测的那个发。
const HELPER: [u8; 32] = [8; 32];
/// 客户端的挥击间隔（按 60 帧每秒数整帧）。
const SWING: Duration = Duration::from_millis(416);

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

#[test]
#[ignore = "手动弱网测量"]
fn melee_hit_rate_on_a_weak_line() {
    let line = netsim::Line {
        rtt_ms: env("WEAK_RTT", 250),
        loss: env("WEAK_LOSS", 0.01),
        server_up_mbps: 30.0,
        client_up_mbps: 30.0,
    };
    let tcp = env("WEAK_TCP", 0) != 0;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    let spawn = mw_network::authority::create_world(&dir, 2026).unwrap();
    let [x, y, z] = spawn.map(|v| v as Coord);
    let near = [-1, 0, 1].map(|dy| BlockPos::new(x, y + dy, z).chunk());
    let mut grants = AuthorityGrants::for_owner(&TICKET, "me", near.into()).unwrap();
    let helper = mw_session::PlayerId(2);
    grants
        .grant(
            mw_network::authority::hash_ticket(&HELPER),
            helper,
            1,
            near[0],
        )
        .unwrap();
    grants.set_host(helper, true);
    let auth = AuthorityService::open(AuthorityConfig::from_saved(&dir, grants)).unwrap();
    let probe = RemoteChunkSource::pair().0;
    let packs = mw_play::pack_config_from_requirements(auth.requirements()).unwrap();
    let game = VoxelGame::open_remote(
        &Models::default(),
        probe,
        glam::Vec3::ZERO,
        Default::default(),
        packs,
    )
    .unwrap();
    let id = Identity::load_or_create(&tmp.path().join("id")).unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let (direct, proxy) = rt.block_on(async {
        let server = Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Auto, &id)
            .await
            .unwrap()
            .with_authority(auth.clone());
        let addr = server.local_addr();
        tokio::spawn(server.run());
        auth.spawn_ticker(Duration::from_millis(50));
        let proxy = match tcp {
            true => netsim::tcp(addr, line).await.unwrap(),
            false => netsim::udp(addr, line).await.unwrap(),
        };
        (addr, proxy)
    });
    let cfg = RemoteConfig {
        expected_packs: auth.requirements().clone(),
        appearance_pack: None,
        addr: proxy.addr,
        trust: Trust::Pinned(id.fingerprint()),
        ticket: TICKET,
        mode: if tcp { Mode::Tcp } else { Mode::Quic },
    };
    let (helper_source, helper_requests) = RemoteChunkSource::pair();
    let helper = NetSession::connect_with_source(
        RemoteConfig {
            addr: direct,
            ticket: HELPER,
            ..cfg.clone()
        },
        game.registry_arc(),
        helper_source,
        helper_requests,
    );
    let (source, requests) = RemoteChunkSource::pair();
    let session = NetSession::connect_with_source(cfg, game.registry_arc(), source, requests);
    session.set_loaded_chunks(near.to_vec());

    let mut feet = None;
    let mut actors: BTreeMap<u64, (String, [Coord; 3])> = BTreeMap::new();
    let (mut sent, mut hit, mut missed, mut dropped) = (0u32, 0u32, 0u32, 0u32);
    let mut swings = std::collections::BTreeSet::new();
    let start = Instant::now();
    let mut seen_at = start;
    let mut at_swing = BTreeMap::new();
    let mut moved = 0u32;
    let (mut last_swing, mut last_summon) = (start, None::<Instant>);
    while start.elapsed() < Duration::from_secs(env("WEAK_SECS", 90)) {
        for ev in session.poll_events() {
            match ev {
                SessionEvent::Spawn { feet: at } => feet = Some(at),
                SessionEvent::Wildlife(v) => {
                    seen_at = Instant::now();
                    actors = v
                        .actors
                        .into_iter()
                        .map(|a| (a.id, (a.kind, a.pos_mm)))
                        .collect();
                }
                SessionEvent::CommandAck { prediction, .. } if swings.contains(&prediction) => {
                    hit += 1
                }
                SessionEvent::CommandErr {
                    prediction,
                    failure,
                    error,
                    ..
                } if swings.contains(&prediction) => match failure {
                    mw_net::CommandFailure::NotSent => dropped += 1,
                    _ => {
                        let (dist, age) = at_swing[&prediction];
                        eprintln!(
                            "ERR {failure:?} {error}（本机看距离 {dist:.1}，画面旧 {age} ms）"
                        );
                        missed += 1;
                    }
                },
                SessionEvent::Presence {
                    correction: Some(c),
                    ..
                } => {
                    // 被击退或拉回：照服务端的位置站，否则服务端量距离的起点和本机不一样。
                    feet = Some(c.pose.feet);
                    moved += 1;
                }
                SessionEvent::Died { .. } => {
                    session.send(SessionCmd::Respawn);
                }
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(8));
        for ev in helper.poll_events() {
            if let SessionEvent::ServerCommandResult {
                ok: false, message, ..
            } = ev
            {
                eprintln!("HELPER {message}");
            }
        }
        let Some(at) = feet else {
            continue;
        };
        session.set_pose(Some(PlayerPose {
            feet: at,
            ..Default::default()
        }));
        let target: Option<(u64, f64)> = actors
            .iter()
            .filter(|(_, (kind, _))| kind.starts_with("base:mob_"))
            .map(|(&id, (_, p))| {
                let d = (0..3).map(|k| (p[k] as f64 / 1000. - at[k]).powi(2));
                (id, d.sum::<f64>().sqrt())
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        match target {
            Some((id, dist)) if dist <= 4.5 && last_swing.elapsed() >= SWING => {
                last_swing = Instant::now();
                if let Some(key) = session.send(SessionCmd::Attack {
                    actor_id: id,
                    seen: actors.get(&id).map(|a| a.1),
                }) {
                    swings.insert(key);
                    at_swing.insert(key, (dist, seen_at.elapsed().as_millis()));
                    sent += 1;
                }
            }
            _ if target.is_none_or(|(_, d)| d > 4.5)
                && last_summon.is_none_or(|t| t.elapsed() > Duration::from_millis(1500)) =>
            {
                last_summon = Some(Instant::now());
                helper.send_server_command(format!(
                    "/summon base:mob_wanderer {} {} {} persistent",
                    at[0],
                    at[1],
                    at[2] - 2.0
                ));
            }
            _ => {}
        }
    }
    println!(
        "{} 往返 {} ms、丢包 {}：挥击 {sent} 次，命中 {hit}，被拒 {missed}，排队丢弃 {dropped}，被挪位置 {moved}",
        if tcp { "TCP" } else { "QUIC" },
        line.rtt_ms,
        line.loss
    );
    session.disconnect();
    helper.disconnect();
}
