//! `mw-network` 侧数据包依赖拓扑解析与 `/reload` 事务语义集成契约测试。

use std::collections::BTreeSet;

use mw_cheats::datapack::deps::{
    parse_manifest_text, reload_with_deps, resolve_load_order, DepError, PackDeps,
};
use mw_cheats::datapack::{
    DataPack, DataPackEntry, DataPackError, DataPackManifest, ReloadReport, ReloadableRegistry,
    ResourceCategory, CURRENT_PACK_FORMAT as VER,
};
use ResourceCategory::{Recipes, Tags};

fn tag(id: &str, payload: &str) -> DataPackEntry {
    DataPackEntry {
        category: Tags,
        id: id.into(),
        payload: payload.into(),
    }
}

fn mk(id: &str, ver: u32, on: bool, cats: &[ResourceCategory], es: Vec<DataPackEntry>) -> DataPack {
    DataPack {
        manifest: DataPackManifest {
            id: id.into(),
            format_version: ver,
            description: id.into(),
            enabled: on,
            categories: cats.iter().copied().collect(),
        },
        entries: es,
    }
}

fn mk_tag(id: &str, ver: u32, on: bool, entry_id: &str, payload: &str) -> DataPack {
    mk(id, ver, on, &[Tags], vec![tag(entry_id, payload)])
}

fn parse(_c: ResourceCategory, _id: &str, s: &str) -> Result<String, String> {
    if s.starts_with("bad:") {
        Err(s.into())
    } else {
        Ok(s.into())
    }
}

fn rl(
    reg: &mut ReloadableRegistry<String>,
    packs: &[DataPack],
    deps: &[PackDeps],
) -> Result<ReloadReport, DepError> {
    reload_with_deps(reg, packs, deps, parse)
}

fn on(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|s| (*s).into()).collect()
}

fn d(id: &str, req: &[&str]) -> PackDeps {
    PackDeps::new(id, req.iter().copied())
}

fn ver_err(id: &str, found: u32) -> DepError {
    DepError::DataPack(DataPackError::InvalidFormatVersion {
        pack_id: id.into(),
        found,
        expected: VER,
    })
}

#[test]
fn topo_sort_is_deterministic_across_input_orders() {
    let (base, ma, mb) = (d("base", &[]), d("mid_a", &["base"]), d("mid_b", &["base"]));
    let (top, ex, off) = (
        d("top", &["mid_b", "mid_a"]),
        d("extra", &[]),
        d("off", &["x"]),
    );
    let active = on(&["base", "mid_a", "mid_b", "top", "extra"]);
    let want = vec!["base", "extra", "mid_a", "mid_b", "top"];
    for specs in [
        vec![
            base.clone(),
            ma.clone(),
            mb.clone(),
            top.clone(),
            ex.clone(),
            off.clone(),
        ],
        vec![
            top.clone(),
            off.clone(),
            ex.clone(),
            mb.clone(),
            ma.clone(),
            base.clone(),
        ],
        vec![mb, top, base, ex, off, ma],
    ] {
        assert_eq!(resolve_load_order(&specs, &active).unwrap(), want);
    }
}

#[test]
fn missing_and_disabled_dependencies_are_rejected() {
    let err = resolve_load_order(&[d("addon", &["absent"])], &on(&["addon"])).unwrap_err();
    assert_eq!(
        err,
        DepError::MissingDependency {
            pack_id: "addon".into(),
            missing: "absent".into(),
        }
    );
    let specs = [d("core", &[]), d("addon", &["core"])];
    let err = resolve_load_order(&specs, &on(&["addon"])).unwrap_err();
    assert_eq!(
        err,
        DepError::DisabledDependency {
            pack_id: "addon".into(),
            dependency: "core".into(),
        }
    );
}

#[test]
fn cyclic_dependencies_are_rejected_deterministically() {
    let (a, b, c) = (d("a", &["b"]), d("b", &["c"]), d("c", &["a"]));
    let active = on(&["a", "b", "c"]);
    let fwd = resolve_load_order(&[a.clone(), b.clone(), c.clone()], &active).unwrap_err();
    assert_eq!(fwd, resolve_load_order(&[c, b, a], &active).unwrap_err());
    let cycle = ["a", "b", "c", "a"].map(String::from).to_vec();
    assert_eq!(fwd, DepError::CycleDetected { cycle });
    let self_err = resolve_load_order(&[d("solo", &["solo"])], &on(&["solo"])).unwrap_err();
    assert_eq!(
        self_err,
        DepError::CycleDetected {
            cycle: vec!["solo".into(), "solo".into()],
        }
    );
}

#[test]
fn format_version_mismatch_is_rejected_and_preserves_snapshot() {
    let next = VER + 1;
    let txt = format!("id = legacy\nformat_version = {next}\ncategories = tags\n");
    assert_eq!(
        parse_manifest_text(&txt, VER).unwrap_err(),
        ver_err("legacy", next)
    );
    let mut reg = ReloadableRegistry::new(VER);
    rl(
        &mut reg,
        &[mk_tag("base", VER, true, "core:gear", "v1")],
        &[],
    )
    .unwrap();
    let prev = reg.snapshot().clone();
    for bad_ver in [0, next] {
        let bad = mk_tag("base", bad_ver, true, "core:gear", "v2");
        assert_eq!(
            rl(&mut reg, &[bad], &[]).unwrap_err(),
            ver_err("base", bad_ver)
        );
        assert_eq!((reg.snapshot(), reg.generation()), (&prev, 1));
    }
}

#[test]
fn reload_commits_atomically_with_dependency_override_order() {
    let b_txt = format!("id = base\nformat_version = {VER}\ncategories = tags, recipes\n");
    let p_txt = format!("id = patch\nformat_version = {VER}\ncategories = tags\ndepends = base\n");
    let bm = parse_manifest_text(&b_txt, VER).unwrap();
    let pm = parse_manifest_text(&p_txt, VER).unwrap();
    let bolt = DataPackEntry {
        category: Recipes,
        id: "core:bolt".into(),
        payload: "iron".into(),
    };
    let packs = [
        DataPack {
            manifest: pm.manifest,
            entries: vec![tag("core:slab", "patch_v")],
        },
        mk_tag("off", VER, false, "core:slab", "off_v"),
        DataPack {
            manifest: bm.manifest,
            entries: vec![tag("core:slab", "base_v"), bolt],
        },
    ];
    let deps = [PackDeps {
        pack_id: "patch".into(),
        requires: pm.requires,
    }];
    let mut reg = ReloadableRegistry::new(VER);
    let rep = rl(&mut reg, &packs, &deps).unwrap();
    assert_eq!(
        (rep.generation, rep.entry_count, rep.override_count),
        (1, 2, 1)
    );
    assert_eq!(rep.active_packs, ["base", "patch"]);
    assert_eq!(rep.skipped_packs, ["off"]);
    let slab = reg.get(Tags, "core:slab").unwrap();
    assert_eq!(
        (slab.pack_id.as_str(), slab.value.as_str()),
        ("patch", "patch_v")
    );
}

#[test]
fn reload_failure_rolls_back_and_preserves_previous_snapshot() {
    let mut reg = ReloadableRegistry::new(VER);
    let base = mk_tag("base", VER, true, "core:frame", "ok");
    rl(&mut reg, std::slice::from_ref(&base), &[]).unwrap();
    let prev = reg.snapshot().clone();

    let bad = mk_tag("ov", VER, true, "core:frame", "bad:x");
    let err = rl(&mut reg, &[base.clone(), bad], &[d("ov", &["base"])]);
    assert!(matches!(
        err,
        Err(DepError::DataPack(DataPackError::ParseFailed { .. }))
    ));
    assert_eq!(reg.snapshot(), &prev);

    let err = rl(&mut reg, std::slice::from_ref(&base), &[d("base", &["x"])]);
    assert!(matches!(err, Err(DepError::MissingDependency { .. })));
    assert_eq!(reg.snapshot(), &prev);

    let ov = mk("ov", VER, true, &[Tags], vec![]);
    let err = rl(
        &mut reg,
        &[base, ov],
        &[d("base", &["ov"]), d("ov", &["base"])],
    );
    assert!(matches!(err, Err(DepError::CycleDetected { .. })));
    assert_eq!(reg.snapshot(), &prev);

    let bad_cat = DataPackEntry {
        category: Recipes,
        id: "core:g".into(),
        payload: "x".into(),
    };
    let err = rl(
        &mut reg,
        &[mk("base", VER, true, &[Tags], vec![bad_cat])],
        &[],
    );
    assert!(matches!(
        err,
        Err(DepError::DataPack(DataPackError::UndeclaredCategory { .. }))
    ));
    assert_eq!(reg.snapshot(), &prev);
}

#[test]
fn repeated_reload_is_idempotent() {
    let packs = [
        mk_tag("base", VER, true, "core:plate", "steel"),
        mk_tag("patch", VER, true, "core:plate", "alloy"),
    ];
    let deps = [d("patch", &["base"])];
    let mut reg = ReloadableRegistry::new(VER);
    let r1 = rl(&mut reg, &packs, &deps).unwrap();
    let s1 = reg.snapshot().clone();
    let r2 = rl(&mut reg, &packs, &deps).unwrap();
    let s2 = reg.snapshot().clone();
    assert_eq!((r1.generation, r2.generation), (1, 2));
    assert_eq!(
        (r1.active_packs, r1.skipped_packs),
        (r2.active_packs, r2.skipped_packs)
    );
    assert_eq!(
        (r1.entry_count, r1.override_count),
        (r2.entry_count, r2.override_count)
    );
    assert_eq!((s1.active_packs, s1.entries), (s2.active_packs, s2.entries));
}
