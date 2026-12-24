//! 走远了、区块没载入时，本地服务下发建造原点，双塔天桥照蓝图画出轮廓。

use mw_items::PlayerInv;
use mw_net_glue::Headless;
use mw_stream::StreamConfig;
use std::time::{Duration, Instant};

#[test]
fn the_towers_still_show_from_far_away_after_reopening() {
    let dir = std::env::temp_dir().join(format!("mw-far-towers-{}", std::process::id()));
    mw_trials::build("sky_towers", &dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let (mut host, mut game) = Headless::open(&dir, cfg, false).unwrap();
    let items = game.shared_catalog().0;
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let eye = glam::Vec3::new(0., 200., 600.);
    game.teleport(eye);
    let deadline = Instant::now() + Duration::from_secs(120);
    while game.space_draws(eye, 2000.).frames.is_empty() {
        host.receive(&mut game, &items, &mut inv);
        assert!(Instant::now() < deadline, "远处一直没有画出塔");
        std::thread::sleep(Duration::from_millis(50));
    }
    drop(host);
    std::fs::remove_dir_all(&dir).unwrap();
}
