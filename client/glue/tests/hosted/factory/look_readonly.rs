//! 准星看机器只读：向服务端问一次内容，工厂域修订和窗口内容都不变。
use super::machine_kit::{contents, place};
use crate::world;
use mw_player::{CellVec, Hit};

#[test]
fn look_info_is_read_only_and_keeps_machine_revision() {
    let mut w = world(7);
    let b = &mut w.bench;
    let at = place(b, [1, 0, -1], "base:press");
    // 窗口编码里带着服务端的工厂域修订。
    let before = contents(b, at);
    let hit = Hit {
        cell: CellVec::new(at.x, at.y, at.z),
        normal: CellVec::Y,
        distance: 2.0,
    };
    // 和桌面端一样：看一眼记下要问的格子，问服务端，装回来再画卡片。
    b.game.look_info(Some(hit), true).unwrap();
    assert_eq!(b.game.take_looked_machine(), Some(at));
    let data = b.machine(at).unwrap();
    b.game.install_looked_machine(at, data.as_deref());
    let info = b.game.look_info(Some(hit), true).expect("机器信息");
    assert_eq!(info.lines[0], "冲压机");
    assert_eq!(contents(b, at), before, "只读准星查询不应改动机器");
}
