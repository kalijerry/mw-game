//! 在厂房终端上照图纸开工：创造模式整座直接放下（走桌面端按钮同一条请求）。
use crate::creative;
use crate::vehicles::carry::plain;

/// 离地几格的终端，下面垫一块。
const TERMINAL: [i32; 3] = [2, 10, 2];

#[test]
fn a_hall_print_is_raised_by_the_server() {
    // 平坦世界，图纸才不会被地形挡住。
    let mut w = plain();
    let b = &mut w.bench;
    creative(b);
    b.set(TERMINAL, "base:plant_terminal_steel").unwrap();
    b.set([1, 9, 2], "base:stone").unwrap();
    b.beats(20).unwrap();
    let at = b.at(TERMINAL[0], TERMINAL[1], TERMINAL[2]);
    let (x, y, z) = (at.x as f64 - 0.5, at.y, at.z as f64 + 0.5);
    b.command(format!("/tp {x} {y} {z}"), |b| {
        (b.game.player().body.pos.y - at.y as f64).abs() < 1.0
    })
    .unwrap();
    b.beats(20).unwrap();
    let cells = b
        .game
        .hall_plan(at, "steel_hall", 1)
        .unwrap()
        .gaps()
        .count();
    assert!(cells > 1_000, "{cells}");
    assert!(b.game.request_hall(at, "steel_hall", 1));
    for _ in 0..2000 {
        b.frame(mw_player::FrameInput::default());
        b.net.tick().unwrap();
    }
    b.settle().unwrap();
    let left = b
        .game
        .hall_plan(at, "steel_hall", 1)
        .unwrap()
        .gaps()
        .count();
    assert!(left * 10 < cells, "还差 {left}/{cells}");
}
