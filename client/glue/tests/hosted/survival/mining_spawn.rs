//! 进场：收到地形网格，人落到出生点附近的地面上。
use mw_items::PlayerInv;
use mw_net_glue::Headless;
use mw_play::{Mode, Survival};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use std::time::{Duration, Instant};

#[test]
fn player_spawns_streams_and_settles_on_ground() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    mw_network::authority::create_world(&dir, 7).unwrap();
    let view = StreamConfig {
        radius_h: 3,
        radius_v: 2,
        threads: 2,
        ..Default::default()
    };
    let spawn = mw_save::read_world_meta(&dir).unwrap().spawn.unwrap();
    let (mut net, mut game) = Headless::open(&dir, view, false).unwrap();
    let items = game.shared_catalog().0;
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let (mut meshes, deadline) = (0, Instant::now() + Duration::from_secs(60));
    let mut grounded = false;
    while Instant::now() < deadline && !(meshes > 20 && grounded) {
        net.receive(&mut game, &items, &mut inv);
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let out = game.frame_with(&FrameInput::default(), 1. / 60., &mut s);
        net.send(&mut game, 1. / 60.);
        net.tick().unwrap();
        meshes += out.meshes.len();
        grounded = game.player().body.on_ground;
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(meshes > 20, "只收到 {meshes} 个网格");
    assert!(grounded, "玩家没有落到地面上");
    assert!((game.player().body.pos.y - spawn[1] as f64).abs() < 6.);
}
