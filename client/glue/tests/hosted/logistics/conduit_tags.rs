//! 管线标签经打标器命令落到服务端：拆掉管线后清除、名称过长被拒、存档重开后还在。
use crate::{view, world, World};
use mw_factory_host::label_item;
use mw_net_glue::Stepper;
use mw_play::{LabelRequest, QuickReply, Survival, TagLook};
use mw_player::FrameInput;
use mw_world::BlockPos;

/// 工厂命令：设置管件。
const CONFIGURE: u8 = 6;
const PIPE: [i32; 3] = [1, -1, 0];
const AIM: [f32; 3] = [1.5, -0.5, 0.5];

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

/// 手持打标器右键一帧，取游戏给出的选择器请求（里面是服务端下发的标签）。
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

/// 等到指着管线时拿到的请求满足 `existing`。
fn asked(b: &mut Stepper, existing: bool) -> LabelRequest {
    b.aim(AIM);
    let mut req = None;
    b.beats_until("打标器读到标签数据", 2000, |b| {
        pump(b);
        req = use_once(b).filter(|r| r.existing == existing);
        req.is_some()
    })
    .unwrap();
    req.unwrap()
}

fn look(name: &str) -> TagLook {
    TagLook {
        name: name.into(),
        icon: Some(3),
        color: Some(5),
    }
}

/// 铺好一节管线、拿着打标器。
fn piped(seed: i64) -> World {
    let mut w = world(seed);
    let b = &mut w.bench;
    b.hold("labeler", 1).unwrap();
    b.set(PIPE, "base:pipe_t0").unwrap();
    b.beats(20).unwrap();
    w
}

/// 打上 12 号标签，等下发回来。
fn label(b: &mut Stepper) -> BlockPos {
    let at = b.at(PIPE[0], PIPE[1], PIPE[2]);
    assert!(!asked(b, false).existing);
    assert!(b.game.remote_label(at, 12, &look("铁线")));
    let req = asked(b, true);
    assert_eq!((req.pos, req.tag), (at, 12));
    assert_eq!(b.game.tag_look(12), look("铁线"));
    at
}

#[test]
fn labeling_a_conduit_stores_tag_and_look_then_removal_clears_it() {
    let mut w = piped(7);
    let b = &mut w.bench;
    label(b);
    b.set(PIPE, "base:air").unwrap();
    b.beats(10).unwrap();
    b.set(PIPE, "base:pipe_t0").unwrap();
    b.beats(10).unwrap();
    // 原处再放一节管线，标签已经清掉。
    assert!(!asked(b, false).existing, "拆掉管线后标签清除");
}

#[test]
fn too_long_name_changes_nothing() {
    let mut w = piped(7);
    let b = &mut w.bench;
    let at = b.at(PIPE[0], PIPE[1], PIPE[2]);
    asked(b, false);
    let item = label_item(12, &look(&"字".repeat(25)));
    let key = b.net.factory([at.x, at.y, at.z], CONFIGURE, &item, 1);
    let key = key.expect("命令发得出去");
    b.settle().unwrap();
    let outcome = b.net.outcomes.remove(&key).expect("有结论");
    assert!(outcome.is_err(), "名称过长应被拒：{outcome:?}");
    b.beats(20).unwrap();
    assert!(!asked(b, false).existing);
    assert_eq!(b.game.tag_look(12), TagLook::default());
}

#[test]
fn tags_and_looks_survive_closing_and_reopening() {
    let mut w = piped(2026);
    let at = label(&mut w.bench);
    let World { bench, dir, _tmp } = w;
    bench.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.hold("labeler", 1).unwrap();
    b.beats(20).unwrap();
    let req = asked(&mut b, true);
    assert_eq!((req.pos, req.tag), (at, 12), "标签还在");
    assert_eq!(b.game.tag_look(12), look("铁线"));
}
