//! 默认内容进世界时的贴图余量：超过门槛就让持续集成失败，而不是等玩家进不了世界。

use mw_graphics::voxel::{
    layers::{dedupe, PAGE, PAGES},
    pack_load,
    textures::TileSet,
};
use mw_play::VoxelGame;
use mw_world::{BlockId, BlockRegistry, Shape};

/// 显卡一个纹理数组给满 [`PAGE`] 层时，几页一共能放的层数。
const LAYER_LIMIT: usize = PAGE * PAGES;
/// 槽位号是 u16，0 留给缺失贴图。
const SLOT_LIMIT: usize = 65_534;
/// 用量超过上限的这个百分比就报错，留出时间再加页。
const MAX_USE_PERCENT: usize = 80;

#[test]
fn tile_layers_keep_headroom() {
    let (models, problems) = super::models();
    assert!(problems.is_empty(), "{problems:?}");
    let game =
        VoxelGame::open_profile(&models, None, 1, Default::default(), Default::default()).unwrap();
    let base = super::default_dir().unwrap();
    let modern = base.with_file_name("modern");
    for dirs in [vec![base.clone()], vec![base, modern]] {
        let stack = super::load_layers(&dirs, None).unwrap();
        let (set, log) =
            stack.build_tiles_named(&game.tile_blocks(), &game.tile_names(), (0.6, 0.5));
        assert!(log.is_empty(), "有方块没有贴图，摆出来是紫黑格：{log:?}");
        check_headroom(&set);
    }
}

fn check_headroom(set: &TileSet) {
    let layers = dedupe(set, usize::MAX).set.layers.len();
    let slots = set.layers.len();
    println!("纹理数组 {layers}/{LAYER_LIMIT} 层，贴图槽位 {slots}/{SLOT_LIMIT}");
    assert!(
        layers * 100 <= LAYER_LIMIT * MAX_USE_PERCENT,
        "不同贴图 {layers} 张，超过 {LAYER_LIMIT} 层上限的 {MAX_USE_PERCENT}%：先加页再加内容"
    );
    assert!(
        slots * 100 <= SLOT_LIMIT * MAX_USE_PERCENT,
        "贴图槽位 {slots} 个，超过 {SLOT_LIMIT} 的 {MAX_USE_PERCENT}%"
    );
}

/// 贴图大片透明、画出来本来就占满整格的方块（玻璃、厂房幕墙与桁架、网格窗、栅闸）。
const FULL_FRAMES: [&str; 13] = [
    "base:deco_glass",
    "base:deco_void_glass_block",
    "base:exp_sluice",
    "base:glass",
    "base:glass_pigmented",
    "base:plant_glass",
    "base:plant_truss",
    "base:reinforced_glass_t1",
    "base:reinforced_glass_t2",
    "base:reinforced_glass_t3",
    "base:reinforced_glass_t4",
    "base:shell_window",
    "base:vault_glass",
];

#[test]
fn see_through_blocks_have_fitted_pick_boxes() {
    let (models, problems) = super::models();
    assert!(problems.is_empty(), "{problems:?}");
    let dir = super::pack_dir().unwrap();
    let blocks = std::fs::read_to_string(dir.join("blocks.json")).unwrap();
    let root: serde_json::Value = serde_json::from_str(&blocks).unwrap();
    let stack = pack_load::PackStack::new(vec![pack_load::load_dir(&dir).unwrap()]);
    let clear = |name: &str| {
        stack.texture(name).is_some_and(|t| {
            let t = t.first_frame();
            let holes = t.px.chunks_exact(4).filter(|p| p[3] < 128).count();
            holes * 10 > t.px.len() / 4
        })
    };
    let mut oversized = Vec::new();
    for (name, entry) in root["blocks"].as_object().unwrap() {
        // 写了 inside 的是有厚度的实心整格（冰），贴图透明是看进里面，不是缺了一块。
        if entry.get("parts").is_some() || entry.get("inside").is_some() {
            continue;
        }
        if entry["model"] == "cross" {
            let found = models.crosses.iter().find(|(n, _)| n == name);
            let (_, b) = found.unwrap_or_else(|| panic!("{name} 没有点选范围"));
            assert_ne!(*b, mw_world::Aabb::FULL, "{name} 的点选范围仍是整格");
            continue;
        }
        let textures = entry["faces"].as_object().into_iter().flatten();
        let see_through = textures
            .filter_map(|(_, f)| f.as_str().or_else(|| f["texture"].as_str()))
            .any(clear);
        // 看得穿又不是整框的方块要给出形状（parts 或 cross），否则选框比外观大。
        if see_through && !FULL_FRAMES.contains(&name.as_str()) && !name.starts_with("base:leaves")
        {
            oversized.push(name.as_str());
        }
    }
    assert!(
        oversized.is_empty(),
        "外观小于整格，却按整格点选：{oversized:?}"
    );
}

#[test]
fn only_an_explicit_modern_theme_is_modern() {
    use super::declares_modern;
    assert!(declares_modern(r#"{"ui_theme":"modern"}"#));
    assert!(!declares_modern(r#"{"ui_theme":"classic"}"#));
    assert!(!declares_modern(r#"{"id":"default"}"#));
    assert!(!declares_modern("broken"));
}

#[test]
fn a_texture_only_pack_sits_on_the_default_one() {
    let base = super::default_dir().unwrap();
    let modern = base.with_file_name("modern");
    let both = super::layered(Some(base.clone()), Some(modern.clone()));
    assert_eq!(both, [base.clone(), modern]);
    // 自带方块表的包不需要垫底。
    let alone = super::layered(None, Some(base.clone()));
    assert_eq!(alone, super::layered(Some(base), None));
    assert_eq!(alone.len(), 1);
}

#[test]
fn a_broken_layer_leaves_the_pack_below_it() {
    let base = super::default_dir().unwrap();
    let bad = std::env::temp_dir().join(format!("mw-bad-pack-{}", std::process::id()));
    std::fs::create_dir_all(&bad).unwrap();
    std::fs::write(bad.join("pack.json"), "{").unwrap();
    let stack = super::load_layers(&[base, bad.clone()], None).unwrap();
    std::fs::remove_dir_all(&bad).unwrap();
    assert!(stack.texture("stone").is_some());
    assert!(super::load_layers(&[bad], None).is_err());
}

#[test]
fn the_modern_pack_replaces_the_look_and_keeps_every_block() {
    let base = super::default_dir().unwrap();
    let modern = base.with_file_name("modern");
    let load = |dir: &std::path::Path| pack_load::load_dir(dir).unwrap();
    let old = pack_load::PackStack::new(vec![load(&base)]);
    let new = pack_load::PackStack::new(vec![load(&base), load(&modern)]);
    // 写实版按最细的一档 256 建层；默认包 16，为叶簇翻一倍。
    assert_eq!((old.tile_size(), new.tile_size()), (32, 256));
    assert_ne!(
        new.texture("stone").unwrap().px,
        old.texture("stone").unwrap().px
    );
    assert!(new.block("base:stone").is_some());
    // 流动动画的贴图条沿用默认包。
    assert_eq!(
        new.texture("water").unwrap().px,
        old.texture("water").unwrap().px
    );
    let manifest = std::fs::read_to_string(modern.join("pack.json")).unwrap();
    assert!(super::declares_modern(&manifest));
}

#[test]
fn small_blocks_have_small_models_in_the_pack() {
    let dir = super::pack_dir().unwrap();
    let blocks = std::fs::read_to_string(dir.join("blocks.json")).unwrap();
    let root: serde_json::Value = serde_json::from_str(&blocks).unwrap();
    for key in [
        "sapling_oak",
        "carpet_white",
        "button",
        "lever",
        "pressure_plate_wood",
    ] {
        let entry = &root["blocks"][format!("base:{key}")];
        assert!(
            entry["model"] == "cross" || entry["parts"].is_object(),
            "{key} 没有小模型"
        );
    }
}

/// 两种方块共用一个贴图编号时，画面上只剩先登记那种的贴图（耕地和饲槽曾经显示成金属板）。
#[test]
fn blocks_that_look_different_do_not_share_a_texture_id() {
    let (models, _) = super::models();
    let game = VoxelGame::open_with(&models, None, 1, Default::default()).unwrap();
    let blocks = std::fs::read_to_string(super::pack_dir().unwrap().join("blocks.json")).unwrap();
    let table: serde_json::Value = serde_json::from_str(&blocks).unwrap();
    let registry = game.registry();
    let mut owners = std::collections::BTreeMap::new();
    let mut clashes = Vec::new();
    for def in (0..registry.len() as u32).filter_map(|i| registry.def(BlockId(i))) {
        let faces = &table["blocks"][&def.name]["faces"];
        // 有盒子模型的方块用模型自己的贴图编号。
        if faces.is_null() || matches!(def.shape, Shape::Parts(_)) {
            continue;
        }
        let (first, look) = owners
            .entry(def.textures)
            .or_insert_with(|| (def.name.clone(), faces));
        if *look != faces {
            clashes.push(format!("{first} / {}", def.name));
        }
    }
    assert!(clashes.is_empty(), "共用贴图编号：{clashes:?}");
}

/// 新程序旁边的资源优先；当前目录或程序旁边留着没有造型的旧资源时，改用齐全的那份。
#[test]
fn a_stale_pack_does_not_win_over_the_matching_one() {
    let root = std::env::temp_dir().join(format!("mw-pack-dirs-{}", std::process::id()));
    let pack = |name: &str, rigs: bool| {
        let dir = root.join(name).join("assets/packs/default");
        std::fs::create_dir_all(dir.join(if rigs { "models/rigs" } else { "models" })).unwrap();
        std::fs::write(dir.join("pack.json"), "{}").unwrap();
        dir
    };
    let (new, other) = (pack("new", true), pack("other", true));
    let old = pack("old", false);
    let find = |program: &str, current: &str| {
        super::find_default(Some(&root.join(program)), Some(&root.join(current)))
    };
    assert_eq!(find("new/mw-game", "other"), Some(new.clone()));
    assert_eq!(find("new/mw-game", "old"), Some(new.clone()));
    assert_eq!(find("old/mw-game", "new/deep/er"), Some(new));
    assert_eq!(find("elsewhere/bin/mw-game", "other"), Some(other));
    assert_eq!(find("old/mw-game", "elsewhere"), Some(old));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn entity_models_load_from_pack_with_partial_fallback() {
    let dir = std::env::temp_dir().join(format!("mw-entity-pack-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("models")).unwrap();
    std::fs::write(
        dir.join("models/creatures.json"),
        r#"{"format":1,"unit":40,"models":{
            "hound":{"parts":[{"name":"b","parent":"body","from":[-4,0,-4],"to":[4,10,4],"texture":"coat"}]},
            "dairy":{"parts":[{"name":"bad","parent":"body","from":[4,0,0],"to":[2,1,1],"texture":"coat"}]}
        }}"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("models/players.json"),
        r#"{"format":1,"unit":40,"models":{
            "smith":{"parts":[{"name":"t","parent":"torso","from":[-6,30,-4],"to":[6,56,4],"texture":"coat"}]}
        }}"#,
    )
    .unwrap();
    let mut models = mw_scene::voxel::models::Models::default();
    let warnings = super::load_entity_models(&dir, &mut models);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(models
        .creatures
        .get(mw_scene::voxel::creature::Species::Hound)
        .is_some());
    assert!(models
        .creatures
        .get(mw_scene::voxel::creature::Species::Dairy)
        .is_none());
    assert!(models
        .figures
        .get(mw_scene::voxel::figure::Style::Smith)
        .is_some());
    assert!(models
        .figures
        .get(mw_scene::voxel::figure::Style::Suit)
        .is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn environment_pack_defaults_empty_and_applies_custom_overrides() {
    let base = super::default_dir().unwrap();
    assert!(super::environment_from(std::slice::from_ref(&base), Some(&base)).is_empty());

    let custom = std::env::temp_dir().join(format!("mw-env-pack-{}", std::process::id()));
    std::fs::create_dir_all(&custom).unwrap();
    std::fs::write(
        custom.join("environment.json"),
        r##"{"sky":{"day":"#ff6633"},"fog":{"color":"#44aa88","start":0.3,"end":0.9}}"##,
    )
    .unwrap();
    let diff = super::environment_from(&[base.clone(), custom.clone()], Some(&base));
    assert!(diff.sky.day.is_some());
    assert!(diff.sky.night.is_none());
    assert!(diff.fog.color.is_some());
    assert_eq!(diff.fog.start, Some(0.3));
    assert_eq!(diff.fog.end, Some(0.9));

    std::fs::write(custom.join("environment.json"), "{").unwrap();
    let broken = super::environment_from(&[base.clone(), custom.clone()], Some(&base));
    assert!(broken.is_empty());
    std::fs::remove_dir_all(&custom).unwrap();
}
