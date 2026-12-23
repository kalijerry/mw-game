//! 手持打标器右键管线：给出打开选择器的请求，标签号和有无标签按服务端下发的数据。
use crate::world;
use mw_net_glue::Stepper;
use mw_play::{LabelRequest, Survival};
use mw_player::FrameInput;

/// 工厂命令的线上编码：设置管件。
const CONFIGURE: u8 = 6;

/// 右键一帧，取游戏给出的选择器请求。
fn use_once(b: &mut Stepper) -> Option<LabelRequest> {
    let input = FrameInput {
        use_pressed: true,
        ..Default::default()
    };
    let mut survival = Survival {
        inv: &mut b.inv,
        items: &b.items,
        mode: b.mode,
    };
    b.game.frame_with(&input, 0.05, &mut survival).label
}

#[test]
fn labeler_right_click_on_a_conduit_asks_for_the_picker() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.hold("labeler", 1).unwrap();
    b.set([1, -1, 0], "base:pipe_t0").unwrap();
    b.beats(20).unwrap();
    let at = b.at(1, -1, 0);
    b.aim([1.5, -0.5, 0.5]);
    let mut req = None;
    b.beats_until("管线上右键打开选择器", 2000, |b| {
        req = use_once(b);
        req.is_some()
    })
    .unwrap();
    let req = req.unwrap();
    assert_eq!((req.pos, req.tag, req.existing), (at, 1, false));

    // 标签数据已经到手，点旁边的石头仍不打开。
    b.aim([-0.5, -0.5, 0.5]);
    assert!(use_once(b).is_none(), "不是管线时不打开");

    b.aim([1.5, -0.5, 0.5]);
    let pos = [at.x, at.y, at.z];
    let key = b.net.factory(pos, CONFIGURE, "label:1:-:-:铁线", 1);
    let key = key.expect("命令发得出去");
    b.settle().unwrap();
    assert_eq!(b.net.outcomes.remove(&key), Some(Ok(())));
    b.beats_until("标签下发", 2000, |b| {
        use_once(b).is_some_and(|r| (r.tag, r.existing) == (1, true))
    })
    .unwrap();
}
