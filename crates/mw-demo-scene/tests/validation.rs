//! 演示场景静态校验、动态动作与错误路径测试。

use mw_demo_scene::{
    BlockPlacement, CameraHint, DemoScene, DemoStep, ItemPlacement, ItemSlot, OrderSpec, RecipeRef,
    SceneAction, SceneBounds, SceneError, SceneRules, SceneRunner, MAX_SCENE_CHUNKS,
    SCENE_FORMAT_VERSION,
};

fn base_scene() -> DemoScene {
    DemoScene {
        version: SCENE_FORMAT_VERSION,
        id: "validate-sample".into(),
        title: "校验样例".into(),
        subject: "base:crusher".into(),
        next_scene: None,
        bounds: SceneBounds {
            min: [0, 0, 0],
            max: [10, 4, 10],
        },
        initial_blocks: vec![],
        initial_items: vec![],
        initial_orders: vec![],
        steps: vec![DemoStep {
            id: "s1".into(),
            caption: "放置发电机。".into(),
            camera: CameraHint {
                focus: [1, 1, 1],
                yaw_deg: 0.0,
                pitch_deg: 20.0,
                distance: 5.0,
                highlight: vec![[1, 1, 1]],
            },
            actions: vec![SceneAction::PlaceBlock {
                pos: [1, 1, 1],
                block: "base:generator".into(),
            }],
            advance_ms: 0,
            slice_ms: None,
        }],
    }
}

#[test]
fn rejects_invalid_scene_definitions() {
    let mut bad_ver = base_scene();
    bad_ver.version = 99;
    assert!(matches!(
        bad_ver.validate(),
        Err(SceneError::InvalidScene(_))
    ));

    let mut empty_id = base_scene();
    empty_id.id = "  ".into();
    assert!(matches!(
        empty_id.validate(),
        Err(SceneError::InvalidScene(_))
    ));

    let mut inverted = base_scene();
    inverted.bounds.min = [10, 0, 0];
    inverted.bounds.max = [0, 0, 0];
    assert!(matches!(
        inverted.validate(),
        Err(SceneError::InvalidScene(_))
    ));

    let mut oversized = base_scene();
    oversized.bounds.max = [16 * (MAX_SCENE_CHUNKS as i64 + 1), 0, 0];
    assert!(matches!(
        oversized.validate(),
        Err(SceneError::InvalidScene(_))
    ));

    let mut out_block = base_scene();
    out_block.initial_blocks.push(BlockPlacement {
        pos: [20, 0, 0],
        block: "base:cable".into(),
    });
    assert!(matches!(
        out_block.validate(),
        Err(SceneError::OutOfBounds([20, 0, 0]))
    ));

    let mut dup_step = base_scene();
    let copy = dup_step.steps[0].clone();
    dup_step.steps.push(copy);
    assert!(matches!(
        dup_step.validate(),
        Err(SceneError::InvalidStep(_))
    ));

    let mut empty_cap = base_scene();
    empty_cap.steps[0].caption = "".into();
    assert!(matches!(
        empty_cap.validate(),
        Err(SceneError::InvalidStep(_))
    ));

    let mut zero_slice = base_scene();
    zero_slice.steps[0].slice_ms = Some(0);
    assert!(matches!(
        zero_slice.validate(),
        Err(SceneError::InvalidStep(_))
    ));

    let mut bad_cam = base_scene();
    bad_cam.steps[0].camera.distance = 0.0;
    assert!(matches!(
        bad_cam.validate(),
        Err(SceneError::InvalidStep(_))
    ));

    let mut dup_block = base_scene();
    dup_block.initial_blocks.push(BlockPlacement {
        pos: [1, 1, 1],
        block: "base:cable".into(),
    });
    dup_block.initial_blocks.push(BlockPlacement {
        pos: [1, 1, 1],
        block: "base:crusher".into(),
    });
    assert!(matches!(
        dup_block.validate(),
        Err(SceneError::InvalidScene(_))
    ));

    let mut dup_order = base_scene();
    dup_order.initial_orders.push(OrderSpec {
        pos: [2, 1, 1],
        recipe: RecipeRef::Key("crush_copper_ore".into()),
        batches: 1,
        mode: 0,
    });
    dup_order.initial_orders.push(OrderSpec {
        pos: [2, 1, 1],
        recipe: RecipeRef::Output("copper_dust".into()),
        batches: 2,
        mode: 0,
    });
    assert!(matches!(
        dup_order.validate(),
        Err(SceneError::InvalidScene(_))
    ));

    let mut multi_items = base_scene();
    multi_items.initial_items.push(ItemPlacement {
        pos: [2, 1, 1],
        slot: ItemSlot::Input,
        item: "copper_ore".into(),
        count: 2,
    });
    multi_items.initial_items.push(ItemPlacement {
        pos: [2, 1, 1],
        slot: ItemSlot::Input,
        item: "iron_ore".into(),
        count: 2,
    });
    assert!(multi_items.validate().is_ok());
}

#[test]
fn step_actions_build_and_cancel_order_at_runtime() {
    let mut scene = base_scene();
    scene.steps.push(DemoStep {
        id: "s2".into(),
        caption: "接入电缆、粉碎机并下达铜矿粉碎订单。".into(),
        camera: scene.steps[0].camera.clone(),
        actions: vec![
            SceneAction::PlaceBlock {
                pos: [2, 1, 1],
                block: "base:cable".into(),
            },
            SceneAction::PlaceBlock {
                pos: [3, 1, 1],
                block: "base:crusher".into(),
            },
            SceneAction::InsertItem {
                pos: [1, 1, 1],
                slot: ItemSlot::Fuel,
                item: "coal".into(),
                count: 1,
            },
            SceneAction::InsertItem {
                pos: [3, 1, 1],
                slot: ItemSlot::Input,
                item: "copper_ore".into(),
                count: 4,
            },
            SceneAction::SetOrder {
                pos: [3, 1, 1],
                recipe: RecipeRef::Output("copper_dust".into()),
                batches: 2,
                mode: 0,
            },
        ],
        advance_ms: 1000,
        slice_ms: None,
    });
    scene.steps.push(DemoStep {
        id: "s3".into(),
        caption: "取消待开工订单后，在制批次仍会完成。".into(),
        camera: scene.steps[0].camera.clone(),
        actions: vec![SceneAction::CancelOrder { pos: [3, 1, 1] }],
        advance_ms: 4000,
        slice_ms: None,
    });

    let rules = SceneRules::default_game().unwrap();
    let mut runner = SceneRunner::new(scene, rules).unwrap();
    runner.run_to_end().unwrap();

    let snap = runner.snapshot();
    assert_eq!(snap.machines.len(), 1);
    assert_eq!(snap.machines[0].remaining_batches, 0);
    assert_eq!(snap.machines[0].inputs, vec![("copper_ore".to_owned(), 2)]);
    assert_eq!(
        snap.machines[0].outputs,
        vec![("copper_dust".to_owned(), 3)]
    );
}
