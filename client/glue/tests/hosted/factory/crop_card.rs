//! 准星看种下的作物：名字和养分来自服务端。
use crate::world;
use mw_player::{CellVec, Hit};

#[test]
fn a_planted_crop_shows_its_name_and_nutrient() {
    let mut w = world(946);
    let b = &mut w.bench;
    b.set([2, -1, 0], "base:farmland").unwrap();
    b.hold("seed_wheat", 4).unwrap();
    b.aim([2.5, -0.01, 0.5]);
    b.click().unwrap();
    let crop = b.at(2, 0, 0);
    b.until("种下了", |b| {
        b.game.block(crop) == Some(b.block_id("base:crop_wheat_s1"))
    })
    .unwrap();
    let hit = Hit {
        cell: CellVec::new(crop.x, crop.y, crop.z),
        normal: CellVec::Y,
        distance: 2.0,
    };
    // 和桌面端一样：看一眼记下要问的格子，问服务端，装回来再画卡片。
    b.game.look_info(Some(hit), true).unwrap();
    assert_eq!(b.game.take_looked_machine(), Some(crop));
    let data = b.machine(crop).unwrap();
    b.game.install_looked_machine(crop, data.as_deref());
    let lines = b.game.look_info(Some(hit), true).unwrap().lines;
    for text in ["小麦", "养分"] {
        assert!(lines.iter().any(|l| l.contains(text)), "{lines:?}");
    }
}
