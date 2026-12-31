//! `mw-packs` 内置包清单、版本配置、区域建造器、方块阶段、意图分派与机器接线的集成测试。
//! 聚焦跨模块接线契约、顺序确定性、拒收路径与 64 位远坐标 `Coord` 边界，默认特性与全特性均适用。

use mw_items::Catalog;
use mw_packs::{
    base_material_items, builtin, translate_intent, BlockStage, Edition, MAX_INTENT_FIELD,
};
use mw_runtime::{resolve_packs, PackRequirements, SemVer, ENGINE_VERSION};
use mw_world::{BlockRegistry, Registry};

const ALL_STAGES: [BlockStage; 4] = [
    BlockStage::Foundation,
    BlockStage::Structures,
    BlockStage::Packs,
    BlockStage::Tail,
];

#[test]
fn builtin_manifests_version_and_order_are_deterministic() {
    let (first, second) = (builtin(), builtin());
    let (m1, m2) = (first.manifests(), second.manifests());
    assert_eq!(m1, m2, "内置包清单顺序与内容必须确定");

    let plan1 = resolve_packs(ENGINE_VERSION, &m1).unwrap();
    let plan2 = resolve_packs(ENGINE_VERSION, &m2).unwrap();
    let req1 = PackRequirements::from_plan(ENGINE_VERSION, &plan1);
    let req2 = PackRequirements::from_plan(ENGINE_VERSION, &plan2);
    assert_eq!(req1, req2, "装配计划摘要必须确定");
    for m in &plan1.ordered {
        assert_eq!(m.version, ENGINE_VERSION, "包 {} 版本与底座一致", m.id);
        assert_eq!(m.engine_min, ENGINE_VERSION, "包 {} 最低底座版本一致", m.id);
    }

    let empty = resolve_packs(ENGINE_VERSION, &[]).unwrap();
    assert!(first.actor_kinds(&empty).is_empty());
    let mut blocks = Registry::new();
    for stage in ALL_STAGES {
        first
            .register_blocks_at(&empty, stage, &mut blocks)
            .unwrap();
    }
    assert_eq!(blocks.len(), 1, "空计划只含空气方块");
    assert_eq!(
        first.append_items(&empty, &mut Catalog::default()).unwrap(),
        0
    );
    if let Some(any) = m1.first().copied() {
        assert!(resolve_packs(SemVer::new(0, 1, 0), &[any]).is_err());
    }
}

#[test]
fn edition_metadata_settings_and_quest_layers_are_consistent() {
    let mut ids: Vec<&str> = Edition::ALL.iter().map(|e| e.id()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), Edition::ALL.len(), "版本标识必须唯一");
    for bad in ["", "FULL", "hard", "edition_light", "edition_sky"] {
        assert_eq!(Edition::from_id(bad), None, "未知版本标识应拒收: {bad}");
    }

    assert_eq!(Edition::of_packs(std::iter::empty()), Edition::Full);
    assert_eq!(Edition::of_packs(["unknown"]), Edition::Full);
    assert_eq!(Edition::of_packs(["unknown", "edition_sky"]), Edition::Sky);
    assert_eq!(Edition::of_packs(["edition_light"]), Edition::Light);
    assert!(Edition::Full.manifest().is_none());
    assert!(Edition::Full.quest_layers().is_empty());
    assert!(Edition::Full.settings().goal.is_none());
    Edition::Full
        .apply(&mut Catalog::default(), |_| true)
        .unwrap();

    for edition in [Edition::Light, Edition::Sky] {
        let manifest = edition.manifest().expect("非完整版必须携带清单");
        assert_eq!(manifest.version, ENGINE_VERSION);
        assert_eq!(manifest.engine_min, ENGINE_VERSION);
        assert!(manifest.deps.iter().any(|d| d.id == "machine"));
        let layers = edition.quest_layers();
        assert!(!layers.is_empty(), "{} 应含任务层", edition.id());
        for (idx, layer) in layers.iter().enumerate() {
            let _: serde_json::Value = serde_json::from_str(layer)
                .unwrap_or_else(|e| panic!("{} 任务层 {idx} 解析失败: {e}", edition.id()));
        }
        let goal = edition.settings().goal.as_deref();
        assert!(goal.is_some_and(|g| !g.is_empty()), "{}", edition.id());
    }
}

#[test]
fn intent_field_limit_and_unknown_system_rejection() {
    assert_eq!(MAX_INTENT_FIELD, 128);
    assert!(translate_intent("unknown:sys", "ping", "", |_| None).is_err());
    assert!(translate_intent("base:magic_victory", "drop", "", |_| None).is_err());
    assert!(translate_intent("base:magic_victory", "sync", "extra", |_| None).is_err());

    #[cfg(not(feature = "magic"))]
    {
        assert!(base_material_items().is_empty());
        assert!(translate_intent(
            "base:magic_victory",
            "stabilize",
            "0 10000000000 4 -20000000000",
            |_| Some("stabilizer_brick".into()),
        )
        .is_err());
    }
}

#[cfg(feature = "area")]
mod area_wiring {
    use mw_items::{Catalog, ItemId, ItemRegistry, PlayerInv};
    use mw_packs::area::{builder_tier, AreaError, AreaJob, AreaTool, AreaWorld};
    use mw_runtime::Coord;
    use mw_world::{BlockId, AIR};
    use std::collections::BTreeMap;

    const STONE: BlockId = BlockId(1);
    const FAR: Coord = 10_000_000_000;

    struct SparseGrid {
        loaded: bool,
        cells: BTreeMap<[Coord; 3], BlockId>,
        stone: ItemId,
    }

    impl AreaWorld for SparseGrid {
        fn block(&self, cell: [Coord; 3]) -> Option<BlockId> {
            self.loaded
                .then(|| self.cells.get(&cell).copied().unwrap_or(AIR))
        }
        fn set(&mut self, cell: [Coord; 3], block: BlockId) {
            self.cells.insert(cell, block);
        }
        fn movable(&self, _: [Coord; 3], block: BlockId) -> Option<ItemId> {
            self.placeable(block)
        }
        fn placeable(&self, block: BlockId) -> Option<ItemId> {
            (block == STONE).then_some(self.stone)
        }
        fn block_of(&self, item: ItemId) -> Option<BlockId> {
            (item == self.stone).then_some(STONE)
        }
    }

    fn test_items() -> ItemRegistry {
        let mut catalog = Catalog::default();
        let items = r#"{"items":[
            {"key":"stone","name":"石块","category":"material","max_stack":64,"color":1},
            {"key":"chalk","name":"粉笔","category":"material","max_stack":64,"color":2}
        ]}"#;
        catalog.append(items, r#"{"recipes":[]}"#).unwrap();
        catalog.build().unwrap().0
    }

    const TIERS: &[(&str, u8)] = &[("wand_wood", 0), ("area_builder_l1", 1)];

    #[test]
    fn builder_tier_and_far_coord_round_trip() {
        for (k, t) in TIERS
            .iter()
            .copied()
            .chain([("area_builder_l2", 2), ("area_builder_l3", 3)])
        {
            assert_eq!(builder_tier(k), Some(t));
        }
        for bad in ["", "stone", "area_builder_l0", "area_builder_l4"] {
            assert_eq!(builder_tier(bad), None);
        }
        let items = test_items();
        let (stone, chalk) = (items.id("stone").unwrap(), items.id("chalk").unwrap());
        let (mut world, mut inv, mut tool) = (
            SparseGrid {
                loaded: false,
                cells: BTreeMap::new(),
                stone,
            },
            PlayerInv::new(),
            AreaTool::default(),
        );
        let corners = [[FAR, 4, -FAR], [FAR + 1, 4, -FAR + 1]];
        let fill = |t: &mut AreaTool, item, w: &mut SparseGrid, bag: &mut PlayerInv| {
            t.run(1, AreaJob::Fill(item), corners, 0, true, w, bag, &items)
        };
        let err_bad = fill(&mut tool, chalk, &mut world, &mut inv);
        assert_eq!(err_bad, Err(AreaError::BadBlock));
        let err_un = fill(&mut tool, stone, &mut world, &mut inv);
        assert_eq!(err_un, Err(AreaError::Unloaded));
        world.loaded = true;
        let report = fill(&mut tool, stone, &mut world, &mut inv).unwrap();
        assert_eq!(report.changed, 4);
        assert_eq!(world.block([FAR + 1, 4, -FAR + 1]), Some(STONE));
        let last = tool.last_cells();
        assert!(last.len() == 4 && last.contains(&[FAR, 4, -FAR]));
        assert!(last.contains(&[FAR + 1, 4, -FAR + 1]));
        let delta = tool.delta(Some(1));
        let mut replayed = AreaTool::default();
        replayed.redo(&delta, 0).unwrap();
        assert_eq!(replayed.encode(), tool.encode());
        assert_eq!(tool.undo(true, &mut world, &mut inv, &items), Ok(4));
        assert_eq!(world.block([FAR, 4, -FAR]), Some(AIR));
    }
}

#[cfg(feature = "machine")]
#[test]
fn machine_builtin_wiring_and_grindstone_prefix_parity() {
    use mw_packs::{grindstone_products, GRINDSTONE};

    assert_eq!(GRINDSTONE, "base:grindstone");
    let reg = builtin();
    let machine = reg.get("machine").expect("machine 包已登记").manifest;
    let plan = resolve_packs(ENGINE_VERSION, &[machine]).unwrap();
    let mut blocks = Registry::new();
    reg.register_blocks_at(&plan, BlockStage::Foundation, &mut blocks)
        .unwrap();
    assert!(blocks.len() > 1, "机器包基础阶段应登记方块");
    for (prefixed, bare) in [
        ("base:iron_ore", "iron_ore"),
        ("base:copper_ingot", "copper_ingot"),
    ] {
        assert_eq!(grindstone_products(prefixed), grindstone_products(bare));
    }
    for bad in ["", "base:", "ore_unknown", "ingot_unknown"] {
        assert!(grindstone_products(bad).is_none(), "应拒收未知材料: {bad}");
    }
}

#[cfg(all(feature = "machine", feature = "blocks"))]
#[test]
fn builtin_machine_and_blocks_stages_are_deterministic_and_edition_resolvable() {
    let reg = builtin();
    let core: Vec<_> = reg
        .manifests()
        .into_iter()
        .filter(|m| m.id == "machine" || m.id == "blocks")
        .collect();
    assert_eq!(core.len(), 2);
    let build = || {
        let plan = resolve_packs(ENGINE_VERSION, &core).unwrap();
        let mut blocks = Registry::new();
        for stage in ALL_STAGES {
            reg.register_blocks_at(&plan, stage, &mut blocks).unwrap();
        }
        blocks
    };
    let (a, b) = (build(), build());
    assert_eq!(a.len(), b.len());
    for idx in 0..a.len() as u32 {
        let id = mw_world::BlockId(idx);
        assert_eq!(a.def(id).map(|d| &d.name), b.def(id).map(|d| &d.name));
    }
    for edition in [Edition::Light, Edition::Sky] {
        let mut manifests = core.clone();
        manifests.push(edition.manifest().unwrap());
        let plan = resolve_packs(ENGINE_VERSION, &manifests).unwrap();
        assert_eq!(
            Edition::of_packs(plan.ordered.iter().map(|m| m.id)),
            edition
        );
    }
}

#[cfg(feature = "magic")]
#[test]
fn intent_magic_victory_accepts_far_coords_and_rejects_bad_args() {
    use mw_runtime::Coord;

    let mats = base_material_items();
    assert!(!mats.is_empty());
    assert_eq!(mats, base_material_items());

    let (x, z): (Coord, Coord) = (10_000_000_000, -20_000_000_000);
    let arg = format!("2 {x} 6 {z}");
    let expect = ("base:magic_victory", format!("stabilize {x} 6 {z}"));
    for held in ["stabilizer_brick", "base:stabilizer_brick"] {
        let got = translate_intent("base:magic_victory", "stabilize", &arg, |s| {
            (s == 2).then(|| held.into())
        })
        .unwrap();
        assert_eq!(got, expect);
    }
    assert_eq!(
        translate_intent("base:magic_victory", "sync", "", |_| None).unwrap(),
        ("base:magic_victory", "sync".to_owned())
    );
    for bad in ["0 1 2", "x 1 2 3", "0 bad 2 3", "0 1 bad 3", "0 1 2 bad"] {
        let res = translate_intent("base:magic_victory", "stabilize", bad, |_| {
            Some("stabilizer_brick".into())
        });
        assert!(res.is_err(), "应拒收非法参数: {bad}");
    }
    assert!(translate_intent("base:magic_victory", "stabilize", &arg, |_| None).is_err());
    let wrong = translate_intent("base:magic_victory", "stabilize", &arg, |_| {
        Some("stone".into())
    });
    assert!(wrong.is_err());
}
