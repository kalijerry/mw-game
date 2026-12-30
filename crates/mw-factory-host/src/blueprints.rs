//! 宿主要跟踪的多方块蓝图清单。

use mw_mod_endgame_site::{CatalystSite, ResolverSite, VaultSite};
use mw_mod_powerplant::PowerPlantSite;
use mw_mod_storage::StorageSite;
use mw_mod_structure::kiln_blueprint_json;
use mw_world::Registry;

/// 宿主要跟踪的全部多方块蓝图：窑体、冶炼、大型发电设备与阵列存储，方块表缺方块的不装。
///
/// 服务端、单机与联机客户端（只用它认出成形结构来画整体模型）共用这一份。
pub fn structure_blueprints(registry: &Registry) -> Vec<String> {
    let mut out = vec![kiln_blueprint_json()];
    // 冶炼结构蓝图（暂定布局）：方块表缺少它用到的方块时不装，旧宿主照常运行。
    out.extend(mw_mod_structure::smelter_blueprint(registry));
    // 工艺结构宿主契约的最小样例蓝图（#6051）。
    out.extend(mw_mod_structure::process_sample_blueprint(registry));
    out.extend(mw_mod_structure::forming_blueprints(registry));
    out.extend(mw_mod_structure::particle_array_blueprint(registry));
    out.extend(mw_mod_structure::deposit_extractor_blueprint::blueprint(
        registry,
    ));
    out.extend(
        mw_mod_structure::FRACTIONATION_TOWERS
            .into_iter()
            .filter_map(|tower| tower.blueprint(registry)),
    );
    out.extend(mw_mod_structure::compartment_tank_blueprint(registry));
    out.extend(mw_mod_structure::segmented_assembly_blueprints(registry));
    out.extend(mw_mod_structure::chem_reactor_blueprints(registry));
    // 大型发电设备蓝图（暂定布局）：同样只装方块表里齐全的。
    out.extend(PowerPlantSite::blueprints(registry));
    out.extend(StorageSite::blueprint(registry));
    out.extend(VaultSite::blueprint(registry));
    out.extend(ResolverSite::blueprints(registry));
    out.extend(CatalystSite::blueprints(registry));
    out
}

/// 该方块名是否属于通用工艺结构宿主（`ProcessSite`）登记的控制器。
pub fn is_process_controller(block_name: &str) -> bool {
    mw_mod_machine::PROCESS_SPECS
        .iter()
        .any(|s| s.controller_block == block_name)
}

pub(crate) fn open_process(
    shop: &mut mw_mod_machine::Workshop,
    registry: &Registry,
) -> (
    mw_mod_machine::ProcessSite,
    std::collections::BTreeMap<mw_world::BlockId, String>,
) {
    let site = mw_mod_machine::ProcessSite::install(shop, registry, mw_mod_machine::PROCESS_SPECS);
    let names = crate::machine_window::block_names(registry);
    (site, names)
}
