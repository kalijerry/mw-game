//! 内置玩法包清单：唯一的登记处。新增包在此加一行，宿主不再各抄一份。

use crate::registry::PackRegistry;

/// 编译期已启用的内置玩法包，顺序固定、只在末尾追加。
pub fn builtin() -> PackRegistry {
    #[allow(unused_mut)]
    let mut entries = Vec::new();
    // 工厂线与库网先于农耕：旧版物品与方块编号依赖“机器、库网在前，农耕、畜牧、战斗在后”。
    #[cfg(feature = "factory")]
    entries.extend([
        crate::registry::PackEntry {
            manifest: mw_mod_machine::MANIFEST,
            content: &crate::factory::Machine,
        },
        crate::registry::PackEntry {
            manifest: mw_mod_logistics::MANIFEST,
            content: &crate::factory::Logistics,
        },
        crate::registry::PackEntry {
            manifest: mw_mod_structure::MANIFEST,
            content: &crate::factory::Structure,
        },
        crate::registry::PackEntry {
            manifest: mw_mod_power::MANIFEST,
            content: &crate::factory::Power,
        },
        crate::registry::PackEntry {
            manifest: mw_mod_fluidfield::MANIFEST,
            content: &crate::factory::FluidField,
        },
    ]);
    #[cfg(feature = "vault")]
    entries.push(crate::registry::PackEntry {
        manifest: mw_mod_vault::MANIFEST,
        content: &crate::vault::Vault,
    });
    #[cfg(feature = "farm")]
    entries.push(crate::registry::PackEntry {
        manifest: mw_pack_host::FARM_MANIFEST,
        content: &crate::farm::Farm,
    });
    #[cfg(feature = "husbandry")]
    entries.push(crate::registry::PackEntry {
        manifest: mw_pack_host::HUSBANDRY_MANIFEST,
        content: &crate::husbandry::Husbandry,
    });
    #[cfg(feature = "combat")]
    entries.push(crate::registry::PackEntry {
        manifest: mw_pack_host::COMBAT_MANIFEST,
        content: &crate::combat::Combat,
    });
    PackRegistry::new(entries)
}

#[cfg(test)]
mod tests {
    #[cfg(all(feature = "farm", feature = "husbandry", feature = "combat"))]
    const FACTORY_LINE: [&str; 6] = [
        "machine",
        "logistics",
        "structure",
        "power",
        "fluidfield",
        "vault",
    ];

    #[cfg(feature = "farm")]
    #[test]
    fn farm_is_registered_under_the_persisted_manifest_id() {
        assert!(super::builtin().get("farm").is_some());
    }

    #[cfg(all(feature = "farm", feature = "husbandry", feature = "combat"))]
    #[test]
    fn order_matches_the_persisted_append_order() {
        let ids: Vec<_> = super::builtin().manifests().iter().map(|m| m.id).collect();
        // 工厂线与库网（若编译进来）在前，玩法包按农耕、畜牧、战斗追加在后。
        let packs: Vec<_> = ids
            .iter()
            .copied()
            .filter(|id| !FACTORY_LINE.contains(id))
            .collect();
        assert_eq!(packs, ["farm", "husbandry", "combat"]);
        assert!(ids.iter().position(|id| *id == "farm") > ids.iter().position(|id| *id == "vault"));
    }

    #[cfg(all(feature = "husbandry", feature = "combat"))]
    #[test]
    fn actor_kinds_keep_the_persisted_registration_order() {
        let reg = super::builtin();
        let plan = mw_runtime::resolve_packs(mw_runtime::ENGINE_VERSION, &reg.manifests()).unwrap();
        let kinds: Vec<_> = reg.actor_kinds(&plan).iter().map(|k| k.kind).collect();
        assert_eq!(
            kinds,
            [
                "base:animal_dairy",
                "base:animal_fowl",
                "base:mob_wanderer",
                "base:mob_wanderer_ranged"
            ]
        );
        let none = mw_runtime::resolve_packs(mw_runtime::ENGINE_VERSION, &[]).unwrap();
        assert!(reg.actor_kinds(&none).is_empty());
    }

    #[test]
    fn registered_ids_are_unique() {
        let ids: Vec<_> = super::builtin().manifests().iter().map(|m| m.id).collect();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(ids.len(), sorted.len());
    }
}
