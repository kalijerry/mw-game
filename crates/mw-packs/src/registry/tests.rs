use super::*;
use mw_runtime::{resolve_packs, ENGINE_VERSION};

struct Named(&'static str);
impl PackContent for Named {
    fn append_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        let items = format!(
            r#"{{"items":[{{"key":"{}","name":"x","category":"material","max_stack":1,"color":1}}]}}"#,
            self.0
        );
        catalog.append(&items, r#"{"recipes":[]}"#)
    }
}

const fn manifest(id: &'static str) -> PackManifest {
    PackManifest {
        id,
        version: ENGINE_VERSION,
        engine_min: ENGINE_VERSION,
        deps: &[],
        conflicts: &[],
        namespaces: &[],
        domains: &[],
    }
}

static A: Named = Named("item_a");
static B: Named = Named("item_b");

fn registry() -> PackRegistry {
    PackRegistry::new(vec![
        PackEntry {
            manifest: manifest("a"),
            content: &A,
        },
        PackEntry {
            manifest: manifest("b"),
            content: &B,
        },
    ])
}

#[test]
fn only_planned_packs_contribute() {
    let reg = registry();
    let plan = resolve_packs(ENGINE_VERSION, &[manifest("b")]).unwrap();
    assert_eq!(reg.append_items(&plan, &mut Catalog::default()).unwrap(), 1);
    let empty = resolve_packs(ENGINE_VERSION, &[]).unwrap();
    assert_eq!(
        reg.append_items(&empty, &mut Catalog::default()).unwrap(),
        0
    );
    assert!(reg.actor_kinds(&empty).is_empty());
}

#[test]
fn manifests_and_lookup_follow_entries() {
    let reg = registry();
    assert_eq!(
        reg.manifests().iter().map(|m| m.id).collect::<Vec<_>>(),
        ["a", "b"]
    );
    assert!(reg.get("b").is_some() && reg.get("c").is_none());
}

struct LateItem;
impl PackContent for LateItem {
    fn append_late_items(
        &self,
        catalog: &mut Catalog,
        known: &ItemRegistry,
    ) -> Result<(), DataError> {
        assert!(known.id("item_a").is_some());
        catalog.append(
            r#"{"items":[{"key":"item_late","name":"l","category":"material","max_stack":1,"color":2}]}"#,
            r#"{"recipes":[]}"#,
        )
    }
}

static LATE: LateItem = LateItem;

#[test]
fn build_catalog_orders_base_late_and_tail_items() {
    let reg = PackRegistry::new(vec![
        PackEntry {
            manifest: manifest("a"),
            content: &A,
        },
        PackEntry {
            manifest: manifest("late"),
            content: &LATE,
        },
    ]);
    let plan = resolve_packs(ENGINE_VERSION, &[manifest("a"), manifest("late")]).unwrap();
    let (items, _) = reg
        .build_catalog(
            Some(&plan),
            &[],
            |c| {
                reg.append_items(&plan, c)?;
                Ok(())
            },
            |c| {
                c.append(
                    r#"{"items":[{"key":"item_tail","name":"t","category":"material","max_stack":1,"color":3}]}"#,
                    r#"{"recipes":[]}"#,
                )
            },
        )
        .unwrap();
    let keys: Vec<_> = items.ids().map(|id| items.get(id).key.as_str()).collect();
    assert_eq!(keys, ["item_a", "item_late", "item_tail"]);
}
