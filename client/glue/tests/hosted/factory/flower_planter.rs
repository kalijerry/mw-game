//! 区域种植装置：通电后把耕地种上真作物，作物照常归农田生长。
use super::flower_kit::{fill_box, row};
use crate::kit::{fill, run_ms};
use crate::{world, World};
use mw_net_glue::Stepper;
use mw_player::{CellVec, Hit};
use mw_world::{BlockPos, BlockRegistry};

const SOIL: [(i32, i32); 4] = [(-2, 0), (-3, 1), (2, 2), (4, -4)];

/// 装置所在的高度，在玩家头顶上面一层。
const Y: i32 = 3;

fn name(b: &mut Stepper, at: BlockPos) -> String {
    b.sync(at).unwrap();
    let id = b.game.block(at).expect("已加载");
    b.game.registry().def(id).expect("方块").name.clone()
}

/// 摆好装置和四块耕地，跑够播种的时间。
fn sown() -> World {
    let mut w = world(946);
    let b = &mut w.bench;
    fill_box(b, [-4, 4], [Y, Y], [-4, 4], "base:air");
    // 先装箱子：台面铺上以后从下面就看不见它了。
    for (z, item) in [(0, "seed_wheat"), (-2, "straw")] {
        b.set([1, Y, z], "base:chest").unwrap();
        let at = b.at(1, Y, z);
        fill(b, at, item, 64);
    }
    fill_box(b, [-4, 4], [Y - 1, Y - 1], [-4, 4], "base:stone");
    for (x, z) in SOIL {
        b.set([x, Y - 1, z], "base:farmland").unwrap();
    }
    b.set([0, Y, 0], "base:area_planter").unwrap();
    b.set([0, Y, -1], "base:cable").unwrap();
    b.set([0, Y, -2], "base:chaff_burner").unwrap();
    run_ms(b, 10_000);
    w
}

#[test]
fn powered_planter_sows_empty_farmland() {
    let mut w = sown();
    let b = &mut w.bench;
    for (x, z) in SOIL {
        let at = b.at(x, Y, z);
        assert_eq!(name(b, at), "base:crop_wheat_s1");
    }
    let empty = b.at(3, Y, 3);
    assert_eq!(name(b, empty), "base:air");
    let planter = b.at(0, Y, 0);
    assert_eq!(row(b, planter, "planter_sown").as_deref(), Some("4"));

    // 挖掉一株会补种。
    b.set([2, Y, 2], "base:air").unwrap();
    run_ms(b, 8000);
    let again = b.at(2, Y, 2);
    assert_eq!(name(b, again), "base:crop_wheat_s1");
}

#[test]
fn a_planted_crop_shows_its_nutrient_and_name() {
    let mut w = sown();
    let b = &mut w.bench;
    // 农田认领了这株：准星能看到养分和作物名。
    let crop = b.at(-2, Y, 0);
    assert_eq!(name(b, crop), "base:crop_wheat_s1");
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
    assert!(lines.iter().any(|l| l.contains("养分")), "{lines:?}");
    assert!(lines.iter().any(|l| l.contains("小麦")), "{lines:?}");
}
