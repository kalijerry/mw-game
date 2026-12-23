//! 花魔力网络的站点绑定：小型发生器与光束中继。

use crate::PackSite;
use mw_runtime::sites::world_link::{collect, CollectRequests};
use mw_runtime::ModuleSet;

pub(crate) fn add(
    modules: &mut ModuleSet,
    sites: &mut Vec<PackSite>,
    world_sites: &mut Vec<(&'static str, CollectRequests)>,
) {
    modules.add(mw_mod_magic::FlowerGeneratorModule);
    for (block, kind) in mw_mod_magic::GENERATOR_BLOCKS {
        sites.push(PackSite {
            block,
            target: mw_mod_magic::GENERATOR_ID,
            place_args: kind,
        });
    }
    modules.add(mw_mod_magic::BeamModule);
    for (block, kind) in mw_mod_magic::BEAM_BLOCKS {
        sites.push(PackSite {
            block,
            target: mw_mod_magic::BEAM_ID,
            place_args: kind,
        });
    }
    // 温差桩要看邻格，中继要沿光路看。
    world_sites.push((
        mw_mod_magic::GENERATOR_ID,
        collect::<mw_mod_magic::GeneratorView>,
    ));
    world_sites.push((mw_mod_magic::BEAM_ID, collect::<mw_mod_magic::BeamView>));
}
