//! 核电站辅助模块图纸（冷却塔、循环水泵房、开关站）：
//! 反应堆终端列出三张图纸，创造模式各能单独铺完，生存模式缺料停下等料、补料后继续铺完。
use super::flower_kit::page;
use crate::kit::{fill, held};
use crate::{creative, feet, view};
use mw_net_glue::Stepper;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use std::collections::BTreeMap;

const AUX_IDS: [&str; 3] = ["cooling_tower", "pump_house", "switchyard"];
/// 终端所在的高度（相对出生点）。
const UP: i32 = 32;

/// 站在半空一格石头上的台架，身前放好反应堆终端；`bench` 先于目录丢弃。
struct High {
    bench: Stepper,
    at: BlockPos,
    _tmp: tempfile::TempDir,
}

fn open() -> High {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    mw_network::authority::create_world(&dir, 101).unwrap();
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 4,
        ..view()
    };
    let mut b = Stepper::open(&dir, cfg).unwrap();
    // 高处的区块要走几拍才载入，没载入时 `/setblock` 会被拒。
    b.beats(40).unwrap();
    b.set([0, UP - 1, -3], "base:stone").unwrap();
    let p = b.at(0, UP, -3);
    let line = format!("/tp {} {} {}", p.x as f64 + 0.5, p.y, p.z as f64 + 0.5);
    b.command(line, |b| {
        let now = feet(b);
        now.x == p.x && now.z == p.z && (now.y - p.y).abs() <= 1
    })
    .unwrap();
    b.set([2, UP, 0], "base:plant_terminal_reactor").unwrap();
    b.beats(10).unwrap();
    let at = b.at(2, UP, 0);
    High {
        bench: b,
        at,
        _tmp: tmp,
    }
}

fn gaps(b: &Stepper, at: BlockPos, id: &str) -> usize {
    b.game.hall_plan(at, id, 0).unwrap().gaps().count()
}

/// 下令开工，命令发到并收到回执；世界不走拍。
fn raise(b: &mut Stepper, at: BlockPos, id: &str) {
    assert!(b.game.request_hall(at, id, 0));
    b.frame(Default::default());
    b.settle().unwrap();
}

/// 走拍直到公告里出现 `text`，最多 `max` 拍。
fn hear(b: &mut Stepper, text: &str, max: usize) {
    let found = |b: &mut Stepper| b.net.told.iter().any(|t| t.contains(text));
    let waited = b.beats_until(text, max, found);
    assert!(waited.is_ok(), "{waited:?} {:?}", b.net.told);
}

#[test]
fn each_nuclear_aux_module_raises_cleanly_in_creative_mode() {
    for id in AUX_IDS {
        let mut high = open();
        let (b, at) = (&mut high.bench, high.at);
        creative(b);
        let shown = page(b, at).expect("终端应有页面");
        let keys: Vec<_> = shown.actions.iter().map(|a| a.key.as_ref()).collect();
        assert_eq!(
            keys,
            [
                "print_cooling_tower",
                "print_pump_house",
                "print_switchyard"
            ]
        );
        let prints: Vec<_> = b.game.hall_prints(at).into_iter().map(|p| p.id).collect();
        assert_eq!(prints, AUX_IDS);
        let cells = gaps(b, at, id);
        assert!(cells > 200, "{id}: {cells}");
        raise(b, at, id);
        hear(b, &format!("创造模式直接搭建，共 {cells} 格"), 100);
        hear(b, "搭建完成", 400);
        b.until("方块到齐", |b| gaps(b, at, id) == 0).unwrap();
    }
}

#[test]
fn switchyard_pauses_when_short_and_finishes_when_restocked() {
    let mut high = open();
    let (b, at) = (&mut high.bench, high.at);
    let depot = at.offset([0, 0, -4]);
    let stores = [depot, depot.offset([-2, 0, 0]), depot.offset([-4, 0, 0])];
    b.set([2, UP, -4], mw_crew::DEPOT_BLOCK).unwrap();
    b.set([0, UP, -4], "base:chest").unwrap();
    b.set([-2, UP, -4], "base:chest").unwrap();
    b.beats(10).unwrap();
    let mut need: BTreeMap<_, u32> = BTreeMap::new();
    for (_, block) in b.game.hall_plan(at, "switchyard", 0).unwrap().gaps() {
        let item = b.game.bindings().item_of(block);
        *need.entry(item.expect("图上块都要有物品")).or_default() += 1;
    }
    let total: u32 = need.values().sum();
    // 故意扣留第一种材料，确认缺料时停下等料。
    let (&held_item, &held_count) = need.iter().next().unwrap();
    // 工程仓第一格放施工机器人。
    fill(b, depot, mw_crew::BUILDER_ITEM, 1);
    let mut slot = 1;
    let mut put = |b: &mut Stepper, item, mut left: u32| {
        let key = b.items.get(item).key.clone();
        while left > 0 {
            let take = left.min(b.items.max_stack(item));
            assert!(slot < 27 * stores.len(), "箱子不够装");
            fill(b, stores[slot / 27], &key, take);
            left -= take;
            slot += 1;
        }
    };
    for (&item, &n) in &need {
        if item != held_item {
            put(b, item, n);
        }
    }
    raise(b, at, "switchyard");
    hear(b, &format!("已派飞行机搭建，共 {total} 格"), 100);
    hear(b, "缺料暂停", 1_200);
    assert!(gaps(b, at, "switchyard") > 0, "缺料时不该完工");
    assert!(
        !b.net.told.iter().any(|t| t.contains("搭建完成")),
        "缺料时不该完工"
    );

    put(b, held_item, held_count);
    hear(b, "搭建完成", 12_000);
    b.until("方块到齐", |b| gaps(b, at, "switchyard") == 0)
        .unwrap();
    for store in stores {
        for &item in need.keys() {
            let key = b.items.get(item).key.clone();
            assert_eq!(held(b, store, &key), 0, "料应当正好用完：{key}");
        }
    }
}
