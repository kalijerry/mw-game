//! 手持遗迹指南针右键。种子只在服务端，方位由它告诉本人。
//!
//! 种子 2026 离原点最近那座遗迹的中心在 x=-31 z=-452（`mw-ruins` 的生成规则，旧单机同一份）。
use crate::{creative, view};
use mw_net_glue::Stepper;
use mw_play::Mode;
use mw_stream::StreamConfig;

#[test]
fn a_held_ruin_compass_points_at_the_nearest_ruin() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    mw_network::authority::create_world(&dir, 2026).unwrap();
    // 要传送到遗迹上空再落到地面，竖向视距放大些。
    let cfg = StreamConfig {
        radius_v: 4,
        ..view()
    };
    let mut b = Stepper::open(&dir, cfg).unwrap();
    // 站在遗迹南面 40 格指北，站在西面 40 格指东。
    for ((x, z), dir) in [((-31, -412), "北"), ((-71, -452), "东")] {
        creative(&mut b);
        let (fx, fz) = (f64::from(x) + 0.5, f64::from(z) + 0.5);
        b.command(format!("/tp {fx} 90 {fz}"), |b| {
            let p = b.game.player().body.pos;
            (p.x - fx).abs() < 0.1 && (p.z - fz).abs() < 0.1
        })
        .unwrap();
        b.beats(100).unwrap();
        b.command("/gamemode survival".into(), |_| true).unwrap();
        b.mode = Mode::Survival;
        b.beats(5).unwrap();
        if b.count("ruin_compass") == 0 {
            b.hold("ruin_compass", 1).unwrap();
        }
        b.beats(5).unwrap();
        b.net.told.clear();
        b.click().unwrap();
        b.until("指南针读数", |b| !b.net.told.is_empty()).unwrap();
        let said = &b.net.told[0];
        assert!(said.contains(&format!("{dir}方")), "{said}");
    }
}
