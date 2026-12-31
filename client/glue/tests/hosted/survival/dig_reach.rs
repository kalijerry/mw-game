//! 跳起来够高处的方块：服务端手里还是起跳前的位置，不能说“太远”再还原。
use crate::{creative, world};
use mw_player::FrameInput;
use mw_world::AIR;

#[test]
fn digging_at_the_top_of_a_jump_is_not_rolled_back() {
    let mut w = world(2026);
    let b = &mut w.bench;
    creative(b);
    // 方块底面比站着时的眼睛高 5.38 格：站着够不到，跳起来够得到。
    b.set([0, 7, 0], "base:stone").unwrap();
    let block = b.at(0, 7, 0);
    b.net.enable_virtual_clock();
    b.beats(5).unwrap();
    b.aim([0.5, 30., 0.5]);
    let mut jump = FrameInput::default();
    jump.movement.jump = true;
    let ground = b.game.player().body.pos.y;
    // 只走帧、不推服务端：它手里一直是起跳前的位置。
    for _ in 0..60 {
        b.frame(jump);
        if b.game.player().body.pos.y >= ground + 0.7 {
            break;
        }
    }
    assert!(
        b.game.player().body.pos.y >= ground + 0.7,
        "没跳起来：{}",
        b.game.player().body.pos.y - ground
    );
    b.frame(FrameInput {
        attack_held: true,
        ..jump
    });
    assert_eq!(b.game.block(block), Some(AIR), "本机应当已经挖掉");
    b.beats(10).unwrap();
    assert_eq!(b.game.block(block), Some(AIR), "服务端拒绝后还原了");
}
