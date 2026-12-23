//! 弱网骑坐骑实测：真实服务端、真实会话，中间夹 `mw_network::netsim`。
//! 量按下前进几帧后动、跳不跳、越过区块边界时谁会看到坐骑消失。默认忽略，手动跑：
//! `WEAK_RTT=250 WEAK_LOSS=0.03 cargo test --release -p mw-net --test weak_mount -- --ignored --nocapture`
//! 加 `WEAK_TCP=1` 走 TCP。
#[allow(dead_code)] // 与其他载具测试共用，各用其中一部分
mod vehicle_rig;

use glam::Vec3;
use mw_net::Mode;
use mw_network::netsim;
use mw_player::FrameInput;
use mw_world::coord;
use std::cell::{Cell, RefCell};
use vehicle_rig::{press, Client, Stage, FLOOR};

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    let set = std::env::var(name).ok();
    set.and_then(|v| v.parse().ok()).unwrap_or(default)
}

#[test]
#[ignore = "手动弱网测量"]
fn weak_mount() {
    let line = netsim::Line {
        rtt_ms: env("WEAK_RTT", 250),
        loss: env("WEAK_LOSS", 0.01),
        server_up_mbps: 0.,
        client_up_mbps: 0.,
    };
    let tcp = env("WEAK_TCP", 0) == 1;
    let at = [12_500, coord(FLOOR * 1000 + 1000), 11_500];
    let mut s = Stage::open_with(
        if tcp { Mode::Tcp } else { Mode::Quic },
        Some(line),
        Some(at),
    );
    let idle = FrameInput::default();
    s.run("进场", idle, |all| {
        all.iter()
            .all(|c| c.ready && !c.others.is_empty() && !c.boats.is_empty())
    });
    let ride = s.all[0].boats[0].0;
    s.all[0].look_at(Vec3::new(12.5, FLOOR as f32 + 2.0, 60.0));
    assert!(s.all[0].game.board(ride));

    // 往南跑过三道区块边界，路上跳一下，再停住。
    let rider = |c: &Client| c.game.player().body.pos.as_vec3();
    let from = rider(&s.all[0]);
    let gone = Cell::new(0);
    let miss = |all: &[Client; 2]| {
        gone.set(gone.get() + all.iter().filter(|c| c.boats.is_empty()).count());
    };
    let path = RefCell::new(Vec::<(f32, Vec3)>::new());
    let mut hop = press(1.0, false, false);
    hop.movement.jump = true;
    for (input, seconds) in [
        (press(1.0, false, false), 2.5),
        (hop, 0.3),
        (press(1.0, false, false), 2.5),
        (idle, 1.5),
    ] {
        let start = std::time::Instant::now();
        s.run("骑一段", input, |all| {
            miss(all);
            path.borrow_mut().push((all[0].dt, rider(&all[0])));
            start.elapsed().as_secs_f32() > seconds
        });
    }
    let path = path.into_inner();
    let frames = path.iter().position(|(_, p)| p.distance(from) > 0.001);
    let speed = |i: usize| (path[i].1 - path[i - 1].1).with_y(0.0) / path[i].0;
    let jump = (2..path.len())
        .map(|i| (speed(i) - speed(i - 1)).length() * path[i].0)
        .fold(0.0, f32::max);
    let end = rider(&s.all[0]);
    let start = std::time::Instant::now();
    let off = |at: Vec3| (at - end).with_y(0.0).length();
    s.run("服务端和别人的坐骑跟到位", idle, |all| {
        miss(all);
        all.iter()
            .all(|c| c.boats.first().is_some_and(|b| off(b.1) < 0.4))
    });
    println!(
        "往返 {} 毫秒，丢包 {}，{}：第 {:?} 帧动；一帧最多跳 {jump:.2} 格；跑出 {:.1} 格；被拉回 {} 次；停下 {:.1} 秒后人人看到的都在同一处；名单里漏了 {} 帧",
        line.rtt_ms,
        line.loss,
        if tcp { "TCP" } else { "QUIC" },
        frames.map(|f| f + 1),
        end.distance(from),
        s.all[0].corrected,
        start.elapsed().as_secs_f32(),
        gone.get(),
    );
    assert_eq!(s.all[0].game.riding(), Some(ride), "人还骑着");
    assert!(end.distance(from) > 32.0, "没跑起来");
    assert!(jump < 0.3, "画面跳了 {jump} 格");
    assert_eq!(gone.get(), 0, "越过区块边界时谁都没看到坐骑消失");
}
