//! 跨模块接线集成测试：工位组管理、物料账、产线节拍、故障拒收、存档边界与 64 位远坐标。

use std::collections::BTreeSet;

use mw_coord::Coord;
use mw_machine::{FluidIo, Mode, Recipe};
use mw_plant_line::{Conditions, DeviceKey, GroupId, Line, Port, Res, Stock, TICK_MS};

fn item_recipe(id: u32, ins: &[(u32, u32)], outs: &[(u32, u32)], modes: &[(u64, u64)]) -> Recipe {
    let modes = modes.iter().map(|&(d, p)| Mode {
        duration_ms: d,
        power: p,
    });
    Recipe {
        id,
        min_tier: 1,
        inputs: ins.to_vec(),
        outputs: outs.to_vec(),
        fluids: FluidIo::default(),
        modes: modes.collect(),
    }
}

fn fluid_recipe(id: u32, in_f: &[(u32, u32)], out_f: &[(u32, u32)], ms: u64, power: u64) -> Recipe {
    Recipe {
        id,
        min_tier: 1,
        inputs: Vec::new(),
        outputs: Vec::new(),
        fluids: FluidIo {
            inputs: in_f.to_vec(),
            outputs: out_f.to_vec(),
            ..FluidIo::default()
        },
        modes: vec![Mode {
            duration_ms: ms,
            power,
        }],
    }
}

fn key(x: Coord, y: Coord, z: Coord) -> DeviceKey {
    [x, y, z]
}

fn open_all(line: &Line, power: u64) -> Conditions {
    let open = line.groups().map(|(id, _)| (id.clone(), vec![])).collect();
    Conditions {
        power,
        open,
        ..Conditions::default()
    }
}

#[test]
fn invalid_recipes_and_modes_are_rejected_without_mutating_line() {
    let port = Port { per_second: 100 };
    let mut line = Line::new(port, port, 32);
    let at = key(0, 0, 0);
    let valid = item_recipe(1, &[(10, 1)], &[(20, 1)], &[(200, 4)]);
    let bad_no_modes = item_recipe(2, &[(10, 1)], &[(20, 1)], &[]);
    let bad_mode = item_recipe(3, &[(10, 1)], &[(20, 1)], &[(0, 4)]);

    assert!(line.add_device(at, "press", &valid, 1).is_err());
    assert!(line.add_device(at, "press", &bad_no_modes, 0).is_err());
    assert!(line.add_device(at, "press", &bad_mode, 0).is_err());
    assert!(line.add_alternate(at, "press", &valid, 100).is_err());
    assert_eq!(line.groups().count(), 0);
    assert!(!line.makes(Res::Item(20)) && !line.uses(Res::Item(10)));

    line.add_device(at, "press", &valid, 0).unwrap();
    assert!(line.add_alternate(at, "press", &bad_no_modes, 100).is_err());
    assert!(line.add_alternate(at, "press", &bad_mode, 100).is_err());
    assert_eq!(line.groups().count(), 1);
    assert_eq!(line.full_power(), 4);
}

#[test]
fn move_device_transfers_shared_stock_and_releases_orphan_stock() {
    let port = Port { per_second: 1000 };
    let mut line = Line::new(port, port, 64);
    let r1 = item_recipe(1, &[(10, 2), (11, 1)], &[(20, 1)], &[(400, 2)]);
    let r2 = item_recipe(2, &[(10, 1)], &[(21, 1)], &[(400, 2)]);
    let at = key(10, 0, -5);

    let g1 = line.add_device(at, "mill", &r1, 0).unwrap();
    line.offer(Res::Item(10), 4);
    line.offer(Res::Item(11), 3);
    line.advance(TICK_MS, &open_all(&line, 10));
    assert_eq!(line.group(&g1).unwrap().busy(), 1);

    // 换组后撤销在制批次退回原料：10 仍被新组使用留在库存，11 无人使用移入待发。
    let g2 = line.move_device(at, "mill", &r2, 0).unwrap();
    assert!(line.group(&g1).is_none());
    assert!(line.group(&g2).is_some());
    assert!(line.uses(Res::Item(10)));
    assert!(!line.uses(Res::Item(11)));
    assert_eq!(line.ledger.reserved, Stock::new());
    assert_eq!(line.ledger.stock.get(&Res::Item(10)), Some(&4));
    assert_eq!(line.ledger.stock.get(&Res::Item(11)), None);
    assert_eq!(line.ledger.ready.get(&Res::Item(11)), Some(&3));

    line.advance(1_000, &Conditions::default());
    assert_eq!(line.ledger.delivered.get(&Res::Item(11)), Some(&3));
    line.collect(Res::Item(11), 3);
    assert!(line.ledger.delivered.is_empty());
}

#[test]
fn retune_refunds_running_batches_and_ignores_invalid_requests() {
    let port = Port { per_second: 1000 };
    let mut line = Line::new(port, port, 64);
    let r = item_recipe(1, &[(10, 2)], &[(20, 1)], &[(500, 2), (200, 6)]);
    let g = line.add_device(key(0, 0, 0), "kiln", &r, 0).unwrap();
    let missing = GroupId {
        model: "kiln".to_owned(),
        recipe: 99,
    };

    line.offer(Res::Item(10), 4);
    line.advance(TICK_MS, &open_all(&line, 10));
    assert_eq!(line.group(&g).unwrap().busy(), 1);
    assert_eq!(line.ledger.reserved.get(&Res::Item(10)), None);
    assert_eq!(line.ledger.reserved.get(&Res::Item(20)), Some(&1));

    // 无效档位与不存在的组均不产生副作用。
    line.retune(&g, &r, 5);
    line.retune(&missing, &r, 1);
    assert_eq!(line.group(&g).unwrap().busy(), 1);
    assert_eq!(line.group(&g).unwrap().power(), 2);

    // 切换到高速档：撤销在制批并退料，随后按新节拍推进。
    line.retune(&g, &r, 1);
    assert_eq!(line.group(&g).unwrap().busy(), 0);
    assert_eq!(line.group(&g).unwrap().power(), 6);
    assert_eq!(line.ledger.stock.get(&Res::Item(10)), Some(&4));
    assert!(line.ledger.reserved.is_empty());

    let cond = open_all(&line, 6);
    line.advance(200, &cond);
    assert_eq!(line.ledger.delivered.get(&Res::Item(20)), Some(&1));
}

#[test]
fn extra_ms_accelerates_without_increasing_power_and_partial_power_conserves_goods() {
    let port = Port { per_second: 1000 };
    let mut line = Line::new(port, port, 64);
    let r = item_recipe(1, &[(10, 1)], &[(20, 2)], &[(300, 5)]);
    line.add_device(key(0, 0, 0), "cut", &r, 0).unwrap();
    line.add_device(key(1, 0, 0), "cut", &r, 0).unwrap();
    line.offer(Res::Item(10), 2);

    // 电力只够 1 台满载，每刻额外推进 100ms（合计 150ms/刻），2 刻即可产出第一批。
    let mut cond = open_all(&line, 5);
    cond.extra_ms = 100;
    line.advance(2 * TICK_MS, &cond);
    assert_eq!(line.ledger.delivered.get(&Res::Item(20)), Some(&2));
    assert_eq!(line.ledger.reserved.get(&Res::Item(20)), Some(&2));

    // 第二批在接下来 2 刻内完成，全程物料严格守恒。
    line.advance(2 * TICK_MS, &cond);
    assert_eq!(line.ledger.delivered.get(&Res::Item(20)), Some(&4));
    assert!(line.ledger.stock.is_empty() && line.ledger.reserved.is_empty());
}

#[test]
fn absorb_blocked_and_short_reflect_buffer_and_internal_consumption() {
    let port = Port { per_second: 1000 };
    let mut line = Line::new(port, port, 2);
    let r = item_recipe(1, &[(10, 2)], &[(20, 1)], &[(100, 2)]);
    let g = line.add_device(key(0, 0, 0), "pack", &r, 0).unwrap();

    assert_eq!(line.short(&g).collect::<Vec<_>>(), vec![Res::Item(10)]);
    let mut incoming = Stock::new();
    incoming.insert(Res::Item(10), 2);
    incoming.insert(Res::Item(20), 2);
    line.absorb(incoming);

    assert_eq!(line.ledger.stock.get(&Res::Item(10)), Some(&2));
    assert_eq!(line.ledger.ready.get(&Res::Item(20)), Some(&2));
    assert_eq!(line.short(&g).count(), 0);
    assert_eq!(line.blocked(&g), Some(Res::Item(20)));
    assert!(line.makes(Res::Item(20)));

    // 出口被 held 住时，blocked 维持阻塞；放行后清空待发并解除阻塞。
    let mut cond = open_all(&line, 10);
    cond.held.insert(Res::Item(20));
    line.advance(TICK_MS, &cond);
    assert_eq!(line.blocked(&g), Some(Res::Item(20)));
    assert_eq!(line.ledger.ready.get(&Res::Item(20)), Some(&2));

    cond.held.clear();
    line.advance(TICK_MS, &cond);
    assert_eq!(line.blocked(&g), None);
    assert_eq!(line.ledger.delivered.get(&Res::Item(20)), Some(&2));
}

#[test]
fn coarse_and_fine_steps_match_with_fluids_held_and_extra_ms() {
    let run = |slice: u64| {
        let port = Port { per_second: 20 };
        let mut line = Line::new(port, port, 8);
        let r = fluid_recipe(4, &[(1, 100)], &[(2, 200)], 200, 3);
        let g = line.add_device(key(0, 0, 0), "pump", &r, 0).unwrap();
        let mut cond = Conditions {
            power: 6,
            open: [(g, Vec::new())].into(),
            held: BTreeSet::new(),
            extra_ms: 50,
        };
        line.offer(Res::Fluid(1), 600);
        let total = 2_000;
        let mut elapsed = 0;
        while elapsed < total {
            let dt = slice.min(total - elapsed);
            // 前半段堵住流体 2，后半段放行，校验不同分步切分下结果一致。
            if elapsed < 1_000 {
                cond.held.insert(Res::Fluid(2));
            } else {
                cond.held.clear();
            }
            line.advance(dt, &cond);
            elapsed += dt;
        }
        line.save()
    };

    let coarse = run(1_000);
    let fine = run(25);
    assert_eq!(coarse, fine);
}

#[test]
fn restore_drops_orphaned_groups_and_rejects_corrupted_bytes() {
    let port = Port { per_second: 1000 };
    let r1 = item_recipe(1, &[(10, 1)], &[(20, 1)], &[(400, 2)]);
    let r2 = item_recipe(2, &[(11, 1)], &[(21, 1)], &[(400, 2)]);

    let mut source = Line::new(port, port, 16);
    source.add_device(key(0, 0, 0), "lathe", &r1, 0).unwrap();
    source.add_device(key(1, 0, 0), "lathe", &r2, 0).unwrap();
    source.offer(Res::Item(10), 1);
    source.offer(Res::Item(11), 1);
    source.advance(TICK_MS, &open_all(&source, 10));
    let snapshot = source.save();

    // 恢复时少了 r2 组：对应批次被丢弃并释放其出库预留，r1 保持不变。
    let mut partial = Line::new(port, port, 16);
    partial.add_device(key(0, 0, 0), "lathe", &r1, 0).unwrap();
    partial.restore(&snapshot).unwrap();
    assert_eq!(partial.ledger.reserved.get(&Res::Item(20)), Some(&1));
    assert_eq!(partial.ledger.reserved.get(&Res::Item(21)), None);

    // 损坏数据（错误版本、截断、末尾多字节）整体拒绝，不污染状态。
    let before = partial.save();
    assert!(partial.restore(&[]).is_err());
    assert!(partial.restore(&before[..before.len() - 1]).is_err());
    let mut bad_ver = before.clone();
    bad_ver[0] = 255;
    assert!(partial.restore(&bad_ver).is_err());
    let mut trailing = before.clone();
    trailing.push(0);
    assert!(partial.restore(&trailing).is_err());
    assert_eq!(partial.save(), before);
}

#[test]
fn far_64bit_coords_order_round_robin_and_isolate_devices() {
    let port = Port { per_second: 1000 };
    let mut line = Line::new(port, port, 64);
    let r_low = item_recipe(1, &[(10, 1)], &[(20, 1)], &[(200, 1)]);
    let r_high = item_recipe(2, &[(10, 1)], &[(21, 1)], &[(200, 1)]);

    let far_neg = key(Coord::MIN, -1_000_000_000_000, Coord::MAX);
    let far_pos = key(Coord::MAX, 1_000_000_000_000, Coord::MIN);
    let g_neg = line.add_device(far_neg, "bot", &r_low, 0).unwrap();
    let g_pos = line.add_device(far_pos, "bot", &r_high, 0).unwrap();

    // 只有 1 份原料时按最小 64 位坐标排序，far_neg 优先开工。
    line.offer(Res::Item(10), 1);
    line.advance(TICK_MS, &open_all(&line, 10));
    assert_eq!(line.group(&g_neg).unwrap().busy(), 1);
    assert_eq!(line.group(&g_pos).unwrap().busy(), 0);

    assert!(line.remove_device(far_neg));
    assert!(!line.remove_device(key(0, 0, 0)));
    assert_eq!(line.ledger.stock.get(&Res::Item(10)), Some(&1));
    assert_eq!(line.dismantle().get(&Res::Item(10)), Some(&1));
}
