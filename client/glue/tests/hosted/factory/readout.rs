//! 读数件装到箱子和机器上后，准星卡片显示服务端那一格的现量和容量。
use crate::world;
use mw_net_glue::Stepper;
use mw_play::sorter_api::cover::{cover_item, CoverWant};
use mw_player::{CellVec, Hit};
use mw_world::BlockPos;

#[test]
fn a_readout_cover_shows_on_a_chest_and_a_machine() {
    let mut w = world(946);
    let b = &mut w.bench;
    for (x, block) in [(2, "base:chest"), (-2, "base:crusher")] {
        b.set([x, 0, 0], block).unwrap();
        b.beats(10).unwrap();
        let at = b.at(x, 0, 0);
        assert!(readout(b, at).is_none(), "{block} 没装读数件");
        b.hold("cover_readout", 1).unwrap();
        let spec = cover_item(2, Some(&CoverWant::Readout));
        let key = b.net.factory([at.x, at.y, at.z], 6, &spec, 1).unwrap();
        b.settle().unwrap();
        assert_eq!(b.net.outcomes.remove(&key), Some(Ok(())), "{block}");
        b.beats(5).unwrap();
        let line = readout(b, at);
        assert!(line.is_some(), "{block} 装了读数件应有读数");
    }
}

/// 和桌面端一样：看一眼记下要问什么，问服务端，装回来再画卡片。
fn readout(b: &mut Stepper, at: BlockPos) -> Option<String> {
    let hit = Hit {
        cell: CellVec::new(at.x, at.y, at.z),
        normal: CellVec::Y,
        distance: 2.0,
    };
    b.game.look_info(Some(hit), false).unwrap();
    if b.game.take_looked_chest().is_some() {
        let data = b.chest(at).unwrap();
        if let Some(data) = data {
            b.game.install_looked_box(at, &data);
        }
    }
    assert_eq!(b.game.take_looked_machine(), Some(at));
    let data = b.machine(at).unwrap();
    b.game.install_looked_machine(at, data.as_deref());
    let lines = b.game.look_info(Some(hit), false).unwrap().lines;
    lines.into_iter().find(|l| l.starts_with("读数："))
}
