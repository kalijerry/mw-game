//! 版本标识、清单记录和差异筛选。

use super::*;
use mw_runtime::resolve_packs;

#[test]
fn ids_and_manifest_round_trip() {
    for edition in Edition::ALL {
        assert_eq!(Edition::from_id(edition.id()), Some(edition));
        let ids = edition.manifest().map(|m| m.id);
        assert_eq!(Edition::of_packs(ids), edition);
    }
    assert_eq!(Edition::of_packs(["machine"]), Edition::Full);
    let light: Vec<_> = Edition::Light.manifest().into_iter().collect();
    assert!(
        resolve_packs(ENGINE_VERSION, &light).is_err(),
        "离开工业包开不了"
    );
}

#[test]
fn differences_for_disabled_packs_are_skipped() {
    let list = [("farm", r#"{"remove":["nothing"]}"#)];
    let mut catalog = Catalog::default();
    assert!(apply_list(&list, &mut catalog, |_| false).is_ok());
    assert!(apply_list(&list, &mut catalog, |p| p == "farm").is_err());
}

#[test]
fn shipped_data_parses() {
    for edition in Edition::ALL {
        edition.apply(&mut Catalog::default(), |_| false).unwrap();
    }
}

#[test]
fn settings_reject_unknown_keys() {
    let sky = settings::parse(settings::SKY_JSON).unwrap();
    assert_eq!(sky.goal, Edition::Sky.settings().goal);
    let light = settings::parse(settings::LIGHT_JSON).unwrap();
    assert_eq!(light.goal, Edition::Light.settings().goal);
    assert!(Edition::Full.settings().goal.is_none());
    for bad in [r#"{"gaol":"a:b"}"#, r#"{"rules":{"nope":1}}"#] {
        assert!(settings::parse(bad).is_err(), "{bad}");
    }
}
