//! 下落途中退出，重进后接着按原来的速度落，不是从静止开始。
use super::flight_falls::tp;
use crate::{world, World};
use mw_items::PlayerInv;
use mw_net_glue::Headless;
use std::time::{Duration, Instant};

#[test]
fn leaving_mid_fall_keeps_the_falling_speed() {
    let World {
        bench: mut b,
        _tmp,
        dir,
    } = world(2487);
    let top = tp(&mut b, [0.5, 48.0, 0.5]);
    // 启用确定性虚拟时钟，避免墙钟抖动压缩相邻步 `dt` 而放大服务端推算出的下落速度。
    b.net.enable_virtual_clock();
    for _ in 0..20 {
        b.frame(Default::default());
        b.net.tick().unwrap();
    }
    let (at, falling) = (b.game.player().body.pos, b.game.player().body.vel.y);
    assert!(falling < -15.0 && at.y < top - 8.0, "{falling} {at}");
    b.close(&dir).unwrap();

    // 只收不走帧：读到的是进场那一刻装上的速度，还没被本机物理动过。
    // 服务端记的是最后收到的一步，比退出前本机看到的可能差几拍；没带回来时是 0。
    let (mut net, mut game) = Headless::open(&dir, crate::view(), true).unwrap();
    let items = game.shared_catalog().0;
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let deadline = Instant::now() + Duration::from_secs(60);
    while game.player().body.pos.distance(at) > 1.5 {
        assert!(Instant::now() < deadline, "没有回到退出时的位置");
        net.receive(&mut game, &items, &mut inv);
        std::thread::sleep(Duration::from_millis(2));
    }
    let vel = game.player().body.vel.y;
    assert!(
        vel < -8.0 && vel > falling - 12.0,
        "重进后速度没带回来：{vel} {falling}"
    );
}
