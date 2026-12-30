//! 数据包依赖拓扑排序、缺失/禁用/环路检测与清单文本解析的确定性集成测试。

use std::collections::BTreeSet;

use mw_cheats::datapack::deps::{
    parse_manifest_text, reload_with_deps, resolve_load_order, DepError, PackDeps,
};
use mw_cheats::datapack::{
    DataPack, DataPackEntry, DataPackError, DataPackManifest, ReloadableRegistry, ResourceCategory,
    CURRENT_PACK_FORMAT,
};

fn enabled_set(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|s| (*s).to_owned()).collect()
}

fn make_pack(
    id: &str,
    enabled: bool,
    categories: &[ResourceCategory],
    entries: &[(&str, ResourceCategory, &str)],
) -> DataPack {
    DataPack {
        manifest: DataPackManifest {
            id: id.to_owned(),
            format_version: CURRENT_PACK_FORMAT,
            description: format!("pack {id}"),
            enabled,
            categories: categories.iter().copied().collect(),
        },
        entries: entries
            .iter()
            .map(|(eid, cat, payload)| DataPackEntry {
                category: *cat,
                id: (*eid).to_owned(),
                payload: (*payload).to_owned(),
            })
            .collect(),
    }
}

#[test]
fn resolves_diamond_dag_with_lexicographical_tie_break() {
    let specs_a = vec![
        PackDeps::new("leaf", ["mid_b", "mid_a"]),
        PackDeps::new("mid_b", ["core"]),
        PackDeps::new("mid_a", ["core"]),
        PackDeps::new("core", Vec::<&str>::new()),
        PackDeps::new("alpha", Vec::<&str>::new()),
    ];
    let mut specs_b = specs_a.clone();
    specs_b.reverse();
    let enabled = enabled_set(&["alpha", "core", "mid_a", "mid_b", "leaf"]);

    let order_a = resolve_load_order(&specs_a, &enabled).expect("dag should resolve");
    let order_b = resolve_load_order(&specs_b, &enabled).expect("reversed input matches");
    assert_eq!(order_a, vec!["alpha", "core", "mid_a", "mid_b", "leaf"]);
    assert_eq!(order_a, order_b);
}

#[test]
fn rejects_missing_and_disabled_dependencies() {
    let missing_specs = vec![PackDeps::new("addon", ["core"])];
    let err = resolve_load_order(&missing_specs, &enabled_set(&["addon"]))
        .expect_err("missing dep must fail");
    assert_eq!(
        err,
        DepError::MissingDependency {
            pack_id: "addon".to_owned(),
            missing: "core".to_owned(),
        }
    );

    let disabled_specs = vec![
        PackDeps::new("core", Vec::<&str>::new()),
        PackDeps::new("addon", ["core"]),
    ];
    let err = resolve_load_order(&disabled_specs, &enabled_set(&["addon"]))
        .expect_err("disabled dep must fail");
    assert_eq!(
        err,
        DepError::DisabledDependency {
            pack_id: "addon".to_owned(),
            dependency: "core".to_owned(),
        }
    );

    // 禁用包自身的缺失依赖不会阻断启用包的解析。
    let skipped = vec![
        PackDeps::new("core", Vec::<&str>::new()),
        PackDeps::new("disabled_addon", ["nonexistent"]),
    ];
    assert_eq!(
        resolve_load_order(&skipped, &enabled_set(&["core"])).expect("disabled ignored"),
        vec!["core"]
    );
}

#[test]
fn detects_self_and_multi_node_cycles() {
    let self_cycle = vec![PackDeps::new("loop_a", ["loop_a"])];
    assert_eq!(
        resolve_load_order(&self_cycle, &enabled_set(&["loop_a"])),
        Err(DepError::CycleDetected {
            cycle: vec!["loop_a".to_owned(), "loop_a".to_owned()],
        })
    );

    let tri_cycle = vec![
        PackDeps::new("z_tail", ["a"]),
        PackDeps::new("c", ["a"]),
        PackDeps::new("b", ["c"]),
        PackDeps::new("a", ["b"]),
    ];
    let err = resolve_load_order(&tri_cycle, &enabled_set(&["a", "b", "c", "z_tail"]))
        .expect_err("3-node cycle must fail");
    assert_eq!(
        err,
        DepError::CycleDetected {
            cycle: vec![
                "a".to_owned(),
                "b".to_owned(),
                "c".to_owned(),
                "a".to_owned()
            ],
        }
    );
    assert!(err.to_string().contains("a -> b -> c -> a"));
}

#[test]
fn rejects_duplicate_and_invalid_ids_and_deduplicates_requires() {
    let dup = vec![
        PackDeps::new("core", Vec::<&str>::new()),
        PackDeps::new("core", Vec::<&str>::new()),
    ];
    assert_eq!(
        resolve_load_order(&dup, &enabled_set(&["core"])),
        Err(DepError::DuplicatePackId("core".to_owned()))
    );

    let bad = vec![PackDeps::new("BadId", Vec::<&str>::new())];
    assert_eq!(
        resolve_load_order(&bad, &enabled_set(&["BadId"])),
        Err(DepError::InvalidPackId("BadId".to_owned()))
    );

    let dedup = vec![
        PackDeps::new("base", Vec::<&str>::new()),
        PackDeps::new("patch", ["base", "base"]),
    ];
    assert_eq!(
        resolve_load_order(&dedup, &enabled_set(&["base", "patch"])).expect("dedup ok"),
        vec!["base", "patch"]
    );
}

#[test]
fn parses_and_validates_manifest_text() {
    let text = "\
# 数据包清单示例
id = sample_pack
format_version = 1
description = custom recipes and tags
enabled = true
categories = recipes, tags
depends = base_core, extra_lib, base_core
";
    let parsed = parse_manifest_text(text, CURRENT_PACK_FORMAT).expect("valid manifest");
    assert_eq!(parsed.manifest.id, "sample_pack");
    assert_eq!(parsed.manifest.format_version, 1);
    assert!(parsed.manifest.enabled);
    assert_eq!(
        parsed.manifest.categories,
        [ResourceCategory::Tags, ResourceCategory::Recipes]
            .into_iter()
            .collect()
    );
    assert_eq!(
        parsed.requires,
        ["base_core".to_owned(), "extra_lib".to_owned()]
            .into_iter()
            .collect()
    );

    assert!(matches!(
        parse_manifest_text("format_version = 1\n", CURRENT_PACK_FORMAT),
        Err(DepError::ManifestParse { line: 0, .. })
    ));
    assert!(matches!(
        parse_manifest_text(
            "id = a\nformat_version = 1\nunknown = 1\n",
            CURRENT_PACK_FORMAT
        ),
        Err(DepError::ManifestParse { line: 3, .. })
    ));
    assert!(matches!(
        parse_manifest_text(
            "id = a\nformat_version = 1\ncategories = bogus\n",
            CURRENT_PACK_FORMAT
        ),
        Err(DepError::ManifestParse { line: 3, .. })
    ));
    assert_eq!(
        parse_manifest_text("id = a\nformat_version = 9\n", CURRENT_PACK_FORMAT),
        Err(DepError::DataPack(DataPackError::InvalidFormatVersion {
            pack_id: "a".to_owned(),
            found: 9,
            expected: CURRENT_PACK_FORMAT,
        }))
    );
}

#[test]
fn reload_with_deps_applies_topo_order_and_rolls_back_on_dep_error() {
    let base = make_pack(
        "base",
        true,
        &[ResourceCategory::Recipes],
        &[("core:gear", ResourceCategory::Recipes, "base_gear")],
    );
    let patch = make_pack(
        "patch",
        true,
        &[ResourceCategory::Recipes],
        &[("core:gear", ResourceCategory::Recipes, "patch_gear")],
    );
    let deps = vec![PackDeps::new("patch", ["base"])];
    let mut registry = ReloadableRegistry::new(CURRENT_PACK_FORMAT);

    let report = reload_with_deps(&mut registry, &[patch, base], &deps, |_, _, p| {
        Ok(p.to_owned())
    })
    .expect("reload should succeed");
    assert_eq!(report.generation, 1);
    assert_eq!(report.active_packs, vec!["base", "patch"]);
    assert_eq!(
        registry
            .get(ResourceCategory::Recipes, "core:gear")
            .unwrap()
            .value,
        "patch_gear"
    );

    let old_snap = registry.snapshot().clone();
    let cyclic_a = make_pack("a", true, &[], &[]);
    let cyclic_b = make_pack("b", true, &[], &[]);
    let cyclic_deps = vec![PackDeps::new("a", ["b"]), PackDeps::new("b", ["a"])];
    let err = reload_with_deps(
        &mut registry,
        &[cyclic_a, cyclic_b],
        &cyclic_deps,
        |_, _, p| Ok(p.to_owned()),
    )
    .expect_err("cycle must abort reload");
    assert!(matches!(err, DepError::CycleDetected { .. }));
    assert_eq!(registry.generation(), 1);
    assert_eq!(registry.snapshot(), &old_snap);
}
