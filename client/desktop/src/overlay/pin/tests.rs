//! `pin` 的测试。

use super::*;

fn texts(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

fn fresh(p: &Pin) -> Vec<Option<&str>> {
    p.rows.iter().map(|r| p.fresh(r)).collect()
}

#[test]
fn only_rows_changed_in_the_latest_step_are_marked_with_their_old_text() {
    let mut p = Pin::default();
    p.observe(0, texts(&["压机", "进度 1", "电 9"]));
    assert_eq!(fresh(&p), [None; 3], "刚钉住时没有变化可言");
    p.observe(50, texts(&["压机", "进度 2", "电 9"]));
    assert_eq!(fresh(&p), [None, Some("进度 1"), None]);
    p.observe(50, texts(&["压机", "进度 2", "电 9"]));
    assert_eq!(fresh(&p)[1], Some("进度 1"), "时间停住时标记留着");
    p.observe(100, texts(&["压机", "进度 2", "电 8", "停电"]));
    assert_eq!(fresh(&p), [None, None, Some("电 9"), Some("")]);
}

#[test]
fn rows_are_paired_by_name_when_lines_come_and_go() {
    let mut p = Pin::default();
    p.observe(
        0,
        texts(&["压机", "空闲：满了", "耗能 9", "槽：铜 31", "槽：锡 53"]),
    );
    p.observe(
        50,
        texts(&[
            "压机",
            "运行中",
            "进度 0",
            "耗能 9",
            "槽：铜 28",
            "槽：锡 53",
        ]),
    );
    let got = [
        None,
        Some("空闲：满了"),
        Some(""),
        None,
        Some("槽：铜 31"),
        None,
    ];
    assert_eq!(fresh(&p), got);
}

#[test]
fn toggling_the_same_block_or_nothing_lets_go() {
    let (a, b) = (CellVec::X, CellVec::Y);
    let mut p = Pin::default();
    p.retarget(Some(a));
    assert_eq!(p.cell(), Some(a));
    p.retarget(Some(b));
    assert_eq!(p.cell(), Some(b), "指着别的方块就换过去");
    p.retarget(Some(b));
    assert_eq!(p.cell(), None);
    p.retarget(Some(a));
    p.retarget(None);
    assert_eq!(p.cell(), None);
}

/// 真的世界：钉住的方块换成别的，状态行跟着变。
#[test]
fn a_pinned_block_is_followed_after_the_crosshair_leaves() {
    let (_, mut game, _) = super::super::tests::rig();
    let at = mw_player::cell_at(game.player().body.pos) + CellVec::new(2, 3, 0);
    let pos = mw_world::BlockPos::new(at.x, at.y, at.z);
    let stone = mw_world::BlockRegistry::lookup(&*game.registry_arc(), "base:stone").unwrap();
    for _ in 0..500 {
        game.frame(&mw_player::FrameInput::default(), 0.);
        if game.block(pos).is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    game.set_block(pos, stone);
    let hit = Hit {
        cell: at,
        normal: CellVec::Y,
        distance: 2.,
    };
    let mut p = Pin::default();
    p.toggle();
    p.update(&mut game, Some(hit));
    assert_eq!(p.cell(), Some(at));
    let before = p.rows[0].text.clone();
    game.set_block(pos, mw_world::AIR);
    p.update(&mut game, None);
    assert_eq!(p.cell(), Some(at));
    assert_ne!(p.rows[0].text, before);
}
