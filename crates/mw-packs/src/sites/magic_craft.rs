//! 手艺类魔法站点的方块绑定：充谐台、缝纫台、富集台。

use super::PackSite;
use mw_runtime::ModuleSet;

pub(super) fn register(modules: &mut ModuleSet, sites: &mut Vec<PackSite>) {
    modules.add(mw_mod_magic::ChargerModule);
    modules.add(mw_mod_magic::SewingModule);
    modules.add(mw_mod_magic::EnrichModule);
    for (block, target) in [
        (mw_mod_magic::CHARGER_BLOCK, mw_mod_magic::CHARGER_ID),
        (mw_mod_magic::SEWING_BLOCK, mw_mod_magic::SEWING_ID),
        (mw_mod_magic::ENRICH_BLOCK, mw_mod_magic::ENRICH_ID),
    ] {
        sites.push(PackSite {
            block,
            target,
            place_args: "",
        });
    }
}
