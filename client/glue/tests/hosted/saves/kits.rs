//! “整车”物品：拿着右键地面，服务端放下整车、扣掉一件。
use crate::{world, World};

#[test]
fn right_clicking_the_ground_with_a_kit_puts_a_truck_there() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    // 天然地形起伏不定，车头前面另铺一块够大的平地。
    for dx in -3..=3 {
        for dz in -9..=-1 {
            b.set([dx, -1, dz], "base:stone").unwrap();
            for dy in 0..5 {
                b.set([dx, dy, dz], "base:air").unwrap();
            }
        }
    }
    let item = mw_vehicle_plan::item_of("truck");
    b.hold(&item, 1).unwrap();
    b.aim([0.5, 0.0, -1.5]);
    b.click().unwrap();
    b.beats_until("车出来", 100, |b| b.game.vehicles().len() == 1)
        .unwrap();
    b.until("扣掉一件", |b| b.count(&item) == 0).unwrap();
}
