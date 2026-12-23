//! 核电站辅助模块图纸（冷却塔、循环水泵房、开关站）：
//! 反应堆终端列出三张图纸，创造模式各能单独铺完，生存模式缺料停下等料、补料后继续铺完。

#![cfg(feature = "factory")]

use mw_items::{ItemStack, PlayerInv};
use mw_play::{default_items, megabuild::MegaNotice, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, Coord};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

const AUX_IDS: [&str; 3] = ["cooling_tower", "pump_house", "switchyard"];

fn settle(g: &mut VoxelGame, frames: u32) {
    for _ in 0..frames {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

/// 在空中加载范围充足的位置放好反应堆终端。
fn open() -> (VoxelGame, BlockPos) {
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 4,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 101, cfg).unwrap();
    settle(&mut g, 300);
    let feet = g.player().body.pos;
    let [x, y, z] = [feet.x, feet.y, feet.z].map(|v| v.floor() as Coord);
    let at = BlockPos::new(x + 2, y + 32, z);
    let term = g.registry().lookup("base:plant_terminal_reactor").unwrap();
    g.set_block(at, term).unwrap();
    settle(&mut g, 10);
    (g, at)
}

#[test]
fn each_nuclear_aux_module_raises_cleanly_in_creative_mode() {
    for id in AUX_IDS {
        let (mut g, at) = open();
        let page = g.site_page_at(at).unwrap();
        let keys: Vec<_> = page.actions.iter().map(|a| a.key.as_ref()).collect();
        assert_eq!(
            keys,
            [
                "print_cooling_tower",
                "print_pump_house",
                "print_switchyard"
            ]
        );
        let prints: Vec<_> = g.hall_prints(at).into_iter().map(|p| p.id).collect();
        assert_eq!(prints, AUX_IDS);
        let cells = g.hall_raise(at, id, 0, None).unwrap();
        assert!(cells > 200, "{id}: {cells}");
        let done = (0..200).any(|_| g.megabuild_tick() == Some(MegaNotice::Finished));
        assert!(done, "{id} 剩 {} 格", g.megabuild_remaining());
        assert_eq!(g.hall_plan(at, id, 0).unwrap().gaps().count(), 0, "{id}");
    }
}

#[test]
fn switchyard_pauses_when_short_and_finishes_when_restocked() {
    let (mut g, at) = open();
    let depot = at.offset([0, 0, -4]);
    let depot_block = g.registry().lookup(mw_crew::DEPOT_BLOCK).unwrap();
    g.set_block(depot, depot_block).unwrap();
    let spot = g.registry().lookup("base:chest").unwrap();
    let stores = [depot, depot.offset([-2, 0, 0]), depot.offset([-4, 0, 0])];
    for pos in &stores[1..] {
        g.set_block(*pos, spot).unwrap();
    }
    let chests = stores.map(|pos| g.chest_at(pos).unwrap());
    let mut need: BTreeMap<_, u32> = BTreeMap::new();
    for (_, block) in g.hall_plan(at, "switchyard", 0).unwrap().gaps() {
        let item = g.bindings().item_of(block).expect("图上块都要有物品");
        *need.entry(item).or_default() += 1;
    }
    let (items, _) = default_items().unwrap();
    // 故意扣留第一种材料，确认缺料时停下等料。
    let (&held_item, &held_count) = need.iter().next().unwrap();
    for (&item, &n) in &need {
        let mut left = if item == held_item { 0 } else { n };
        for chest in &chests {
            left -= chest.write().unwrap().give(ItemStack::new(item, left));
        }
        assert_eq!(left, 0, "箱子不够装");
    }
    let mut inv = PlayerInv::new();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let from = [depot.x, depot.y, depot.z];
    let total = g.hall_raise(at, "switchyard", 0, Some(from)).unwrap();
    assert_eq!(total as u32, need.values().sum::<u32>());
    let paused = (0..600).any(|_| {
        g.crew_tick(100, &mut s);
        g.megabuild_tick();
        !g.megabuild_missing().is_empty()
    });
    assert!(paused, "应报出缺料清单");
    assert!(g.megabuild_remaining() > 0, "缺料时不该完工");

    let mut left = held_count;
    for chest in &chests {
        left -= chest.write().unwrap().give(ItemStack::new(held_item, left));
    }
    assert_eq!(left, 0, "补料箱子不够装");
    let done = (0..6_000).any(|_| {
        g.crew_tick(100, &mut s);
        g.megabuild_tick() == Some(MegaNotice::Finished)
    });
    assert!(
        done,
        "补料后剩 {} 格，缺 {:?}",
        g.megabuild_remaining(),
        g.megabuild_missing()
    );
    let empty =
        |s: &Arc<RwLock<mw_play::Chest>>| s.read().unwrap().slots().iter().all(Option::is_none);
    assert!(chests.iter().all(empty), "料应当正好用完");
    assert_eq!(g.hall_plan(at, "switchyard", 0).unwrap().gaps().count(), 0);
}
