//! 客户端控件的粉碎机演示，沿用小世界验收样例的真实发电与加工链路。

use mw_demo_scene::{
    BlockPlacement, CameraHint, DemoScene, DemoStep, ItemPlacement, ItemSlot, OrderSpec, RecipeRef,
    SceneBounds, SceneError, SceneRules, SceneRunner, SCENE_FORMAT_VERSION,
};
use mw_world::Coord;

pub(super) const CRUSHER: &str = "base:crusher";

pub(super) fn crusher() -> Result<SceneRunner, SceneError> {
    const GENERATOR: [Coord; 3] = [0, 0, 0];
    const CABLE: [Coord; 3] = [1, 0, 0];
    const MACHINE: [Coord; 3] = [2, 0, 0];
    let steps = [
        ("start", "煤炭发电经电缆送到粉碎机，粉碎机开始加工铜矿。", 1),
        ("work", "在制批次占用输出槽的预留空间。", 1999),
        ("output", "粉碎后的铜粉进入机器的输出槽。", 2000),
        ("finish", "剩余加工批次继续使用槽内投放的铜矿。", 4000),
    ]
    .into_iter()
    .map(|(id, caption, advance_ms)| DemoStep {
        id: id.into(),
        caption: caption.into(),
        camera: CameraHint {
            focus: CABLE,
            yaw_deg: 35.0,
            pitch_deg: 28.0,
            distance: 5.0,
            highlight: vec![if id == "start" { CABLE } else { MACHINE }],
        },
        actions: Vec::new(),
        advance_ms,
        slice_ms: None,
    })
    .collect();
    let scene = DemoScene {
        version: SCENE_FORMAT_VERSION,
        id: "crusher-demo".into(),
        title: "粉碎机演示".into(),
        subject: CRUSHER.into(),
        next_scene: None,
        bounds: SceneBounds {
            min: [0, 0, 0],
            max: [2, 0, 0],
        },
        initial_blocks: [
            (GENERATOR, "base:generator"),
            (CABLE, "base:cable"),
            (MACHINE, CRUSHER),
        ]
        .into_iter()
        .map(|(pos, block)| BlockPlacement {
            pos,
            block: block.into(),
        })
        .collect(),
        initial_items: vec![
            ItemPlacement {
                pos: GENERATOR,
                slot: ItemSlot::Fuel,
                item: "coal".into(),
                count: 2,
            },
            ItemPlacement {
                pos: MACHINE,
                slot: ItemSlot::Input,
                item: "copper_ore".into(),
                count: 4,
            },
        ],
        initial_orders: vec![OrderSpec {
            pos: MACHINE,
            recipe: RecipeRef::Key("crush_copper_ore".into()),
            batches: 2,
            mode: 0,
        }],
        steps,
    };
    SceneRunner::new(scene, SceneRules::default_game()?)
}
