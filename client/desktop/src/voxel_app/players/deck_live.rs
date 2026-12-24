//! 两个真实客户端连一台真实服务端：两边都看到熔星炉的环，一人走上去，另一人看着他跟着环转；
//! 他在环上挖一格、补上、再挖开，另一人看得到，服务端没存盘就重开也还在。
mod plant;
mod rig;
mod site;
mod trunk;
mod walk;

use super::*;
use mw_net::Mode;
use mw_network::authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_network::{identity::Identity, Server};
use mw_player::{FrameInput, MoveInput};
use mw_world::{coord, BlockId, ChunkPos, AIR};
use rig::{area, Client, DT};
use site::build;
use std::path::Path;
use walk::{dig_out, fetch, strayed, told};
mod dig_and_fill_ops;
use dig_and_fill_ops::dig_and_fill;
use dig_and_fill_ops::scan;
use dig_and_fill_ops::wait;

/// 两边一起按真实时间推进，直到 `done`。
fn run(
    pair: &mut [Client; 2],
    what: &str,
    seconds: u64,
    input: impl Fn(&mut Client) -> FrameInput,
    mut done: impl FnMut(&mut [Client; 2]) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(seconds);
    while !done(pair) {
        let state = pair.each_ref().map(|c| {
            let me = c.game.player();
            (me.body.pos, c.game.deck_pose(), c.corrections)
        });
        assert!(Instant::now() < end, "等不到：{what}；{state:?}");
        let next = Instant::now() + Duration::from_secs_f32(DT);
        let walk = input(&mut pair[0]);
        pair[0].frame(&walk);
        pair[1].frame(&FrameInput::default());
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
}

/// 只有一个人时的推进。
fn run_one(c: &mut Client, what: &str, seconds: u64, mut done: impl FnMut(&mut Client) -> bool) {
    let end = Instant::now() + Duration::from_secs(seconds);
    while !done(c) {
        assert!(
            Instant::now() < end,
            "等不到：{what}；{:?}",
            c.game.player().body.pos
        );
        c.frame(&FrameInput::default());
        std::thread::sleep(Duration::from_secs_f32(DT));
    }
}

fn still(_: &mut Client) -> FrameInput {
    FrameInput::default()
}

/// 一台真实服务端。
struct Host {
    auth: std::sync::Arc<AuthorityService>,
    rt: tokio::runtime::Runtime,
    addr: std::net::SocketAddr,
    id: Identity,
}

impl Host {
    fn open(home: &Path) -> Self {
        let mut access = String::from("revision 1\nallow 1 give\nallow 1 tp\n");
        // 3 号只在开场搭熔星炉时进服。
        access.push_str("allow 3 setblock\nallow 3 creative\n");
        for me in [1, 2, 3] {
            let ticket = hash_ticket(&[me; 32]).map(|b| format!("{b:02x}")).concat();
            for ChunkPos { x, y, z } in area() {
                access.push_str(&format!("{ticket} {me} 1 {x} {y} {z}\n"));
            }
        }
        let list = home.join("access");
        std::fs::write(&list, access).unwrap();
        let grants = AuthorityGrants::from_access_file(&list).unwrap().1;
        let cfg = AuthorityConfig::from_saved(home.join("save"), grants);
        let auth = AuthorityService::open(cfg).unwrap();
        let id = Identity::load_or_create(&home.join("id")).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let bind = Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Tcp, &id);
        let server = rt.block_on(bind).unwrap().with_authority(auth.clone());
        let addr = server.local_addr();
        rt.spawn(server.run());
        let inside = rt.enter();
        auth.spawn_ticker(Duration::from_millis(50));
        drop(inside);
        Self { auth, rt, addr, id }
    }

    /// 两个人进服，都看到环。
    fn join(&self) -> [Client; 2] {
        let mut pair = [1, 2].map(|me| Client::join(&self.auth, self.addr, &self.id, me));
        run(&mut pair, "两边都看到环", 120, still, |pair| {
            pair.iter()
                .all(|c| c.game.remote_ready() && c.game.ring_landing().is_some())
        });
        pair
    }
}

#[test]
fn two_players_walk_and_build_on_the_turning_ring() {
    let home = tempfile::tempdir().unwrap();
    build(home.path());
    let host = Host::open(home.path());
    let mut pair = host.join();

    // 一直朝北走，踏上环为止。
    let north = |c: &mut Client| {
        c.game.player_mut().look.yaw = 0.0;
        FrameInput {
            movement: MoveInput {
                forward: 1.0,
                ..Default::default()
            },
            ..Default::default()
        }
    };
    run(&mut pair, "走上环", 60, north, |pair| {
        pair[0].game.deck_pose().is_some()
    });

    // 站着不动：至少十秒，并且被环带走 8 格。一直在环上，服务端没有往回拉。
    let first = pair[0].game.player().body.pos;
    let before = pair[0].corrections;
    let start = Instant::now();
    // 另一人看到他站的格子偏了多少，和两边的环各转到哪差了多少，分开记。
    let (mut off, mut apart) = (0.0f32, 0.0f32);
    let (mut seen, mut close, mut frames) = (0usize, 0usize, 0usize);
    run(&mut pair, "站着被环带走", 60, still, |pair| {
        let on = pair[0].game.deck_pose().expect("从环上掉下来了");
        let spot = |c: &Client| c.game.deck_point(on.space, on.feet).unwrap();
        let gap = spot(&pair[0]).distance(spot(&pair[1])) as f32;
        let far = strayed(pair);
        // 他停在哪已经报到另一人那里才开始计。
        let settled = told(&pair[1]).is_some_and(|at| at.distance(on.feet.into()) < 0.01);
        if frames > 0 || settled && far.is_some_and(|d| d < 0.1) {
            frames += 1;
            apart = apart.max(gap);
            close += usize::from(gap < 2.0);
            seen += usize::from(far.is_some());
            off = off.max(far.unwrap_or(0.0));
        }
        let rode = pair[0].game.player().body.pos.distance(first);
        start.elapsed() > Duration::from_secs(10) && rode > 8.0
    });
    // 按比例算，慢机器帧数少也一样；服务端卡住时回话晚，他会从画面里消失一会儿。
    assert!(seen * 2 > frames, "另一人没看到他：{frames} 帧里 {seen} 帧");
    assert!(off < 0.4, "另一人看到他站偏了 {off} 格");
    // 环每秒走 2 格。服务端卡住的一瞬间两边会差得多些，大半时间不该差出一秒；
    // 快慢跟得准不准由 `mw-play` 里时钟自己的测试管，那里不看机器快慢。
    assert!(
        close * 2 > frames,
        "两边的环最多差 {apart} 格，{frames} 帧里只有 {close} 帧对得上"
    );
    assert_eq!(pair[0].corrections, before, "站着不动不该被拉回");
    eprintln!("站偏 {off} 格，两边的环差 {apart} 格，{frames} 帧里看到 {seen} 帧");

    let (space, at, mill) = dig_and_fill(&mut pair);
    // 不存盘就关服：改动靠日志留下来。
    drop(pair);
    host.rt.shutdown_timeout(Duration::from_secs(10));
    drop(host.auth);
    let host = Host::open(home.path());
    let mut pair = host.join();
    for c in &pair {
        assert_eq!(c.cell(space, at), Some(AIR), "重开后改动没了");
    }
    plant::still_runs(&mut pair, space, &mill);
}
