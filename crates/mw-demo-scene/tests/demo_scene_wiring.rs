//! 跨模块接线集成测试：规则装配、校验与运行期错误传播、边界计算与确定性回溯。

use mw_demo_scene::{
    BlockPlacement, DemoScene, ItemPlacement, ItemSlot, RecipeRef, SceneAction, SceneBounds,
    SceneError, SceneRules, SceneRunner, SCENE_FORMAT_VERSION,
};
use mw_machine::{
    CableKind, FluidIo, FuelSpec, GeneratorKind, MachineKind, Mode, Recipe, StorageKind,
};
use mw_power::ChargeMode;
use mw_world::{BlockDef, BlockRegistry, Coord, Registry};
use std::collections::BTreeMap;

fn custom_rules() -> SceneRules {
    let mut reg = Registry::new();
    let gen_id = reg.register(BlockDef::solid("demo:gen", 0)).unwrap();
    let cab_id = reg.register(BlockDef::solid("demo:cable", 0)).unwrap();
    let store_id = reg.register(BlockDef::solid("demo:cell", 0)).unwrap();
    let mach_id = reg.register(BlockDef::solid("demo:mill", 0)).unwrap();
    let items = vec![
        (1, "demo:fuel".into()),
        (2, "demo:raw".into()),
        (3, "demo:dust".into()),
    ];
    let recipe = Recipe {
        id: 7,
        min_tier: 0,
        inputs: vec![(2, 1)],
        outputs: vec![(3, 2)],
        fluids: FluidIo::default(),
        modes: vec![Mode {
            duration_ms: 1000,
            power: 10,
        }],
    };
    let gen = GeneratorKind {
        tier: 1,
        width: 1,
        max_output: 40,
        priority: 0,
        fuel: Some(FuelSpec {
            tank: 200_000,
            values: vec![(1, 100_000)],
        }),
        free: None,
    };
    let mach = MachineKind {
        tier: 1,
        slots: 1,
        width: 1,
        input_cap: 16,
        output_cap: 16,
        tanks_in: vec![],
        tanks_out: vec![],
    };
    let cable = CableKind {
        rated_tier: 1,
        capacity: 100,
    };
    let store = StorageKind {
        tier: 1,
        width: 1,
        capacity: 50_000,
        leak: 0,
        charge: ChargeMode::Any,
        priority: 0,
    };
    SceneRules::from_parts(
        reg,
        items,
        vec![(cab_id, cable)],
        vec![(mach_id, mach)],
        vec![(gen_id, gen)],
        vec![(store_id, store)],
        BTreeMap::from([(mach_id, vec![recipe])]),
        BTreeMap::from([("mill_raw".into(), 7)]),
    )
}

fn minimal_json(max_x: Coord, steps_json: &str) -> String {
    format!(
        r#"{{"id":"wiring","title":"接线核验","subject":"demo:mill","bounds":{{"min":[0,0,0],"max":[{max_x},0,0]}},"steps":[{steps_json}]}}"#
    )
}

#[test]
fn custom_parts_rules_wire_storage_and_recipe_id_deterministically() {
    let x: Coord = 1_000_000_000_000;
    let z: Coord = -1_000_000_000_000;
    let make = |slice: &str| {
        let json = format!(
            r#"{{"id":"parts-wire","title":"储能与编号","subject":"demo:mill","bounds":{{"min":[{x},2,{z}],"max":[{},2,{}]}},"initial_blocks":[{{"pos":[{},2,{z}],"block":"demo:mill"}},{{"pos":[{},2,{}],"block":"demo:cell"}},{{"pos":[{},2,{z}],"block":"demo:cable"}},{{"pos":[{x},2,{z}],"block":"demo:gen"}}],"initial_items":[{{"pos":[{x},2,{z}],"slot":"fuel","item":"demo:fuel","count":2}},{{"pos":[{},2,{z}],"slot":"input","item":"demo:raw","count":1}},{{"pos":[{},2,{z}],"slot":"output","item":"demo:dust","count":1}}],"initial_orders":[{{"pos":[{},2,{z}],"recipe":{{"kind":"id","value":7}},"batches":1}}],"steps":[{{"id":"run","caption":"供电、储能充电并完成配方。","camera":{{"focus":[{},2,{z}],"yaw_deg":20.0,"pitch_deg":30.0,"distance":8.0,"highlight":[[{},2,{z}]]}},"advance_ms":1000,"slice_ms":{slice}}}]}}"#,
            x + 2,
            z + 1,
            x + 2,
            x + 1,
            z + 1,
            x + 1,
            x + 2,
            x + 2,
            x + 2,
            x + 1,
            x + 1
        );
        DemoScene::from_json(&json).unwrap()
    };
    let rules = custom_rules();
    let mut whole = SceneRunner::new(make("null"), rules.clone()).unwrap();
    let mut sliced = SceneRunner::new(make("250"), rules).unwrap();
    whole.run_to_end().unwrap();
    sliced.run_to_end().unwrap();
    let snap = whole.snapshot();
    assert_eq!(snap, sliced.snapshot());
    assert!(snap.blocks.windows(2).all(|w| w[0].pos < w[1].pos));
    assert_eq!(snap.generators.len(), 1);
    assert_eq!(snap.storages.len(), 1);
    assert_eq!(snap.storages[0].pos, [x + 1, 2, z + 1]);
    assert_eq!(snap.storages[0].capacity, 50_000);
    assert!(snap.storages[0].stored > 0);
    assert_eq!(snap.machines[0].pos, [x + 2, 2, z]);
    assert_eq!(snap.machines[0].outputs, vec![("demo:dust".to_owned(), 3)]);
    assert!(snap.machines[0].reserved_outputs.is_empty());
}

#[test]
fn from_json_defaults_version_and_rejects_bad_inputs() {
    let step = r#"{"id":"s1","caption":"静态步骤。","camera":{"focus":[0,0,0],"yaw_deg":0.0,"pitch_deg":10.0,"distance":4.0}}"#;
    let decoded = DemoScene::from_json(&minimal_json(2, step)).unwrap();
    assert_eq!(decoded.version, SCENE_FORMAT_VERSION);
    assert!(matches!(
        DemoScene::from_json("{broken"),
        Err(SceneError::Json(_))
    ));

    let check = |mutate: fn(&mut DemoScene), pred: fn(SceneError) -> bool| {
        let mut s = decoded.clone();
        mutate(&mut s);
        assert!(pred(s.validate().unwrap_err()));
    };
    check(
        |s| s.title = " ".into(),
        |e| matches!(e, SceneError::InvalidScene(_)),
    );
    check(
        |s| s.subject = "".into(),
        |e| matches!(e, SceneError::InvalidScene(_)),
    );
    check(
        |s| s.steps[0].id = "  ".into(),
        |e| matches!(e, SceneError::InvalidStep(_)),
    );
    check(
        |s| s.steps[0].camera.focus = [9, 0, 0],
        |e| matches!(e, SceneError::OutOfBounds([9, 0, 0])),
    );
    check(
        |s| s.steps[0].camera.highlight = vec![[0, 9, 0]],
        |e| matches!(e, SceneError::OutOfBounds([0, 9, 0])),
    );
    check(
        |s| s.steps[0].camera.yaw_deg = f32::NAN,
        |e| matches!(e, SceneError::InvalidStep(_)),
    );
}

#[test]
fn runtime_propagates_unknown_refs_bad_targets_and_clock_overflow() {
    let mut rules = custom_rules();
    assert!(matches!(
        rules.recipe_mut("demo:none", &RecipeRef::Id(7)),
        Err(SceneError::UnknownBlock(_))
    ));
    assert!(matches!(
        rules.recipe_mut("demo:mill", &RecipeRef::Id(99)),
        Err(SceneError::UnknownRecipe { .. })
    ));
    let mill_id = rules.registry().lookup("demo:mill").unwrap();
    assert!(matches!(
        rules.resolve_recipe(mill_id, &RecipeRef::Output("demo:missing".into())),
        Err(SceneError::UnknownItem(_))
    ));

    let mut bad_block = DemoScene::from_json(&minimal_json(3, "")).unwrap_or_else(|_| {
        DemoScene::from_json(&minimal_json(
            3,
            r#"{"id":"s1","caption":"占位。","camera":{"focus":[0,0,0],"yaw_deg":0.0,"pitch_deg":0.0,"distance":4.0}}"#,
        ))
        .unwrap()
    });
    bad_block.steps.clear();
    let mut bad_item = bad_block.clone();
    bad_block.initial_blocks.push(BlockPlacement {
        pos: [0, 0, 0],
        block: "demo:missing".into(),
    });
    assert!(matches!(
        SceneRunner::new(bad_block, rules.clone()),
        Err(SceneError::UnknownBlock(_))
    ));

    bad_item.initial_items.push(ItemPlacement {
        pos: [0, 0, 0],
        slot: ItemSlot::Input,
        item: "demo:missing".into(),
        count: 1,
    });
    assert!(matches!(
        SceneRunner::new(bad_item, rules.clone()),
        Err(SceneError::UnknownItem(_))
    ));

    let cancel = r#"{"id":"c","caption":"空位取消。","camera":{"focus":[0,0,0],"yaw_deg":0.0,"pitch_deg":0.0,"distance":4.0},"actions":[{"kind":"cancel_order","pos":[0,0,0]}]}"#;
    let mut runner = SceneRunner::new(
        DemoScene::from_json(&minimal_json(3, cancel)).unwrap(),
        rules.clone(),
    )
    .unwrap();
    assert!(matches!(
        runner.step_forward(),
        Err(SceneError::InvalidStep(_))
    ));

    let over = format!(
        r#"{{"id":"s1","caption":"极大。","camera":{{"focus":[0,0,0],"yaw_deg":0.0,"pitch_deg":0.0,"distance":4.0}},"advance_ms":{}}},{{"id":"s2","caption":"溢出。","camera":{{"focus":[0,0,0],"yaw_deg":0.0,"pitch_deg":0.0,"distance":4.0}},"advance_ms":1}}"#,
        u64::MAX
    );
    let mut runner = SceneRunner::new(
        DemoScene::from_json(&minimal_json(3, &over)).unwrap(),
        rules,
    )
    .unwrap();
    assert!(runner.step_forward().unwrap());
    assert!(matches!(runner.step_forward(), Err(SceneError::Sim(_))));
}

#[test]
fn bounds_chunk_math_and_rewind_clears_dropped_items() {
    let single = SceneBounds {
        min: [0, 0, 0],
        max: [0, 0, 0],
    };
    let cross = SceneBounds {
        min: [-1, 0, 15],
        max: [0, 0, 16],
    };
    let high = SceneBounds {
        min: [Coord::MAX - 1, 0, 0],
        max: [Coord::MAX, 0, 0],
    };
    let inverted = SceneBounds {
        min: [0, 1, 0],
        max: [0, 0, 0],
    };
    assert_eq!((single.chunk_count(), single.chunks().len()), (Some(1), 1));
    assert_eq!((cross.chunk_count(), cross.chunks().len()), (Some(4), 4));
    assert_eq!(high.chunk_count(), Some(1));
    assert_eq!(inverted.chunk_count(), None);

    let step = r#"{"id":"b","caption":"拆除。","camera":{"focus":[0,0,0],"yaw_deg":0.0,"pitch_deg":0.0,"distance":4.0},"actions":[{"kind":"remove_block","pos":[0,0,0]}]}"#;
    let mut scene = DemoScene::from_json(&minimal_json(1, step)).unwrap();
    scene.initial_blocks.push(BlockPlacement {
        pos: [0, 0, 0],
        block: "demo:mill".into(),
    });
    scene.initial_items.push(ItemPlacement {
        pos: [0, 0, 0],
        slot: ItemSlot::Output,
        item: "demo:dust".into(),
        count: 3,
    });
    scene.steps[0].actions = vec![SceneAction::RemoveBlock { pos: [0, 0, 0] }];
    let mut runner = SceneRunner::new(scene, custom_rules()).unwrap();
    let initial = runner.snapshot();
    assert!(initial.dropped_items.is_empty());
    runner.run_to_end().unwrap();
    let dropped = &runner.snapshot().dropped_items;
    assert_eq!(dropped.len(), 1);
    assert_eq!(
        (dropped[0].item.as_str(), dropped[0].count),
        ("demo:dust", 3)
    );
    runner.rewind_to(0).unwrap();
    assert_eq!(runner.snapshot(), initial);
}
