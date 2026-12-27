//! `pack_wire` 的测试。

use super::*;

#[test]
fn tables_beside_a_given_list_keep_its_ids() {
    let ordered = mw_packs::builtin().manifests().into_iter().collect();
    let plan = PackPlan { ordered };
    // 和装配计划自己的顺序不同、只有一部分物品的表。
    let sandbox = |order: &[String]| {
        let mut some = Catalog::default();
        mw_sandbox::append_items(&mut some).unwrap();
        some.build_ordered(order).unwrap().0
    };
    let items = sandbox(&[]);
    let keys = items.ids().map(|id| items.get(id).key.clone());
    let mut order: Vec<String> = keys.collect();
    order.reverse();
    let given = sandbox(&order);

    let tables = Tables::matching(&plan, &given, &Default::default()).unwrap();
    for id in given.ids() {
        assert_eq!(tables.items.get(id).key, given.get(id).key);
    }
    assert!(tables.items.ids().count() > given.ids().count());
}

struct Extra;

impl mw_packs::server::ServerPack for Extra {
    fn manifest(&self) -> mw_runtime::PackManifest {
        mw_packs::builtin().manifests()[0]
    }

    fn append_items(&self, catalog: &mut Catalog) -> Result<(), mw_items::DataError> {
        catalog.append(
            r#"{"items":[{"key":"probe:gem","name":"试件","category":"material","max_stack":1}]}"#,
            r#"{"recipes":[]}"#,
        )
    }
}

#[test]
fn custom_items_come_after_every_builtin_one() {
    let ordered = mw_packs::builtin().manifests();
    let plan = PackPlan { ordered };
    let custom = ServerPacks::new(vec![Box::new(Extra)]);
    let plain = build(&plan).unwrap().0;
    let with = build_ordered(&plan, &[], &custom).unwrap().0;
    let keys = |r: &ItemRegistry| r.ids().map(|id| r.get(id).key.clone()).collect::<Vec<_>>();
    let mut want = keys(&plain);
    want.push("probe:gem".into());
    assert_eq!(keys(&with), want);
}

/// 轻量版的差异要在服务端的完整玩法包上装得起来，改过的机器配方功率还得是整数。
#[test]
fn light_edition_builds_on_every_pack_and_keeps_whole_machine_power() {
    let mut ordered = mw_packs::builtin().manifests();
    let (full_items, full) = super::build(&mw_runtime::PackPlan {
        ordered: ordered.clone(),
    })
    .unwrap();
    ordered.extend(mw_packs::Edition::Light.manifest());
    let (items, recipes) = super::build(&mw_runtime::PackPlan { ordered }).unwrap();
    assert_eq!(items.len(), full_items.len(), "版本不增减物品");
    for r in recipes.all().iter().filter(|r| full.get(&r.id) != Some(r)) {
        if let mw_items::Kind::Process {
            time_ms, energy, ..
        } = r.kind
        {
            let whole = time_ms > 0 && u64::from(energy) * 1000 % u64::from(time_ms) == 0;
            assert!(whole, "配方 {} 功率不是整数", r.id);
        }
    }
}
