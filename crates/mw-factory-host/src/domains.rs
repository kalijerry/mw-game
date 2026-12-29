//! 工厂状态在存档里的域名与读回。

use mw_save::StateStore;

/// 工厂热力站点在存档里的域名。
pub const THERMAL: &str = "workshop_thermal";
/// 冶炼炉的物料状态域；旧存档没有它，按没有在制货物读入。
pub const SMELTER_IO: &str = "workshop_smelter_io";
/// 通用工艺结构宿主的运行状态域。
pub const PROCESS_SITES: &str = "workshop_process_sites";
/// 大型发电设备（焚烧炉等）的状态域；旧存档没有它，按没有设备读入。
pub const POWERPLANTS: &str = "workshop_powerplants";

/// 巨型工厂厂房域。
pub const PLANT_HALLS: &str = "workshop_plant_halls";
/// 港口的调度台、岸桥和航线域。
pub const SEAPORT: &str = "workshop_seaport";
/// 发射场：发射台、配套和天上的飞行。
pub const LAUNCH: &str = "workshop_launch";
/// 园区管廊：管子、站和用能账。
pub const UTILITY: &str = "workshop_utility";
/// 工程合同：合同进度、台子和待建方块。
pub const CONTRACT: &str = "workshop_contract";
/// 立体仓库。
pub const HIGHBAY: &str = "workshop_highbay";
/// 架空线路。
pub const GRIDLINE: &str = "workshop_gridline";
/// 铁路：轨道、车站、装卸设备和列车。
pub const RAIL: &str = "workshop_rail";
/// 大件运输。
pub const HAUL: &str = "workshop_haul";
/// 缆绳锚点和放缆进度。
pub const TETHER: &str = "workshop_tether";
/// 统筹台、厂务口、打包器和拆包器。
pub const WORKS: &str = "workshop_works";
/// 机房算力出口。
pub const DATACENTER: &str = "workshop_datacenter";
/// 束线。
pub const BEAM: &str = "workshop_beam";
/// 打靶点和磁阱。
pub const ANTIMATTER: &str = "workshop_antimatter";
/// 神经机架算力出口。
pub const BIOPROCESS: &str = "workshop_bioprocess";
/// 储能阵列的存量域；旧存档没有它，按没有阵列读入。
pub const STORAGE: &str = "workshop_storage";

/// 终局设备（微粒收集器）的状态域；旧存档没有它，按没有设备读入。
pub const ENDGAME_SITE: &str = "workshop_endgame_site";

/// 分层储能塔的存量域；旧存档没有它，按没有塔读入。
pub const VAULT_TOWER: &str = "workshop_vault_tower";

/// 天体解析炉的状态域；旧存档没有它，按没有炉读入。
pub const RESOLVER: &str = "workshop_resolver";

/// 批量钻机的状态域；旧存档没有它，按没有钻机读入。
pub const BULK_DRILL: &str = "workshop_bulk_drill";
/// 恒星熔炉的状态域；旧存档没有它，按没有炉读入。
pub const STAR_FORGE: &str = "workshop_star_forge";
pub const CATALYST_FORGE: &str = "workshop_catalyst_forge";
/// 跃迁门与终局勋章状态域；旧存档没有它，按未装配/未通关读入。
pub const WARP_GATE: &str = "workshop_warp_gate";
/// 引力压机的状态域；旧存档没有它，按没有压机读入。
pub const GRAVITY_PRESS: &str = "workshop_gravity_press";
/// 重核热线的状态域；旧存档没有它，按没有设备读入。
pub const HOT_LINE: &str = "workshop_hot_line";
/// 分级压机和约束烧结炉的状态域；旧存档没有它，按没有设备读入。
pub const DENSE_WORKS: &str = "workshop_dense_works";
/// 量子机的状态域；旧存档没有它，按没有设备读入。
pub const QUANTUM: &str = "workshop_quantum";
/// 压板线的状态域；旧存档没有它，按没有线读入。
pub const PRESS_LINE: &str = "workshop_press_line";
/// 多级萃取线的状态域；旧存档没有它，按没有读入。
pub const EXTRACTION: &str = "workshop_extraction";

/// 不进厂房的组件机器的状态域；旧存档没有它，按没有读入。
pub const RIGS: &str = "workshop_rigs";

/// 激光光路的状态域；旧存档没有它，按没有读入。
pub const OPTICS: &str = "workshop_optics";

/// 冷量网络的状态域；旧存档没有它，按没有读入。
pub const COLD: &str = "workshop_cold";

/// 无线链路的状态域；旧存档没有它，按没有天线读入。
pub const RADIO: &str = "workshop_radio";
/// 库存传感器和阈值开关的读数与档位。
pub const STOCK: &str = "workshop_stock";
/// 过程调节器的旋钮位置。
pub const REGULATORS: &str = "workshop_regulators";
/// 停着车的控制室面板。
pub const CONTROL_ROOM: &str = "workshop_control_room";

/// 读回一个状态域；读不出或内容无效时报告并跳过，其余域照常。
pub(crate) fn load_domain(
    store: &mut dyn StateStore,
    key: &str,
    what: &str,
    load: impl FnOnce(&[u8]) -> Result<(), String>,
) {
    match store.read_state(key) {
        Ok(Some(bytes)) => {
            if let Err(e) = load(&bytes) {
                eprintln!("存档里的{what}读不出，已跳过：{e}");
            }
        }
        Ok(None) => {}
        Err(e) => eprintln!("存档里的{what}读取失败，已跳过：{e}"),
    }
}
