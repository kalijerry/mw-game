//! 手持打标器右键管线：给出打开选择器的请求，标签号和有无标签按服务端下发的数据。
use crate::world;
use mw_net_glue::Stepper;
use mw_play::{LabelRequest, QuickReply, Survival, TagLook};
use mw_player::FrameInput;
use mw_world::BlockPos;

/// 排着的机器查询有回话时，像桌面端一样交给游戏并发出它要的命令。
fn pump(b: &mut Stepper) {
    let Some((at, data)) = b.net.machine.take() else {
        return;
    };
    let pos = BlockPos::new(at[0], at[1], at[2]);
    if let QuickReply::Done { cmds, notes } = b.game.remote_quick(pos, data.as_deref()) {
        assert!(notes.is_empty(), "打标不出提示：{notes:?}");
        for c in cmds {
            let sent = b.net.factory(at, c.kind, &c.item, c.count);
            sent.expect("命令发得出去");
        }
    }
}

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
    let look = TagLook {
        name: "铁线".into(),
        icon: None,
        color: None,
    };
    assert!(b.game.remote_label(at, 1, &look), "联机走服务端打标");
    b.beats_until("标签下发", 2000, |b| {
        pump(b);
        use_once(b).is_some_and(|r| (r.tag, r.existing) == (1, true))
    })
    .unwrap();
}
