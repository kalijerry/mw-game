//! 生物画面：敌怪用材质包里的人形皮肤、被动生物仍是方块；区块光照没算完时露天生物不画纯黑。
//! 只查画面数据，用一个收不到任何区块的联机端，不开服务。
mod kit;

use kit::blank_remote as game;
use mw_scene::voxel::{actors::ActorRenderInstance, models::Models, parts_spec::Templates};

fn pack_models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    let mut models = Models::from_pack(
        &templates,
        &mw_pack_index::blocks_json(std::path::Path::new(dir)).unwrap(),
        &|_| 0,
    )
    .unwrap();
    models
        .add_icons(&mw_pack_index::icons_json(std::path::Path::new(dir)).unwrap())
        .unwrap();
    models
}

fn instance(kind: &str, y: f64) -> ActorRenderInstance {
    ActorRenderInstance {
        id: 1,
        kind_name: kind.into(),
        pos: [0.5, y, 0.5],
        yaw: 0.0,
        tilt: [0.0; 2],
        half_width: 0.35,
        height: 1.8,
    }
}

#[cfg(feature = "factory")]
#[test]
fn walker_and_archer_have_skins_and_passive_actors_stay_boxes() {
    let draws = game(&pack_models()).actor_draws(&[
        instance("base:mob_wanderer", 40.0),
        instance("base:mob_wanderer_ranged", 40.0),
        instance("base:wanderer", 40.0),
    ]);
    let walker = draws[0].skin.expect("walker skin");
    let archer = draws[1].skin.expect("archer skin");
    assert!(walker.cap.is_some() && archer.cap.is_none());
    assert!(walker.head.iter().chain(&walker.torso).all(|&t| t != 0));
    assert!(archer.head.iter().chain(&archer.torso).all(|&t| t != 0));
    assert_ne!(walker.arm, archer.arm);
    assert!(draws[2].skin.is_none());
}

#[test]
fn an_actor_in_the_open_is_lit_before_chunk_light_is_ready() {
    // 一个区块都没收到，这一格一定没有算好的光照。
    let draws = game(&Models::default()).actor_draws(&[instance("base:mob_wanderer", 200.0)]);
    assert_eq!(draws[0].sky_light, 255);
    assert_eq!(draws[0].block_light, 0);
}
