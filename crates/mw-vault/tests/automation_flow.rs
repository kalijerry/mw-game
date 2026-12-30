//! 库网高级自动化测试（流程控制）：阻塞模式防混料与库存水位维持低补高停。

use mw_vault::blocking::{
    check_blocking, select_next_order, BlockingDecision, BlockingPolicy, BlockingTarget,
};
use mw_vault::level_keeper::{LevelAction, LevelKeeper, LevelRule, LevelState};
use mw_vault::media::Medium;
use mw_vault::restock::Commitments;

#[test]
fn blocking_prevents_mixing_three_distinct_recipes() {
    let policy = BlockingPolicy::strict();
    assert!(!policy.mix_risk());

    let queue = [101u32, 102, 103];
    let mut target = BlockingTarget::default();

    // 空目标允许第一单
    assert_eq!(select_next_order(&policy, &target, &queue), Some(0));
    assert_eq!(
        check_blocking(&policy, &target, queue[0]),
        BlockingDecision::Allow
    );

    // 推送第 1 单后目标非空且绑定 101，后续 102/103 均被阻塞
    target = BlockingTarget {
        occupied_items: 4,
        occupied_fluid_ml: 0,
        active_card: Some(101),
        in_flight_batches: 1,
    };
    assert_eq!(
        check_blocking(&policy, &target, queue[1]),
        BlockingDecision::TargetNotEmpty {
            items: 4,
            fluid_ml: 0,
        }
    );
    assert_eq!(select_next_order(&policy, &target, &queue), None);

    // 仅关闭阻塞模式但保留按配方隔离，仍然防止混入 102
    let isolate_only = BlockingPolicy {
        blocking: false,
        isolate_by_recipe: true,
        max_in_flight: 0,
    };
    assert_eq!(
        check_blocking(&isolate_only, &target, queue[1]),
        BlockingDecision::RecipeMismatch {
            active: 101,
            incoming: 102,
        }
    );
    assert_eq!(
        check_blocking(&isolate_only, &target, queue[0]),
        BlockingDecision::Allow
    );

    // 流体残留同样触发非空阻塞
    let fluid_target = BlockingTarget {
        occupied_items: 0,
        occupied_fluid_ml: 250,
        active_card: None,
        in_flight_batches: 0,
    };
    assert_eq!(
        check_blocking(&policy, &fluid_target, queue[2]),
        BlockingDecision::TargetNotEmpty {
            items: 0,
            fluid_ml: 250,
        }
    );

    // 仅限单批开关：即使空仓且无配方冲突，在途达到上限也拦截
    let batch_cap = BlockingPolicy {
        blocking: false,
        isolate_by_recipe: false,
        max_in_flight: 1,
    };
    assert_eq!(
        check_blocking(&batch_cap, &target, queue[0]),
        BlockingDecision::BatchLimitReached {
            in_flight: 1,
            limit: 1,
        }
    );

    // 宽松模式允许并提示混料风险
    let relaxed = BlockingPolicy::relaxed();
    assert!(relaxed.mix_risk());
    assert_eq!(
        check_blocking(&relaxed, &target, queue[1]),
        BlockingDecision::Allow
    );
}

#[test]
fn level_keeper_hysteresis_and_no_overproduction() {
    let mut keeper = LevelKeeper::new();

    // 非法规则被拒绝
    assert!(!keeper.set(LevelRule {
        medium: Medium::Item,
        key: 1,
        low: 50,
        high: 10,
        max_batch: 0,
    }));
    assert!(!keeper.set(LevelRule {
        medium: Medium::Item,
        key: 1,
        low: 0,
        high: 0,
        max_batch: 0,
    }));

    assert!(keeper.set(LevelRule {
        medium: Medium::Item,
        key: 7,
        low: 20,
        high: 100,
        max_batch: 30,
    }));
    assert!(keeper.set(LevelRule {
        medium: Medium::Fluid,
        key: 3,
        low: 1_000,
        high: 4_000,
        max_batch: 0,
    }));

    let none = Commitments::default();

    // 在 [low, high) 区间且 Idle 时不触发补货（防抖）
    assert_eq!(
        keeper.tick_one(Medium::Item, 7, 25, &none),
        Some(LevelAction::Hold)
    );
    assert_eq!(keeper.state(Medium::Item, 7), Some(LevelState::Idle));

    // 跌破下限启动补货，且受 max_batch 限制
    assert_eq!(
        keeper.tick_one(Medium::Item, 7, 15, &none),
        Some(LevelAction::Request(30))
    );
    assert_eq!(keeper.state(Medium::Item, 7), Some(LevelState::Restocking));

    // 已有在途承诺 85 时，有效库存 15+85 = 100 达到上限 -> 停单，绝不超产
    let full_commit = Commitments {
        requested: 30,
        in_progress: 35,
        in_transit: 20,
    };
    assert_eq!(
        keeper.tick_one(Medium::Item, 7, 15, &full_commit),
        Some(LevelAction::Stop)
    );
    assert_eq!(keeper.state(Medium::Item, 7), Some(LevelState::Idle));

    // tick_all 确定性按 (Medium, Key) 升序返回动作
    let actions = keeper.tick_all(|medium, key| match (medium, key) {
        (Medium::Item, 7) => (10, none),
        (Medium::Fluid, 3) => (500, none),
        _ => (0, none),
    });
    assert_eq!(
        actions,
        vec![
            (Medium::Item, 7, LevelAction::Request(30)),
            (Medium::Fluid, 3, LevelAction::Request(3_500)),
        ]
    );
}
