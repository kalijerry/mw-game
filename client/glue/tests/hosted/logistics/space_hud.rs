//! 站到轨道大环上时的太空仪表（原旧单机用例，另一半在 `client/play/src/space_hud_tests.rs`）。
use crate::{world, World};
use mw_play::SpaceHudMode;

#[test]
fn standing_on_an_orbital_ring_emits_space_hud() {
    let World {
        bench: mut b,
        dir: _,
        _tmp,
    } = world(42);
    assert!(b.game.space_hud_view().is_none(), "普通地表没有太空仪表");
    b.command("/ring".into(), |b| b.game.ring_landing().is_some())
        .unwrap();
    let to = b.game.ring_landing().expect("大环入口");
    b.command(format!("/tp {} {} {}", to.x, to.y, to.z), |b| {
        b.game.on_space().is_some()
    })
    .unwrap();
    // 服务端放的环有空气；真空档目前只有本机能设，设上以后仪表换成轨道大环。
    let breathing = b.game.space_hud_view().expect("on a ring");
    assert_eq!(breathing.mode, SpaceHudMode::ForgeRing);
    let (key, _) = b.game.on_space().unwrap();
    b.game.set_ring_vacuum(key, true).unwrap();
    let view = b.game.space_hud_view().expect("on orbital ring");
    assert_eq!(view.mode, SpaceHudMode::OrbitalRing);
    assert!(view.vacuum);
    assert!(view.ring_u.is_some());
}
