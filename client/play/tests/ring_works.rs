//! 三格宽的整机在大环上放得下、拿得起。其余环上机器的用例在
//! `client/glue/tests/hosted/vehicles/ring_cargo.rs` 和 `ring_works.rs`。
#![cfg(feature = "factory")]
mod kit;
#[allow(dead_code)] // 场地工具只用到一部分。
mod ring_site;

use mw_items::ItemStack;
use mw_world::{BlockPos, Coord};
use ring_site::{click, idle, Site};
use std::path::PathBuf;

const COAL: u32 = 12;

fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mw-ring-works-{name}-{}", std::process::id()))
}

/// 粉碎机里还剩的料（算上在做的）和做好的粉。
fn held(y: &mut Site, at: BlockPos) -> Option<(u32, u32)> {
    let (coal, dust) = (y.item("coal").0, y.item("powder_coal").0);
    y.game.industry().unwrap().read_machine(at, |unit| {
        let doing = unit.capture().batches.into_iter().flat_map(|b| b.inputs);
        let doing: u32 = doing.filter(|i| i.0 == coal).map(|i| i.1).sum();
        (unit.input.count(coal) + doing, unit.output.count(dust))
    })
}

/// 三格宽、三格高、两格深的整机：放在身前，点哪一格都能开，一格被占就放不下，挖一格整台到手。
#[test]
fn a_wide_machine_goes_down_whole_and_comes_up_whole() {
    let dir = folder("wide");
    let mut y = Site::new(&dir);
    let (mill, coal) = (y.item("crusher_t3"), y.item("coal"));
    let ahead = |y: &mut Site, pitch: f32| y.game.player_mut().look.pitch = pitch;
    let solid = |y: &Site| {
        let feet = y.game.on_space().unwrap().1;
        let [u, s] = [feet.x, feet.z].map(|v| v.floor() as Coord);
        let near =
            (-8..=8).flat_map(|x| (0..5).flat_map(move |h| (-8..=8).map(move |z| (x, h, z))));
        let cells = near.map(|(x, h, z)| BlockPos::new(u + x, h, s + z));
        let full = |p: &BlockPos| y.game.space_block(y.key, *p) != Some(mw_world::AIR);
        cells.filter(full).collect::<Vec<_>>()
    };
    y.inv.inv.set(0, Some(ItemStack::new(mill, 2)));
    ahead(&mut y, -0.35);
    y.run(&click(), 1);
    y.run(&idle(), 5);
    let body = solid(&y);
    assert_eq!(body.len(), 18, "整台都放下了");
    assert_eq!(y.inv.inv.count(mill), 1);

    // 贴着机身再放一台，后排会压到刚放的那台。
    ahead(&mut y, -0.5);
    y.run(&click(), 1);
    y.run(&idle(), 5);
    assert_eq!(solid(&y), body, "放不下时一格也不动");
    assert_eq!(y.inv.inv.count(mill), 1);

    // 平视对着的是会动的颚板，不挡人但点得中。
    ahead(&mut y, 0.0);
    let at = y.run(&click(), 1).opened.expect("点机身能打开");
    let shop = y.game.industry().unwrap();
    let put = shop.with_machine(at, |unit| unit.input.insert(coal.0, COAL));
    assert_eq!(put, Some(COAL));
    y.inv.inv.set(0, None);
    let aim = y.game.space_aim().unwrap().cell;
    y.dig(BlockPos::new(aim[0], aim[1], aim[2]));
    assert!(solid(&y).is_empty(), "一格也没留下");
    assert_eq!(held(&mut y, at), None);
    assert_eq!((y.held(mill), y.held(coal)), (1, COAL));
    drop(y);
    let _ = std::fs::remove_dir_all(&dir);
}
