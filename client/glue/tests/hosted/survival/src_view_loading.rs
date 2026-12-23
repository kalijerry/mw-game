//! 加载就绪判定：区块流不推进游戏时间，飞行、水中和半空不卡加载（原单机用例，#3351）。
use crate::{creative, view};
use mw_net_glue::Stepper;
use mw_play::LoadingReadiness;

struct Loaded {
    bench: Stepper,
    _tmp: tempfile::TempDir,
}

fn open(seed: i64) -> Loaded {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    mw_network::authority::create_world(&dir, seed).unwrap();
    let bench = Stepper::open(&dir, view()).unwrap();
    Loaded { bench, _tmp: tmp }
}

fn wait_ready(b: &mut Stepper) -> LoadingReadiness {
    b.until("周围区块就绪", |b| {
        let _ = b.game.loading_stream_step();
        b.game.loading_readiness().ready
    })
    .unwrap();
    b.game.loading_readiness()
}

#[test]
fn loading_stream_does_not_advance_game_time() {
    let mut w = open(1337);
    let b = &mut w.bench;
    let t0 = b.game.global_time_ms();
    let readiness = wait_ready(b);
    assert!(readiness.ready, "spawn ring not ready: {readiness:?}");
    assert_eq!(readiness.done, readiness.total);
    assert!(readiness.total >= 9);
    assert_eq!(b.game.global_time_ms(), t0);
}

#[test]
fn flying_water_and_airborne_saves_do_not_hang_waiting_for_ground() {
    let mut w = open(42);
    let b = &mut w.bench;
    let _ = wait_ready(b);
    creative(b);
    b.game.allow_flight(true);
    b.game.set_flying(true);
    let pos = b.game.player().body.pos + glam::DVec3::new(0.0, 12.0, 0.0);
    b.command(format!("/tp {} {} {}", pos.x, pos.y, pos.z), |b| {
        b.game.remote_ready() && b.game.player().body.pos.y > pos.y - 1.0
    })
    .unwrap();
    b.beats(2).unwrap();
    assert!(!b.game.player().body.on_ground);
    let r = wait_ready(b);
    assert!(r.ready && r.ground_exempt, "flying save hung: {r:?}");

    b.game.set_flying(false);
    b.game.player_mut().body.in_liquid = true;
    let rw = b.game.loading_readiness();
    assert!(rw.ready && rw.ground_exempt, "water save hung: {rw:?}");

    b.game.player_mut().body.in_liquid = false;
    let ra = b.game.loading_readiness();
    assert!(ra.ready, "airborne save hung: {ra:?}");
}
