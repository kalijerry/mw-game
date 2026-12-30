//! 区域建造器：手持右键对框选区域作业，选区发给进程内服务裁决。
use crate::world;
use mw_player::{FrameInput, MoveInput};
use mw_world::AIR;

#[test]
fn right_click_clears_then_sneak_right_click_undoes() {
    let mut w = world(101);
    let b = &mut w.bench;
    b.hold("cell_t1", 1).unwrap();
    b.hold("area_builder_l1", 1).unwrap();
    let row = [0, 1, 2].map(|x| b.at(3 + x, 3, 0));
    for x in 0..3 {
        b.set([3 + x, 3, 0], "base:stone").unwrap();
    }
    let stone = b.block_id("base:stone");
    b.game.select_area(row[0], row[2]);
    b.click().unwrap();
    b.until("框里清空、料进背包、电池用掉", |b| {
        row.iter().all(|&p| b.game.block(p) == Some(AIR))
            && b.count("stone") == 3
            && b.count("cell_t1") == 0
    })
    .unwrap();

    b.frame(FrameInput {
        use_pressed: true,
        use_held: true,
        movement: MoveInput {
            sneak: true,
            ..Default::default()
        },
        ..Default::default()
    });
    b.settle().unwrap();
    b.until("撤销", |b| {
        row.iter().all(|&p| b.game.block(p) == Some(stone)) && b.count("stone") == 0
    })
    .unwrap();

    // 机器默认受保护：跳过机器格，清掉其余普通方块并收回背包。
    b.set([4, 3, 0], "base:crusher").unwrap();
    let crusher = b.block_id("base:crusher");
    b.beats(40).unwrap();
    b.click().unwrap();
    b.until("跳过机器、清掉其余石头并收回背包", |b| {
        b.game.block(row[0]) == Some(AIR)
            && b.game.block(row[2]) == Some(AIR)
            && b.count("stone") == 2
    })
    .unwrap();
    b.beats(5).unwrap();
    for p in row {
        b.sync(p).unwrap();
    }
    assert_eq!(b.game.block(row[0]), Some(AIR));
    assert_eq!(b.game.block(row[1]), Some(crusher));
    assert_eq!(b.game.block(row[2]), Some(AIR));
    assert_eq!(b.count("stone"), 2);
}
