//! 从 `tests` 拆出：`a_stale_pack_does_not_win_over_the_matching_one`、`entity_models_load_from_pack_with_partial_fallback`、`environment_pack_defaults_empty_and_applies_custom_overrides`。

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
        super::super::find_default(Some(&root.join(program)), Some(&root.join(current)))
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
    let warnings = super::super::load_entity_models(&dir, &mut models);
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
    let base = super::super::default_dir().unwrap();
    assert!(super::super::environment_from(std::slice::from_ref(&base), Some(&base)).is_empty());

    let custom = std::env::temp_dir().join(format!("mw-env-pack-{}", std::process::id()));
    std::fs::create_dir_all(&custom).unwrap();
    std::fs::write(
        custom.join("environment.json"),
        r##"{"sky":{"day":"#ff6633"},"fog":{"color":"#44aa88","start":0.3,"end":0.9}}"##,
    )
    .unwrap();
    let diff = super::super::environment_from(&[base.clone(), custom.clone()], Some(&base));
    assert!(diff.sky.day.is_some());
    assert!(diff.sky.night.is_none());
    assert!(diff.fog.color.is_some());
    assert_eq!(diff.fog.start, Some(0.3));
    assert_eq!(diff.fog.end, Some(0.9));

    std::fs::write(custom.join("environment.json"), "{").unwrap();
    let broken = super::super::environment_from(&[base.clone(), custom.clone()], Some(&base));
    assert!(broken.is_empty());
    std::fs::remove_dir_all(&custom).unwrap();
}
