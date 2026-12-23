//! 站在车外对着开出来的车挖和放：有瞄准格，音效提示落在主世界里那一格的中心。
mod vehicle_rig;

use glam::Vec3;
use mw_net::Mode;
use mw_play::{SpaceBlockAction, SpaceBlockCue};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry};
use std::time::Duration;
use vehicle_rig::{press, Stage, CORE};

/// 服务端走一拍，车外的第二个人走一帧。
fn outside(s: &mut Stage, input: FrameInput) {
    std::thread::sleep(Duration::from_millis(50));
    s.bus.tick().unwrap();
    s.all[0].frame(&FrameInput::default(), 0.05);
    s.all[1].frame(&input, 0.05);
}

fn assert_at(s: &Stage, cue: &SpaceBlockCue, cell: [f32; 3]) {
    let (at, turn) = s.all[1].car().unwrap();
    let want = at + turn * (Vec3::from(cell) + Vec3::splat(0.5));
    let off = Vec3::from(cue.at.map(|v| v as f32)).distance(want);
    assert!(off < 0.1, "音效坐标偏离过大：{cue:?}，应为 {want}");
}

#[test]
fn digging_and_placing_from_the_ground_emit_world_positioned_cues() {
    let mut s = Stage::open(Mode::Tcp, None);
    let idle = FrameInput::default();
    s.run("两个人都进场", idle, |all| {
        all.iter()
            .all(|c| c.ready && c.game.block(CORE).is_some_and(|b| b.0 != 0))
    });
    s.run("互相看见", idle, |all| {
        all.iter().all(|c| !c.others.is_empty())
    });
    let mid = |p: BlockPos| Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.5, p.z as f32 + 0.5);
    s.all[0].look_at(mid(CORE));
    s.run("出发", press(0.0, false, true), |all| {
        all.iter().all(|c| c.car().is_some())
    });
    s.wait(idle, 1.5);
    let planks = s.all[1].game.registry().lookup("base:planks").unwrap();

    // 第二个人一直在地上，挖车边的一块木板。
    let (at, turn) = s.all[1].car().unwrap();
    s.all[1].look_at(at + turn * Vec3::new(1.95, -0.5, -0.5));
    outside(&mut s, idle);
    assert!(s.all[1].game.on_space().is_none());
    assert_eq!(s.all[1].game.space_aim().map(|a| a.cell), Some([1, -1, -1]));
    s.all[1].cues.clear();
    let dig = FrameInput {
        attack_held: true,
        ..idle
    };
    let broke = |c: &SpaceBlockCue| c.action == SpaceBlockAction::Break;
    for _ in 0..200 {
        outside(&mut s, dig);
        if s.all[1].cues.iter().any(broke) {
            break;
        }
    }
    let cues = s.all[1].cues.clone();
    assert!(cues
        .iter()
        .any(|c| c.action == SpaceBlockAction::Dig && c.block == planks));
    assert!(!cues.iter().any(|c| c.action == SpaceBlockAction::Place));
    let cue = cues.into_iter().find(broke).expect("破坏提示");
    assert_eq!(cue.block, planks);
    assert_at(&s, &cue, [1.0, -1.0, -1.0]);

    // 贴着里面那块木板的侧面把缺口补上。
    outside(&mut s, idle);
    s.all[1].hold("plank");
    s.all[1].look_at(at + turn * Vec3::new(0.95, -0.5, -0.5));
    outside(&mut s, idle);
    s.all[1].cues.clear();
    outside(&mut s, press(0.0, false, true));
    let put = s.all[1].cues.first().copied().expect("放置提示");
    assert_eq!((put.action, put.block), (SpaceBlockAction::Place, planks));
    assert_at(&s, &put, [1.0, -1.0, -1.0]);
    for c in &s.all {
        c.session.disconnect();
    }
}
