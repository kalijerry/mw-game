//! 弱网坐矿车实测：真实服务端、真实会话，中间夹 `mw_network::netsim`。
//! 推车上加速铁轨，从尽头冲出去，量车有没有被落在半路。默认忽略，手动跑：
//! `WEAK_RTT=250 WEAK_LOSS=0.03 cargo test --release -p mw-net --test weak_cart -- --ignored --nocapture`
//! 加 `WEAK_TCP=1` 走 TCP。
#[allow(dead_code)] // 与其他载具测试共用，各用其中一部分
mod vehicle_rig;

use glam::Vec3;
use mw_net::{Mode, SessionCmd};
use mw_network::netsim;
use mw_player::FrameInput;
use mw_world::Coord;
use std::cell::Cell;
use vehicle_rig::{press, Client, Stage, FLOOR, TRACK};

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    let set = std::env::var(name).ok();
    set.and_then(|v| v.parse().ok()).unwrap_or(default)
}

#[test]
#[ignore = "手动弱网测量"]
fn weak_cart() {
    let line = netsim::Line {
        rtt_ms: env("WEAK_RTT", 250),
        loss: env("WEAK_LOSS", 0.01),
        server_up_mbps: 0.,
        client_up_mbps: 0.,
    };
    let tcp = env("WEAK_TCP", 0) == 1;
    let mut s = Stage::open(if tcp { Mode::Tcp } else { Mode::Quic }, Some(line));
    let idle = FrameInput::default();
    s.run("进场", idle, |all| {
        all.iter().all(|c| c.ready && !c.others.is_empty())
    });
    s.all[0].session.send_server_command("/give cart");
    s.wait(idle, 2.0);
    s.all[0].session.send(SessionCmd::Boat {
        op: 4,
        id: 0,
        pos_mm: [TRACK * 1000 + 500, (FLOOR + 1) * 1000 + 125, 7_500].map(|v| v as Coord),
    });
    s.run("放下矿车", idle, |all| {
        all.iter().all(|c| !c.boats.is_empty())
    });
    let cart = s.all[0].boats[0].0;
    assert!(s.all[0].game.board(cart));

    let rider = |c: &Client| c.game.player().body.pos.as_vec3();
    let top = Cell::new(0f32);
    let last = Cell::new(rider(&s.all[0]));
    let gone = Cell::new(0);
    s.run("冲出去停下", press(1.0, false, false), |all| {
        gone.set(gone.get() + all.iter().filter(|c| c.boats.is_empty()).count());
        let at = rider(&all[0]);
        let v = at.distance(last.replace(at)) / all[0].dt;
        top.set(v.max(top.get()));
        at.z > 19.0 && v < 0.01
    });
    let end = rider(&s.all[0]);
    let start = std::time::Instant::now();
    let off = |at: Vec3| (at - end).with_y(0.0).length();
    s.run("服务端和别人的矿车跟到位", idle, |all| {
        gone.set(gone.get() + all.iter().filter(|c| c.boats.is_empty()).count());
        all.iter()
            .all(|c| c.boats.first().is_some_and(|b| off(b.1) < 0.4))
    });
    println!(
        "往返 {} 毫秒，丢包 {}，{}：最快 {:.1} 格/秒，停在 z = {:.1}，被拉回 {} 次，停下 {:.1} 秒后人人看到的都在同一处；名单里漏了 {} 帧",
        line.rtt_ms,
        line.loss,
        if tcp { "TCP" } else { "QUIC" },
        top.get(),
        end.z,
        s.all[0].corrected,
        start.elapsed().as_secs_f32(),
        gone.get(),
    );
    assert_eq!(gone.get(), 0, "越过区块边界时谁都没看到车消失");
    assert_eq!(s.all[0].game.riding(), Some(cart), "人还在车上");
}
