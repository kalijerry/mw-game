//! 雕琢命令：平滑次数上限与剪贴板对带状态方块的保护。
use super::{feet, world};
use mw_net_glue::Stepper;
use mw_play::{RemoteSculpt, SculptBrushRequest, SculptRequest};
use mw_world::{BlockPos, AIR};

/// 与 `mw_sculpt::MAX_SMOOTH_ITERATIONS` 一致。
const MAX_SMOOTH: u32 = 32;

/// 发一条命令，返回服务端认不认。
fn line(b: &mut Stepper, text: String) -> bool {
    let n = b.net.replies.len();
    b.command(text, |b| b.net.replies.len() > n).unwrap();
    b.net.replies[n].0
}

fn pos(corner: u8, p: BlockPos) -> String {
    format!("//pos{corner} {} {} {}", p.x, p.y, p.z)
}

#[test]
fn smooth_limit_and_stateful_cut_paste_symmetry() {
    let mut w = world(7);
    let b = &mut w.bench;
    let base = feet(b);
    assert!(line(b, pos(1, base.offset([0, 4, 0]))));
    assert!(line(b, pos(2, base.offset([2, 6, 0]))));

    assert!(line(b, format!("//smooth {MAX_SMOOTH}")));
    for bad in [MAX_SMOOTH + 1, u32::MAX] {
        assert!(!line(b, format!("//smooth {bad}")));
        // 笔刷在本机绑定时就挡下。
        let brush = SculptBrushRequest::Smooth {
            radius: 2,
            iterations: bad,
        };
        let bound = b.game.remote_sculpt(SculptRequest::Brush(brush));
        assert!(matches!(bound, RemoteSculpt::Local(Err(_))), "{bound:?}");
    }

    let [p_a, p_chest, p_b] = [0, 1, 2].map(|x| base.offset([x, 4, 0]));
    let stone = b.block_id("base:stone");
    let chest = b.block_id("base:chest");
    for (p, name) in [
        (p_a, "base:stone"),
        (p_chest, "base:chest"),
        (p_b, "base:stone"),
    ] {
        let id = b.block_id(name);
        let put = format!("/setblock {} {} {} {name}", p.x, p.y, p.z);
        b.command(put, |b| b.game.block(p) == Some(id)).unwrap();
    }
    assert!(line(b, pos(1, p_a)));
    assert!(line(b, pos(2, p_b)));

    let mut step = |text: &str, ends: mw_world::BlockId| {
        assert!(line(b, text.to_owned()), "{text}");
        b.sync(p_a).unwrap();
        b.sync(p_b).unwrap();
        assert_eq!(b.game.block(p_a), Some(ends), "{text}");
        assert_eq!(b.game.block(p_chest), Some(chest), "{text}");
        assert_eq!(b.game.block(p_b), Some(ends), "{text}");
    };
    step("//cut", AIR);
    step("//paste", stone);
    step("//undo 2", stone);
    step("//redo 2", stone);
}
