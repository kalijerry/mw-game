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
    PackRegistry::new(entries)
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "farm")]
    #[test]
    fn farm_is_registered_under_the_persisted_manifest_id() {
        assert!(super::builtin().get("farm").is_some());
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
