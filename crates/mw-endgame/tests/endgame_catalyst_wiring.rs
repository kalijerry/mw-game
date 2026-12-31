//! 终局催化熔炉、汇聚度、里程碑、致密压缩档案与恒星核心/熔炉的接线集成测试。

use mw_coord::Coord;
use mw_endgame::archive::{
    star_marks, Atlas, Collector, Compressor, Material, Missing, PARTICLE_MS,
};
use mw_endgame::catalyst::{Blocked, Forge as CatalystForge, Mode};
use mw_endgame::catalyst_focus::{Focus, BUILD_MS, GRACE_MS, LONG_GRACE_MS};
use mw_endgame::catalyst_milestones::{
    Node as MilestoneNode, Nodes, BATCH_STEPS, FED_STEPS, FULL_STEPS, NODE_COST,
};
use mw_endgame::star_core::{Core, CoreSaved, IgniteError, Perks, DIVISOR, IGNITE_FUEL, MAX_LEVEL};
use mw_endgame::star_forge::{Bay, Blocked as StarBlocked, Forge as StarForge, Recipe};
use std::collections::BTreeMap;

fn cat_forge(parallel: u32, regen: u32, cat: u64, cap: u64) -> CatalystForge {
    let mut f = CatalystForge::new(parallel, regen, cat, cap);
    f.converge_array = true;
    f
}

fn mat(key: u32, target: u64, family: u16) -> Material {
    Material {
        key,
        target,
        family,
    }
}

fn check_cat_conservation(f: &CatalystForge, initial_ml: u64) {
    let (cost, residue) = f.batch_ml();
    let loss = cost - residue;
    let in_flight_res: u64 = f.save().running.iter().map(|r| r.1).sum();
    let accounted = f.catalyst_ml
        + f.residue_ml
        + in_flight_res
        + (u64::from(f.done) + f.in_flight() as u64) * loss;
    assert_eq!(accounted, initial_ml);
}

#[test]
fn catalyst_focus_milestones_and_mode_wiring() {
    let mut nodes = Nodes::default();
    assert_eq!(nodes.earned(0, 0), 0);
    assert_eq!(
        MilestoneNode::ALL.map(MilestoneNode::key),
        ["build", "hold", "power", "thrift", "fast"]
    );
    // 未达里程碑时拒绝点亮任何节点且状态不变。
    assert!(!nodes.toggle(MilestoneNode::Hold, BATCH_STEPS[0] - 1, FED_STEPS[0] - 1));
    assert_eq!((nodes.picked, nodes.spent()), (0, 0));

    // 三轨各一级共 3 点，仅够点亮 1 个节点（NODE_COST = 2）。
    nodes.full_ms = FULL_STEPS[0];
    let (batches, fed) = (BATCH_STEPS[0], FED_STEPS[0]);
    assert_eq!(nodes.earned(batches, fed), 3);
    assert!(nodes.toggle(MilestoneNode::Hold, batches, fed));
    assert!(nodes.has(MilestoneNode::Hold));
    assert_eq!(nodes.spent(), NODE_COST);
    assert!(!nodes.toggle(MilestoneNode::Thrift, batches, fed));

    // Hold 节点接入长宽限时间：停机 10 分钟不掉，再停 5 分钟退回 10 分钟充能。
    let mut focus = Focus::default();
    focus.run(BUILD_MS);
    let grace = if nodes.has(MilestoneNode::Hold) {
        LONG_GRACE_MS
    } else {
        GRACE_MS
    };
    focus.rest_after(LONG_GRACE_MS, grace);
    assert_eq!(focus.charge_ms, BUILD_MS);
    focus.rest_after(300_000, grace);
    assert_eq!(
        (focus.charge_ms, focus.permille()),
        (BUILD_MS - 600_000, 916)
    );

    // 退掉 Hold 后切到 Thrift，验证省液与汇聚度钳制。
    assert!(nodes.toggle(MilestoneNode::Hold, batches, fed));
    assert!(nodes.toggle(MilestoneNode::Thrift, batches, fed));
    assert_eq!(nodes.spent(), NODE_COST);
    assert_eq!(Mode::Focus(1_500).permille(), 1_000);
    assert_eq!(Mode::Focus(1_500).cost_ml(), Mode::Converge.cost_ml());

    let initial = 20_000;
    let mut f = cat_forge(2, 1, initial, 50_000);
    f.thrift = nodes.has(MilestoneNode::Thrift);
    assert!(f.set_mode(Mode::Focus(focus.permille())));
    assert_eq!(f.cap(), 3);
    f.waiting = 5;
    f.advance(25_000);
    check_cat_conservation(&f, initial);
    assert!(f.done >= 3);
}

#[test]
fn catalyst_rejections_step_determinism_and_save_roundtrip() {
    // 没装汇聚阵列拒绝 Focus(>0)，在制时拒绝切模式，残液罐容量计入在制预留。
    let mut f = CatalystForge::new(2, 1, 5_000, 1_500);
    assert!(!f.set_mode(Mode::Focus(100)));
    assert!(f.set_mode(Mode::Focus(0)));
    f.waiting = 2;
    f.advance(10);
    assert_eq!(f.in_flight(), 1);
    assert_eq!(f.blocked(), Some(Blocked::ResidueSpace { missing_ml: 300 }));
    f.converge_array = true;
    assert!(!f.set_mode(Mode::Normal));

    // 整段推进 vs 多步长+中途存档读档结果一致，且预览匹配实际完工时刻。
    let initial = 12_000;
    let mut single = cat_forge(1, 2, initial, 10_000);
    single.thrift = true;
    assert!(single.set_mode(Mode::Focus(500)));
    let preview = single.preview(4);
    single.waiting = 4;
    single.advance(90_000);

    let mut stepped = cat_forge(1, 2, initial, 10_000);
    stepped.thrift = true;
    assert!(stepped.set_mode(Mode::Focus(500)));
    stepped.waiting = 4;
    let (steps, mut elapsed, mut idx) = ([1u64, 7, 13, 250, 1_000, 3_333], 0u64, 0usize);
    while elapsed < 90_000 {
        let dt = steps[idx % steps.len()].min(90_000 - elapsed);
        stepped.advance(dt);
        elapsed += dt;
        idx += 1;
        if idx == 17 {
            let saved = stepped.save();
            let mut restored = cat_forge(1, 2, 0, 10_000);
            restored.thrift = true;
            restored.load(&saved);
            stepped = restored;
        }
    }
    assert_eq!(stepped.save(), single.save());
    assert_eq!(stepped.done, 4);
    assert_eq!(
        preview.finish_ms,
        single.starts[3] + u64::from(single.batch_ms)
    );
    check_cat_conservation(&single, initial);
    check_cat_conservation(&stepped, initial);
}

#[test]
fn archive_compressor_atlas_collector_conservation_and_rejections() {
    let mats = vec![mat(10, 5, 1), mat(20, 7, 2), mat(30, 4, 3)];
    let (mut a, mut b) = (Compressor::new(mats.clone()), Compressor::new(mats.clone()));
    // 读档材料数不符时拒绝且保持原状态。
    let mut bad = a.save();
    bad.progress.push(99);
    assert!(!a.load(bad));
    assert_eq!(a.progress(0), 0);

    let (initial, mut sup_a, mut sup_b) = ([20u64, 15, 9], [20u64, 15, 9], [20u64, 15, 9]);
    let take = |sup: &mut [u64; 3], i: usize| {
        if sup[i] == 0 {
            return false;
        }
        sup[i] -= 1;
        true
    };
    let made_a = a.advance(500, |i| take(&mut sup_a, i));
    let mut made_b = Vec::new();
    for _ in 0..50 {
        made_b.extend(b.advance(10, |i| take(&mut sup_b, i)));
    }
    assert_eq!((&made_a, a.save(), sup_a), (&made_b, b.save(), sup_b));

    let mut atlas = Atlas::new(vec![1, 2, 3, 4]);
    let mut produced = [0u64; 3];
    for core in &made_a {
        let idx = mats.iter().position(|m| m.key == core.material).unwrap();
        produced[idx] += 1;
        atlas.add(mats[idx].family);
    }
    for i in 0..3 {
        assert_eq!(
            initial[i] - sup_a[i],
            produced[i] * mats[i].target + a.progress(i)
        );
    }
    assert_eq!(atlas.alloy_check(), Err(Missing::Families(vec![4])));
    atlas.add(4);
    assert!(atlas.alloy_check().is_ok());

    // 微粒收集器断电保留进度与存档往返守恒。
    let mut col = Collector::new(2);
    let mut got = col.advance(100_000, true);
    let saved = col.save();
    got += col.advance(999_999, false);
    assert_eq!(col.progress_ms(), saved);
    let mut col2 = Collector::new(2);
    col2.load(saved);
    got += col2.advance(500_000, true);
    assert_eq!(
        600_000u64 * u64::from(col2.units),
        got * PARTICLE_MS + col2.progress_ms()
    );

    assert_eq!(star_marks(0, 0), 0);
    assert_eq!(star_marks(7, 8), 0);
    assert_eq!(star_marks(1, 2), 2);
    assert_eq!((star_marks(2, 2), star_marks(4, 2)), (1, 1));
}

#[test]
fn star_core_and_forge_conservation_rejections_and_far_coord_isolation() {
    let perks = Perks {
        smelt_parallel_k: true,
        melt_parallel_k: true,
        plasma_parallel: 2,
        cycle_cut_pct: 95,
        fuel_saving_pct: 20,
        ignite_discount: 40,
        heat_bonus: 500,
        fast_marks: true,
    };
    let mut core = Core::new();
    assert!(!core.set_level(2));
    assert_eq!(core.ignite(0, &perks), Err(IgniteError::BadLevel));
    assert_eq!(
        core.ignite(MAX_LEVEL + 1, &perks),
        Err(IgniteError::BadLevel)
    );
    assert_eq!(core.ignite_free(0), Err(IgniteError::BadLevel));
    core.feed(IGNITE_FUEL - perks.ignite_discount - 1);
    assert_eq!(
        core.ignite(1, &perks),
        Err(IgniteError::NeedFuel { missing: 1 })
    );
    assert!(!core.lit() && core.stock() == 59);

    // 读档越界字段会被钳制到合法范围。
    core.load(CoreSaved {
        lit: true,
        level: 99,
        stock: u64::MAX,
        acc: DIVISOR + 123,
        burned: u64::MAX,
        batches: u64::MAX,
    });
    assert_eq!(
        (core.level(), core.acc(), core.stock()),
        (MAX_LEVEL, 123, u64::MAX / 2)
    );

    // 舱并行与 cycle_cut 90% 上限，以及已有订单拒收。
    assert_eq!(Bay::Smelt.parallel(2, &perks), 10);
    assert_eq!(Bay::Melt.parallel(2, &perks), 6);
    assert_eq!(Bay::Plasma.parallel(3, &perks), 5);
    let mut forge = StarForge::new(&[Bay::Smelt, Bay::Plasma]);
    forge.perks = perks;
    forge.core.feed(10);
    forge.core.ignite_free(2).unwrap();
    let r = Recipe {
        temp: 9_000,
        time_ms: 10_000,
    };
    assert!(forge.order(0, 2, r) && !forge.order(0, 1, r));
    assert_eq!(
        forge.chambers[0].order.as_ref().unwrap().running,
        vec![1_000, 1_000]
    );
    assert!(forge.order(1, 1, r));
    assert_eq!(forge.blocked(1), Some(StarBlocked::NeedLevel(3)));

    // 燃尽熄火后批次冻结；64 位远坐标键隔离无碰撞且步长确定。
    let far_a: [Coord; 3] = [4_294_967_296, 0, -4_294_967_296];
    let far_b: [Coord; 3] = [4_294_967_297, 0, -4_294_967_296];
    let mut world = BTreeMap::new();
    let slow = Recipe {
        temp: 7_000,
        time_ms: 10_000,
    };
    for pos in [far_a, far_b] {
        let mut sf = StarForge::new(&[Bay::Smelt]);
        sf.core.feed(1);
        sf.core.ignite_free(1).unwrap();
        assert!(sf.order(0, 1, slow));
        world.insert(pos, sf);
    }
    world.get_mut(&far_a).unwrap().advance(120_000);
    for dt in [1u32, 17, 1_000, 18_982, 100_000] {
        world.get_mut(&far_b).unwrap().advance(dt);
    }
    let (fa, fb) = (&world[&far_a], &world[&far_b]);
    assert_eq!(fa.core.save(), fb.core.save());
    assert!(!fa.core.lit());
    assert_eq!(
        (fa.core.stock(), fa.core.burned(), fa.core.acc()),
        (0, 1, 0)
    );
    assert_eq!(fa.chambers[0].order, fb.chambers[0].order);
    assert_eq!(
        (fa.core.points_earned(&perks), fa.core.to_next(&perks)),
        (0, (799, 4_999))
    );
}
