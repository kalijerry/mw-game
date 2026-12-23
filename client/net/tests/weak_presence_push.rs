//! 弱网（250ms 往返、1% 丢包）下测量他人移动延迟与静止流量，覆盖 QUIC 与 TCP。
//! 手动运行：
//! `cargo test --manifest-path client/Cargo.toml --locked -p mw-net --test weak_presence_push -- --ignored --nocapture`
#[allow(dead_code)] // 与其他弱网测试共用，各用其中一部分
mod weak_yard;

use mw_net::{Mode, PlayerPose, SessionEvent};
use mw_network::netsim;
use std::time::{Duration, Instant};
use weak_yard::{join_with, Yard};

fn summary(label: &str, mut samples: Vec<u128>) {
    if samples.is_empty() {
        println!("{label}: 没有样本");
        return;
    }
    samples.sort_unstable();
    let n = samples.len();
    let p50 = samples[n / 2];
    let p90 = samples[(n * 9) / 10];
    let min = samples[0];
    let max = samples[n - 1];
    println!("{label}: min={min}ms p50={p50}ms p90={p90}ms max={max}ms (n={n})");
}

fn measure(mode: Mode, tag: &str) {
    let line = netsim::Line {
        rtt_ms: 250,
        loss: 0.01,
        server_up_mbps: 30.0,
        client_up_mbps: 30.0,
    };
    let yard = Yard::open_with(line, mode == Mode::Tcp);
    let me = join_with(
        yard.proxy.addr,
        &yard.pin,
        "watcher",
        yard.reg.clone(),
        mode,
    );
    let other = join_with(yard.proxy.addr, &yard.pin, "walker", yard.reg.clone(), mode);

    let wait_spawn = |p: &weak_yard::Player| {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(15) {
            for ev in p.session.poll_events() {
                if let SessionEvent::Spawn { feet } = ev {
                    return feet;
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("{tag}: 进场超时");
    };
    let me_feet = wait_spawn(&me);
    let other_base = wait_spawn(&other);
    me.session.set_pose(Some(PlayerPose {
        feet: me_feet,
        ..Default::default()
    }));
    other.session.set_pose(Some(PlayerPose {
        feet: other_base,
        ..Default::default()
    }));

    // 等两边互见并稳定下来。
    let warmup = Instant::now();
    let mut saw_other = false;
    while warmup.elapsed() < Duration::from_secs(15) && !saw_other {
        for ev in me.session.poll_events() {
            if let SessionEvent::Presence { players, .. } = ev {
                if !players.is_empty() {
                    saw_other = true;
                }
            }
        }
        let _ = other.session.poll_events();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(saw_other, "{tag}: 预热未看见对方");
    // 留出时间让推送流或首轮轮询稳定。
    std::thread::sleep(Duration::from_secs(2));
    let _ = me.session.poll_events();
    let _ = other.session.poll_events();

    // 1. 静止 5 秒流量测量。
    let traffic = me.session.traffic().expect("会话已建立");
    let _ = traffic.take();
    let bytes_before = yard.proxy.server_bytes();
    let quiet = Instant::now();
    while quiet.elapsed() < Duration::from_secs(5) {
        let _ = me.session.poll_events();
        let _ = other.session.poll_events();
        std::thread::sleep(Duration::from_millis(10));
    }
    let quiet_bytes = yard.proxy.server_bytes().saturating_sub(bytes_before);
    let quiet_traffic = traffic.take();
    println!("[{tag}] 静止 5s 代理下行={quiet_bytes}B (两人合计) | watcher={quiet_traffic:?}");

    // 2. 对方连续迈步 16 次，测量从 set_pose 到 watcher 看见的端到端延迟。
    let mut other_x = other_base[0];
    let mut latencies = Vec::new();
    let mut seen_gaps = Vec::new();
    let mut last_seen: Option<Instant> = None;
    let mut dir = 0.25f64;
    for step in 0..16 {
        dir = -dir;
        other_x += dir;
        let sent_at = Instant::now();
        other.session.set_pose(Some(PlayerPose {
            feet: [other_x, other_base[1], other_base[2]],
            ..Default::default()
        }));
        let mut got = false;
        while sent_at.elapsed() < Duration::from_secs(3) && !got {
            for ev in me.session.poll_events() {
                if let SessionEvent::Presence {
                    players, received, ..
                } = ev
                {
                    if let Some(prev) = last_seen.replace(received) {
                        seen_gaps.push(received.duration_since(prev).as_millis());
                    }
                    if players
                        .iter()
                        .any(|p| (p.pose.feet[0] - other_x).abs() < 0.01)
                    {
                        latencies.push(sent_at.elapsed().as_millis());
                        got = true;
                    }
                }
            }
            let _ = other.session.poll_events();
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(got, "{tag}: 第 {step} 步未在 3s 内看到");
        std::thread::sleep(Duration::from_millis(150));
    }
    summary(&format!("[{tag}] 迈步到看见延迟"), latencies);
    summary(&format!("[{tag}] 刷新间隔"), seen_gaps);
}

#[test]
#[ignore = "手动弱网测量"]
fn measure_weak_presence_quic_and_tcp() {
    measure(Mode::Quic, "QUIC");
    measure(Mode::Tcp, "TCP");
}

fn check_push_mode(mode: Mode, tag: &str) {
    let yard = Yard::open_with(netsim::Line::default(), mode == Mode::Tcp);
    let me = join_with(yard.proxy.addr, &yard.pin, "watch", yard.reg.clone(), mode);
    let other = join_with(yard.proxy.addr, &yard.pin, "mover", yard.reg.clone(), mode);
    let wait_spawn = |p: &weak_yard::Player| {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            for ev in p.session.poll_events() {
                if let SessionEvent::Spawn { feet } = ev {
                    return feet;
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("{tag}: 进场超时");
    };
    let me_feet = wait_spawn(&me);
    let other_feet = wait_spawn(&other);
    me.session.set_pose(Some(PlayerPose {
        feet: me_feet,
        ..Default::default()
    }));
    other.session.set_pose(Some(PlayerPose {
        feet: other_feet,
        ..Default::default()
    }));
    let warmup = Instant::now();
    let mut saw = false;
    while warmup.elapsed() < Duration::from_secs(10) && !saw {
        for ev in me.session.poll_events() {
            if let SessionEvent::Presence { players, .. } = ev {
                saw |= !players.is_empty();
            }
        }
        let _ = other.session.poll_events();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(saw, "{tag}: 未看到对方");
    std::thread::sleep(Duration::from_millis(300));
    let traffic = me.session.traffic().expect("会话已建立");
    let _ = traffic.take();

    // 1. 双方静止 2s：推送流不发任何帧，心跳只发约 2 次 `players`。
    let quiet = Instant::now();
    while quiet.elapsed() < Duration::from_secs(2) {
        let _ = me.session.poll_events();
        let _ = other.session.poll_events();
        std::thread::sleep(Duration::from_millis(10));
    }
    let idle = traffic.take();
    let push_idle = idle.get("players_push").map_or(0, |t| t.received);
    assert_eq!(push_idle, 0, "{tag}: 静止时不应收到推送字节: {idle:?}");
    let polls_idle = idle.get("players").map_or(0, |t| t.requests);
    assert!(
        polls_idle <= 4,
        "{tag}: 静止 2s 心跳轮询次数过高 ({polls_idle}): {idle:?}"
    );

    // 2. 对方移动：必须通过 `players_push` 收到更新。
    let moved_x = other_feet[0] + 0.5;
    other.session.set_pose(Some(PlayerPose {
        feet: [moved_x, other_feet[1], other_feet[2]],
        ..Default::default()
    }));
    let move_wait = Instant::now();
    let mut saw_move = false;
    while move_wait.elapsed() < Duration::from_secs(5) && !saw_move {
        for ev in me.session.poll_events() {
            if let SessionEvent::Presence { players, .. } = ev {
                saw_move |= players
                    .iter()
                    .any(|p| (p.pose.feet[0] - moved_x).abs() < 0.01);
            }
        }
        let _ = other.session.poll_events();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(saw_move, "{tag}: 未收到移动更新");
    let moved = traffic.take();
    assert!(
        moved.get("players_push").is_some_and(|t| t.received > 0),
        "{tag}: 移动应经推送流下发: {moved:?}"
    );

    // 3. 对方主动离线：应收到空名单。
    other.session.disconnect();
    let leave_wait = Instant::now();
    let mut saw_left = false;
    while leave_wait.elapsed() < Duration::from_secs(2) && !saw_left {
        for ev in me.session.poll_events() {
            if let SessionEvent::Presence { players, .. } = ev {
                saw_left |= players.is_empty();
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(saw_left, "{tag}: 未在 2s 内看到对方离线");
}

#[test]
fn push_delivers_moves_and_disconnects_with_zero_idle_traffic() {
    check_push_mode(Mode::Quic, "QUIC");
    check_push_mode(Mode::Tcp, "TCP");
}
