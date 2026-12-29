//! 演示场景运行器验收测试：真实内容规则驱动、确定性、改配方联动、重置与任意步回溯。

use mw_demo_scene::{
    BlockPlacement, CameraHint, DemoScene, DemoStep, ItemPlacement, ItemSlot, OrderSpec, RecipeRef,
    SceneAction, SceneBounds, SceneError, SceneRules, SceneRunner,
};
use mw_world::Coord;

fn crusher_scene(origin: [Coord; 3], slice_ms: Option<u64>) -> DemoScene {
    let at = |dx: i32| [origin[0] + Coord::from(dx), origin[1], origin[2]];
    let cam = |focus: [Coord; 3]| CameraHint {
        focus,
        yaw_deg: 35.0,
        pitch_deg: 25.0,
        distance: 6.0,
        highlight: vec![focus],
    };
    DemoScene {
        version: 1,
        id: "crusher-demo".into(),
        title: "粉碎机演示".into(),
        subject: "base:crusher".into(),
        next_scene: Some("press-demo".into()),
        bounds: SceneBounds {
            min: [origin[0] - 1, origin[1] - 1, origin[2] - 1],
            max: [origin[0] + 4, origin[1] + 2, origin[2] + 2],
        },
        initial_blocks: vec![
            BlockPlacement {
                pos: at(0),
                block: "base:generator".into(),
            },
            BlockPlacement {
                pos: at(1),
                block: "base:cable".into(),
            },
            BlockPlacement {
                pos: at(2),
                block: "base:crusher".into(),
            },
        ],
        initial_items: vec![
            ItemPlacement {
                pos: at(0),
                slot: ItemSlot::Fuel,
                item: "coal".into(),
                count: 2,
            },
            ItemPlacement {
                pos: at(2),
                slot: ItemSlot::Input,
                item: "copper_ore".into(),
                count: 4,
            },
        ],
        initial_orders: vec![OrderSpec {
            pos: at(2),
            recipe: RecipeRef::Key("crush_copper_ore".into()),
            batches: 2,
            mode: 0,
        }],
        steps: vec![
            DemoStep {
                id: "mid-batch".into(),
                caption: "粉碎机通电后开始处理首批铜矿，并在输出槽预留铜粉空间。".into(),
                camera: cam(at(2)),
                actions: vec![],
                advance_ms: 2000,
                slice_ms,
            },
            DemoStep {
                id: "first-done".into(),
                caption: "4000 毫秒时首批完成，产出 3 份铜粉。".into(),
                camera: cam(at(2)),
                actions: vec![],
                advance_ms: 2000,
                slice_ms,
            },
            DemoStep {
                id: "second-done".into(),
                caption: "8000 毫秒时第二批完成，共产出 6 份铜粉。".into(),
                camera: cam(at(2)),
                actions: vec![],
                advance_ms: 4000,
                slice_ms,
            },
            DemoStep {
                id: "dismantle".into(),
                caption: "拆除粉碎机后，剩余产物作为掉落物记录下来。".into(),
                camera: cam(at(2)),
                actions: vec![SceneAction::RemoveBlock { pos: at(2) }],
                advance_ms: 0,
                slice_ms,
            },
        ],
    }
}

fn collect_all(runner: &mut SceneRunner) -> Vec<mw_demo_scene::SceneSnapshot> {
    let mut snaps = vec![runner.snapshot()];
    while runner.step_forward().unwrap() {
        snaps.push(runner.snapshot());
    }
    snaps
}

#[test]
fn deterministic_runs_and_slice_invariance() {
    let rules = SceneRules::default_game().unwrap();
    let mut a = SceneRunner::new(crusher_scene([2, 4, 2], None), rules.clone()).unwrap();
    let mut b = SceneRunner::new(crusher_scene([2, 4, 2], None), rules.clone()).unwrap();
    let mut c = SceneRunner::new(crusher_scene([2, 4, 2], Some(137)), rules).unwrap();

    let snaps_a = collect_all(&mut a);
    let snaps_b = collect_all(&mut b);
    let snaps_c = collect_all(&mut c);

    assert_eq!(snaps_a, snaps_b);
    for (sa, sc) in snaps_a.iter().zip(&snaps_c) {
        assert_eq!(sa.machines, sc.machines);
        assert_eq!(sa.generators, sc.generators);
        assert_eq!(sa.blocks, sc.blocks);
        assert_eq!(sa.clock_ms, sc.clock_ms);
        assert_eq!(sa.dropped_items, sc.dropped_items);
    }

    // 独立手算：2000ms 时首批在制，输出槽预留 3 份铜粉且现货仍为空。
    let mid = &snaps_a[1].machines[0];
    assert!(mid.outputs.is_empty());
    assert_eq!(mid.reserved_outputs, vec![("copper_dust".to_owned(), 3)]);
    assert_eq!(mid.active_batches.len(), 1);
    assert_eq!(mid.active_batches[0].progress_ms, 2000);

    // 4000ms 时首批完工并立刻开工第二批：首批产出 3 粉，耗能 20 单位/秒 * 4 秒 = 80000 毫单位；
    // 剩余 2 矿转入在制批次（不再留在输入槽），并预留 3 份铜粉输出空间。
    let first = &snaps_a[2].machines[0];
    assert!(first.inputs.is_empty());
    assert_eq!(first.outputs, vec![("copper_dust".to_owned(), 3)]);
    assert_eq!(first.reserved_outputs, vec![("copper_dust".to_owned(), 3)]);
    assert_eq!(first.active_batches.len(), 1);
    assert_eq!(first.active_batches[0].progress_ms, 0);
    assert_eq!(first.remaining_batches, 0);
    assert_eq!(first.energy_used, 80_000);

    // 8000ms 时两批全部完工：得 6 粉，耗能 160000 毫单位，无预留无在制。
    let second = &snaps_a[3].machines[0];
    assert!(second.inputs.is_empty());
    assert!(second.reserved_outputs.is_empty());
    assert!(second.active_batches.is_empty());
    assert_eq!(second.outputs, vec![("copper_dust".to_owned(), 6)]);
    assert_eq!(second.energy_used, 160_000);

    // 拆除后 machines 清空，6 份铜粉进入掉落记录。
    assert!(snaps_a[4].machines.is_empty());
    assert_eq!(snaps_a[4].dropped_items.len(), 1);
    assert_eq!(snaps_a[4].dropped_items[0].item, "copper_dust");
    assert_eq!(snaps_a[4].dropped_items[0].count, 6);
}

#[test]
fn recipe_override_changes_simulation_outcome() {
    let scene = crusher_scene([0, 4, 0], None);
    let base_rules = SceneRules::default_game().unwrap();
    let mut modified_rules = base_rules.clone();
    let recipe = modified_rules
        .recipe_mut("base:crusher", &RecipeRef::Key("crush_copper_ore".into()))
        .unwrap();
    // 独立改写：耗时从 4000ms 改为 2000ms，每批产出从 3 份改为 5 份。
    recipe.modes[0].duration_ms = 2000;
    recipe.outputs[0].1 = 5;

    let mut base_runner = SceneRunner::new(scene.clone(), base_rules).unwrap();
    let mut mod_runner = SceneRunner::new(scene, modified_rules).unwrap();
    base_runner.rewind_to(2).unwrap();
    mod_runner.rewind_to(2).unwrap();

    // 4000ms 时：原规则完成 1 批并启动第 2 批（3 粉 + 3 预留 + 1 在制）；
    // 改规则完成全部 2 批（10 粉 + 无预留 + 无在制）。
    let base_m = &base_runner.snapshot().machines[0];
    let mod_m = &mod_runner.snapshot().machines[0];
    assert_eq!(base_m.outputs, vec![("copper_dust".to_owned(), 3)]);
    assert_eq!(base_m.reserved_outputs, vec![("copper_dust".to_owned(), 3)]);
    assert_eq!(base_m.active_batches.len(), 1);
    assert_eq!(mod_m.outputs, vec![("copper_dust".to_owned(), 10)]);
    assert!(mod_m.reserved_outputs.is_empty());
    assert!(mod_m.active_batches.is_empty());
    assert!(mod_m.inputs.is_empty());
    assert_eq!(mod_m.remaining_batches, 0);
}

#[test]
fn reset_and_arbitrary_rewind_restore_exact_state() {
    let rules = SceneRules::default_game().unwrap();
    let mut runner = SceneRunner::new(crusher_scene([2, 4, 2], None), rules).unwrap();
    let expected = collect_all(&mut runner);
    assert_eq!(expected.len(), 5);
    assert!(!runner.step_forward().unwrap());

    assert!(runner.step_back().unwrap());
    assert_eq!(runner.snapshot(), expected[3]);
    assert_eq!(runner.step_index(), 3);

    runner.rewind_to(1).unwrap();
    assert_eq!(runner.snapshot(), expected[1]);

    runner.reset().unwrap();
    assert_eq!(runner.snapshot(), expected[0]);
    assert_eq!(runner.current_caption(), None);
    assert!(!runner.step_back().unwrap());

    runner.rewind_to(4).unwrap();
    assert_eq!(runner.snapshot(), expected[4]);

    for idx in (0..4).rev() {
        assert!(runner.step_back().unwrap());
        assert_eq!(runner.snapshot(), expected[idx]);
    }
    assert!(matches!(
        runner.rewind_to(5),
        Err(SceneError::InvalidStep(_))
    ));
}

#[test]
fn works_at_64bit_world_coordinates_and_json_roundtrip() {
    let origin: [Coord; 3] = [5_000_000_000, 12, -5_000_000_000];
    let scene = crusher_scene(origin, None);
    let json = scene.to_json().unwrap();
    let decoded = DemoScene::from_json(&json).unwrap();
    assert_eq!(scene, decoded);

    let rules = SceneRules::default_game().unwrap();
    let mut runner = SceneRunner::new(decoded, rules).unwrap();
    runner.rewind_to(2).unwrap();
    let snap = runner.snapshot();
    assert_eq!(snap.machines.len(), 1);
    assert_eq!(snap.machines[0].pos, [origin[0] + 2, origin[1], origin[2]]);
    assert_eq!(
        snap.machines[0].outputs,
        vec![("copper_dust".to_owned(), 3)]
    );
    // 快照本身也可无损序列化为 JSON（避免非字符串键）。
    let snap_json = serde_json::to_string(&snap).unwrap();
    let roundtrip: mw_demo_scene::SceneSnapshot = serde_json::from_str(&snap_json).unwrap();
    assert_eq!(snap, roundtrip);
}
