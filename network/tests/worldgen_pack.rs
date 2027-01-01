//! 验证内外地形包的目录、依赖、展开式快照与整批回滚。
use mw_items::ItemRegistry;
use mw_network::authority::datapack::{
    discover, DataPackEntry, DataPackInput, DataPackStore, ResourceCategory,
};
use mw_world::Registry;
use mw_worldgen::{
    landscape::{self, Definition, Shape, SurfaceMode},
    palette_block, Palette,
};
use std::{fs, path::Path};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../examples/worldgen");
const MANIFEST: &str = include_str!("../../examples/worldgen/tide/pack.txt");
const CATEGORY: ResourceCategory = ResourceCategory::WorldgenOverrides;

fn entry(path: &str, text: &str) -> DataPackEntry {
    DataPackEntry {
        category: CATEGORY,
        id: path.to_owned(),
        payload: text.to_owned(),
    }
}

fn ranges() -> Vec<DataPackEntry> {
    landscape::builtin_files()
        .map(|(path, text)| entry(path, text))
        .collect()
}

fn tide() -> Vec<DataPackEntry> {
    let mut entries = Vec::new();
    let dir = Path::new(ROOT).join("tide/worldgen_overrides");
    for class in fs::read_dir(&dir).unwrap() {
        for file in fs::read_dir(class.unwrap().path()).unwrap() {
            let path = file.unwrap().path();
            let id = path.strip_prefix(&dir).unwrap().with_extension("");
            entries.push(entry(
                &id.to_string_lossy().replace('\\', "/"),
                &fs::read_to_string(path).unwrap(),
            ));
        }
    }
    entries
}

fn pack<'a>(manifest: &'a str, entries: &'a [DataPackEntry]) -> DataPackInput<'a> {
    DataPackInput { manifest, entries }
}

#[test]
fn builtin_round_trip() {
    let preset = landscape::builtin();
    assert_eq!(preset.id, landscape::BUILTIN_ID);
    assert_eq!(preset.name, "山海大陆");
    assert_eq!(preset.recipes[0].shape, Shape::Alpine);
    assert_eq!(preset.recipes.len(), 3);
    assert_eq!(Definition::decode(&preset.encode()).unwrap(), preset);
    for mutate in [r#""version":2"#, r#""sea":-1"#, r#""unknown":0"#] {
        let mut json: serde_json::Value = serde_json::from_slice(&preset.encode()).unwrap();
        let change: serde_json::Value = serde_json::from_str(&format!("{{{mutate}}}")).unwrap();
        json.as_object_mut()
            .unwrap()
            .extend(change.as_object().unwrap().clone());
        assert!(Definition::decode(&serde_json::to_vec(&json).unwrap()).is_err());
    }
}

#[test]
fn same_definitions_after_reversing_packs_and_files() {
    let mut first = ranges();
    let mut second = tide();
    let items = ItemRegistry::default();
    let mut store = DataPackStore::default();
    let before = store
        .reload(
            &[pack(landscape::MANIFEST, &first), pack(MANIFEST, &second)],
            &items,
        )
        .unwrap()
        .0;
    let list = store.landscapes().to_vec();
    assert_eq!(list.len(), 4);
    assert_eq!(list[0], landscape::builtin());
    assert_eq!(list[3].id, "tide:presets/bay");
    assert_eq!(discover(Path::new(ROOT)).unwrap(), list);
    let palette = Palette::register(&mut Registry::new()).unwrap();
    for d in &list {
        for r in &d.recipes {
            palette_block(&palette, &r.surface).unwrap();
            palette_block(&palette, &r.rock).unwrap();
        }
    }
    first.reverse();
    second.reverse();
    let after = store
        .reload(
            &[pack(MANIFEST, &second), pack(landscape::MANIFEST, &first)],
            &items,
        )
        .unwrap()
        .0;
    assert_eq!(before.summary_digest, after.summary_digest);
    assert_eq!(list, store.landscapes());

    let original = list[3].encode();
    let recipe = second
        .iter_mut()
        .find(|e| e.id == "continents/isle")
        .unwrap();
    recipe.payload = recipe.payload.replace("4096", "4097");
    store.reload(&[pack(MANIFEST, &second)], &items).unwrap();
    assert_ne!(store.landscapes()[0].digest(), list[3].digest());
    store.reload(&[], &items).unwrap();
    assert!(store.landscapes().is_empty());
    assert_eq!(Definition::decode(&original).unwrap(), list[3]);
}

#[test]
fn mixed_batch_must_not_replace_the_catalog_or_raw_snapshot() {
    let mut store = DataPackStore::default();
    let first = ranges();
    let items = ItemRegistry::default();
    store
        .reload(&[pack(landscape::MANIFEST, &first)], &items)
        .unwrap();
    let list = store.landscapes().to_vec();
    let snapshot = store.snapshot().clone();
    let summaries = store.summaries().clone();
    for (path, key, value) in [
        ("presets/bay", "sea", "129"),
        ("presets/bay", "hydrology_version", "2"),
        ("presets/bay", "ecology_version", "2"),
        ("presets/bay", "version", "2"),
        ("continents/isle", "size", "32769"),
        ("continents/isle", "grid", "999999"),
        ("continents/isle", "erosion", "101"),
        ("continents/isle", "spacing", "1"),
        ("continents/isle", "biome", r#""tide:biomes/gone""#),
        ("biomes/lagoon", "snow_line", "-1"),
        ("biomes/lagoon", "rain", "110"),
        ("biomes/lagoon", "vegetation", "110"),
        ("palettes/sun", "rock", r#""base:missing""#),
        ("palettes/sun", "surface", r#""base:water""#),
    ] {
        let mut second = tide();
        let target = second.iter_mut().find(|e| e.id == path).unwrap();
        let mut json: serde_json::Value = serde_json::from_str(&target.payload).unwrap();
        json[key] = serde_json::from_str(value).unwrap();
        target.payload = json.to_string();
        let err = store
            .reload(
                &[pack(landscape::MANIFEST, &first), pack(MANIFEST, &second)],
                &items,
            )
            .unwrap_err();
        let msg = format!("{err:#}");
        assert!(
            msg.contains("tide") && msg.contains(path) && msg.contains(key),
            "{msg}"
        );
        assert_eq!(&snapshot, store.snapshot());
        assert_eq!(&summaries, store.summaries());
        assert_eq!(list, store.landscapes());
    }
}

#[test]
fn invalid_weights_duplicates_and_grid_budget() {
    let items = ItemRegistry::default();
    for (count, weight, field) in [
        (0, 1, "continents"),
        (1, 0, "weight"),
        (1, 1_000_001, "weight"),
        (2, 1, "重复"),
        (17, 1, "网格"),
    ] {
        let mut second = tide();
        let choice = serde_json::json!({"id":"tide:continents/isle","weight":weight});
        second
            .iter_mut()
            .find(|e| e.id == "presets/bay")
            .unwrap()
            .payload = serde_json::json!({
            "version":1,"name":"重叠","continents":vec![choice;count]
        })
        .to_string();
        let err = DataPackStore::default()
            .reload(&[pack(MANIFEST, &second)], &items)
            .unwrap_err();
        assert!(err.to_string().contains(field), "{err:#}");
    }
    let mut duplicates = tide();
    duplicates.push(duplicates[0].clone());
    assert!(DataPackStore::default()
        .reload(&[pack(MANIFEST, &duplicates)], &items)
        .is_err());
}

#[test]
fn directory_preset_uses_explicit_dependencies_and_its_own_namespace() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let modes = discover(&root.join("absent")).unwrap();
    assert_eq!(modes[0], landscape::builtin());
    assert_eq!(
        modes
            .iter()
            .map(|m| (m.surface_mode, m.settlements))
            .collect::<Vec<_>>(),
        [
            (SurfaceMode::Classic, true),
            (SurfaceMode::Basic, false),
            (SurfaceMode::Smooth, true)
        ]
    );
    for mode in &modes {
        assert_eq!(mode.hydrology_version, 1);
        assert_eq!(
            mode.ecology_version,
            u8::from(mode.surface_mode != SurfaceMode::Basic)
        );
        assert_eq!(Definition::decode(&mode.encode()).unwrap(), *mode);
    }
    let pack = root.join("any");
    let resources = pack.join("worldgen_overrides/presets");
    fs::create_dir_all(&resources).unwrap();
    let manifest = pack.join("pack.txt");
    let base = "id = alt\nformat_version = 1\ncategories = worldgen_overrides\n";
    fs::write(&manifest, base).unwrap();
    fs::write(
        resources.join("grand.json"),
        r#"{"version":1,"name":"深湾","continents":[{"id":"ranges:continents/inlet","weight":1}]}"#,
    )
    .unwrap();
    assert!(discover(root).unwrap_err().contains("depends"));
    fs::write(&manifest, format!("{base}depends = ranges")).unwrap();
    let list = discover(root).unwrap();
    assert_eq!(list.len(), 4);
    assert_eq!(list[0], landscape::builtin());
    assert_eq!(list[1].id, "alt:presets/grand");
    assert_eq!(list[1].sea, 62);
    assert_eq!(list[1].ecology_version, 0);
    assert_eq!(list[1].recipes[0].shape, Shape::Fjord);
    fs::write(&manifest, format!("{base}depends = alt")).unwrap();
    assert!(discover(root).unwrap_err().contains("cycle"));
}
