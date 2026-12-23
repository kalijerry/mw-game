//! 流向扳手：点管线朝视线方向设箭头，潜行点取下；点别的什么也不做。
//! 箭头落到服务端工厂里的效果由 `authority/factory/pipe_tests` 核对。
use super::world;
use mw_net_glue::Stepper;
use mw_play::i18n::tr;
use mw_play::QuickReply;
use mw_player::{FrameInput, MoveInput};
use mw_world::BlockPos;

/// 右键点 `at`，返回游戏给出的命令和提示。
fn click(b: &mut Stepper, at: BlockPos, sneak: bool) -> QuickReply {
    b.frame(FrameInput {
        use_pressed: true,
        use_held: true,
        movement: MoveInput {
            sneak,
            ..Default::default()
        },
        ..Default::default()
    });
    b.settle().unwrap();
    b.game.remote_quick(at, None)
}

/// 核对这一下要发的那条设置和提示，发给服务端并要求认账。
fn apply(b: &mut Stepper, at: BlockPos, reply: QuickReply, spec: &str, note: &str) {
    let QuickReply::Done { cmds, notes } = reply else {
        panic!("扳手点管线应当出命令：{reply:?}");
    };
    assert_eq!(notes, vec![tr(note)]);
    assert_eq!(cmds.len(), 1);
    assert_eq!(cmds[0].item, spec);
    let pos = [at.x, at.y, at.z];
    let key = b
        .net
        .factory(pos, cmds[0].kind, &cmds[0].item, cmds[0].count);
    let key = key.expect("命令发得出去");
    b.settle().unwrap();
    assert_eq!(b.net.outcomes.remove(&key), Some(Ok(())));
}

#[test]
fn the_flow_tool_sets_an_arrow_along_the_look_and_sneak_clears_it() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.hold("flow_tool", 1).unwrap();
    let at = b.at(1, -1, 0);
    b.aim([1.5, -0.5, 0.5]);
    assert_eq!(
        click(b, at, false),
        QuickReply::Open,
        "不是管线时什么也不做"
    );

    b.set([1, -1, 0], "base:pipe_t0").unwrap();
    b.set([1, -2, 0], "base:pipe_t0").unwrap();
    b.beats(20).unwrap();
    // 朝视线（向下）流：六个面里的 -y。
    let reply = click(b, at, false);
    apply(b, at, reply, "arrow:3", "play.arrow.set");
    b.beats(5).unwrap();
    let reply = click(b, at, true);
    apply(b, at, reply, "arrow:none", "play.arrow.cleared");
}
