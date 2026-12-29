//! 工厂玩法包运行态：把工业、管线、储罐、多方块结构与热力站点收归可选包状态。

use crate::blueprints::structure_blueprints;
use crate::industry::Industry;
use crate::meter_log::MeterLog;
use crate::outage::OutageSite;
use crate::source::Source;
use crate::{residency, structure_shapes};
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_mod_endgame_site::{DrillSite, EndgameSite, ResolverSite, VaultSite};
use mw_mod_logistics::site::{Conduits, Tanks};
use mw_mod_machine::{ThermalSite, Workshop};
use mw_mod_plant::PlantFactory;
use mw_mod_powerplant::{Ids, PowerPlantSite};
use mw_mod_storage::{PumpedSite, RiverSite, StorageSite};
use mw_mod_structure::StructureSite;
use mw_save::{DirStore, StateStore};
use mw_world::{BlockId, BlockPos, Registry};

/// 完整工厂状态：单机与独立服务端共用，宿主只负责喂世界事件、推进时间与存取域。
pub struct FactoryState {
    /// 机器、电网与井口。
    pub industry: Industry,
    /// 吸物箱的拍期与名单。物品只由宿主的容器域保管。
    pub vacuum: crate::VacuumSite,
    /// 管线标签。
    pub conduits: Conduits,
    /// 打标设置落下后等着沿管网铺开的。
    pub(crate) pending_labels: Vec<(mw_world::BlockPos, u16, mw_logistics::tag_look::TagLook)>,
    /// 储罐。
    pub tanks: Tanks,
    /// 同频箱入口与各玩家的私人库存。
    pub(crate) frequencies: crate::frequency::Frequencies,
    /// 多方块结构。
    pub structures: StructureSite,
    /// 热力站点。
    pub thermal: ThermalSite,
    /// 大型多方块发电设备。
    pub powerplants: PowerPlantSite,
    /// 巨型工厂厂房。
    pub(crate) plant: PlantFactory,
    pub(crate) seaport: crate::seaport::Seaport,
    pub(crate) launch: crate::launch::Launch,
    pub(crate) highbay: crate::highbay::HighBay,
    pub(crate) park: mw_mod_utility::UtilitySite,
    pub(crate) gridline: crate::gridline::Gridline,
    pub(crate) rail: crate::railway::Rail,
    pub(crate) haul: crate::haul::Haul,
    pub(crate) contracts: crate::contract::Contracts,
    pub(crate) tether: crate::tether::Tether,
    /// 全厂统筹。
    pub(crate) works: crate::works::WorksSite,
    pub(crate) datacenters: crate::datacenter::DataCenters,
    pub(crate) beams: crate::beam::BeamLines,
    /// 反物质打靶点和磁阱。
    pub antimatter: mw_mod_antimatter::AntimatterSite,
    pub(crate) neural_racks: crate::bioprocess::NeuralRacks,
    /// 报警灯与蜂鸣器。
    pub alarms: crate::alarms::Alarms,
    /// 控制台的停工信号。
    pub(crate) console_alarm: crate::console_alarm::ConsoleAlarm,
    /// 厂房墙上的压差指示灯。
    pub(crate) gauges: crate::gauges::Gauges,
    /// 储能阵列。
    pub storage: StorageSite,
    /// 抽水蓄能站。
    pub pumped: PumpedSite,
    /// 河坝水电站。
    pub river: RiverSite,
    /// 终局设备（微粒收集器）。
    pub endgame: EndgameSite,
    /// 机房控制器位置。
    pub(crate) compute: crate::compute::ComputeRooms,
    /// 分层储能塔。
    pub vault_towers: VaultSite,
    /// 储能塔信号口。
    pub(crate) vault_signals: mw_mod_endgame_site::VaultSignals,
    /// 恒星熔炉。
    pub star_forges: mw_mod_endgame_site::StarForgeSite,
    /// 天体解析炉。
    pub resolvers: ResolverSite,
    /// 小型催化熔炉。
    pub catalyst_forges: mw_mod_endgame_site::CatalystSite,
    /// 批量钻机。
    pub drills: DrillSite,
    /// 跃迁门与终局勋章追踪。
    pub warp_gates: mw_mod_endgame_site::WarpGateSite,
    /// 引力压机。
    pub gravity: mw_mod_endgame_site::GravitySite,
    /// 重核热线。
    pub hot_line: mw_mod_decay::DecaySite,
    /// 分级压机和约束烧结炉。
    pub dense_works: mw_mod_dense::DenseSite,
    /// 量子机。
    pub quantum: mw_mod_quantum::QuantumSite,
    /// 压板线：排成线的压板机整批压。
    pub press_lines: mw_mod_machine::PressLineSite,
    /// 多级萃取线接了几级。
    pub extraction: mw_mod_machine::ExtractionSite,
    /// 不进厂房、要挨着柜子才开工的大机器。
    pub rigs: mw_mod_machine::RigSite,
    /// 激光光路：照到哪个工位、精度多少。
    pub(crate) optics: mw_mod_machine::OpticsSite,
    pub(crate) standoff: mw_mod_machine::StandoffSite,
    pub(crate) heat_links: mw_mod_machine::HeatLinkSite,
    /// 冷量网络：冷管、冷站和用冷的机器。
    pub cold: mw_mod_cold::ColdSite,
    /// 天线、控制台和远端终端。
    pub radio: mw_mod_machine::RadioSite,
    /// 通用工艺结构宿主与方块名查表（窗口缺错块清单用）。
    pub process: mw_mod_machine::ProcessSite,
    pub(crate) process_blocks: std::collections::BTreeMap<BlockId, String>,
    pub(crate) outage: OutageSite,
    pub(crate) meter_log: MeterLog,
    /// 站点宿主。
    pub sites: Option<crate::SiteHost>,
    pub(crate) camera_loads: crate::camera_power::CameraLoads,
    pub(crate) site_loads: crate::camera_power::CameraLoads,
    pub(crate) generation: crate::site_generation::Generation,
    pub(crate) circuit_ahead: i64,
    pub(crate) signal_sent: crate::site_signal::Ports,
    pub(crate) pending: Option<residency::Pending>,
    pub(crate) site_pages: mw_save::paged::PageLedger,
    pub(crate) recalled: Vec<(BlockPos, BlockId)>,
}

impl FactoryState {
    /// 用宿组装配好的物品与配方表建立工厂、管线、储罐、结构与热力站点。
    pub fn open(
        registry: &Registry,
        items: ItemRegistry,
        recipes: &RecipeRegistry,
        seed: i64,
        store: Option<&mut DirStore>,
    ) -> Result<(Self, u64), String> {
        match store {
            Some(store) => Self::open_from(registry, items, recipes, seed, Source::Dir(store)),
            None => Self::open_from(registry, items, recipes, seed, Source::Empty),
        }
    }

    /// 从任意存储开厂（网页预演用）。不恢复区块索引，宿主喂回工厂方块后调用 [`Self::align`]。
    pub fn open_restored(
        registry: &Registry,
        items: ItemRegistry,
        recipes: &RecipeRegistry,
        seed: i64,
        store: &mut dyn StateStore,
    ) -> Result<(Self, u64), String> {
        Self::open_from(registry, items, recipes, seed, Source::Plain(store))
    }

    fn open_from(
        registry: &Registry,
        items: ItemRegistry,
        recipes: &RecipeRegistry,
        seed: i64,
        mut source: Source<'_>,
    ) -> Result<(Self, u64), String> {
        let shop = Workshop::with_catalog(registry, items, recipes)?;
        let mut industry = Industry::from_workshop(shop).with_wells(seed);
        industry.register_uses(registry);
        industry.bind_blocks(registry);
        industry.bind_stations(registry);
        crate::current::register_charge_ports(&mut industry.shop.factory, registry);
        let mut conduits = Conduits::new(registry);
        let mut tanks = Tanks::new(registry);
        let mut frequencies = crate::frequency::Frequencies::new(registry);
        let mut pending = None;
        let mut site_pages = Default::default();
        if let Some(store) = source.state() {
            frequencies.load(store, industry.items())?;
            let problems = industry.load_state(store);
            let ok = problems.is_empty();
            for problem in problems {
                eprintln!("存档里的工业状态读不出：{problem}");
            }
            for problem in conduits.load_state(store) {
                eprintln!("存档里的管线标签读不出：{problem}");
            }
            for problem in tanks.load_state(store) {
                eprintln!("存档里的储罐读不出：{problem}");
            }
            if let Source::Dir(dir) = &source {
                pending =
                    residency::Pending::read(dir, &industry.shop.factory, ok, &mut site_pages)?;
            }
        }
        let now = industry.wells.as_ref().map_or(0, |w| w.now_ms());
        industry.shop.factory.plant.advance_to(now)?;
        let mut thermal = ThermalSite::install(&mut industry.shop.factory, registry);
        thermal.bind_items(industry.items());
        let (process, process_blocks) =
            crate::blueprints::open_process(&mut industry.shop, registry);
        let blueprints = structure_blueprints(registry);
        let blueprints: Vec<&str> = blueprints.iter().map(String::as_str).collect();
        let mut structures = StructureSite::new(registry, &blueprints)?;
        structures.add_giants(registry);
        let recalled = match &source {
            Source::Dir(dir) => structure_shapes::recall(&mut structures, dir),
            _ => Vec::new(),
        };
        let ids = Ids::resolve(
            |k| industry.items().id(k).map(|i| i.0),
            |k| industry.shop.fluid_id(k),
        );
        let powerplants = PowerPlantSite::install(&mut industry.shop.factory, registry, ids);
        let pumped = PumpedSite::install(&mut industry.shop.factory, registry);
        let river = RiverSite::install(&mut industry.shop.factory, registry);
        industry.river_gauges = river.gauges();
        let endgame = EndgameSite::install(&mut industry.shop.factory, registry);
        let catalog = crate::plants::catalog(registry, &industry);
        let plant = PlantFactory::install(&mut industry.shop.factory, catalog);
        let resolvers = crate::endgame_state::install_resolvers(&mut industry, registry);
        let catalyst_forges =
            crate::endgame_state::install_catalyst_forges(&mut industry, registry);
        let launch = crate::launch::Launch::new(registry, industry.items());
        let rail = crate::railway::Rail::new(registry, &industry);
        let extraction = mw_mod_machine::ExtractionSite::new(registry, industry.items(), |key| {
            industry.shop.fluid_id(key)
        })?;
        let tether = crate::tether::Tether::new(registry, industry.items());
        let drills = crate::endgame_drills::install_drills(&mut industry, registry);
        let star_forges = crate::endgame_state::install_star_forges(&mut industry, registry);
        let gravity = crate::endgame_gravity::install(&mut industry, registry);
        let hot_line = crate::endgame_hot_line::install(&mut industry, registry);
        let quantum = crate::endgame_quantum::install(&mut industry, registry);
        let dense_works = crate::endgame_dense_works::install(&mut industry, registry);
        let warp_gates = crate::endgame_victory::install_warp_gates(&mut industry, registry);
        Ok((
            Self {
                industry,
                vacuum: crate::VacuumSite::new(registry),
                conduits,
                pending_labels: Vec::new(),
                tanks,
                frequencies,
                structures,
                thermal,
                powerplants,
                plant,
                seaport: crate::seaport::Seaport::new(registry),
                highbay: crate::highbay::HighBay::new(registry),
                gridline: crate::gridline::Gridline::new(registry),
                rail,
                haul: crate::haul::Haul::new(registry),
                contracts: crate::contract::Contracts::new(registry)?,
                park: mw_mod_utility::UtilitySite::new(registry),
                tether,
                works: crate::works::WorksSite::new(registry),
                launch,
                datacenters: crate::datacenter::DataCenters::new(registry),
                beams: crate::beam::BeamLines::new(registry),
                antimatter: crate::antimatter::site(registry),
                neural_racks: crate::bioprocess::NeuralRacks::new(registry),
                alarms: crate::alarms::Alarms::new(registry),
                console_alarm: crate::console_alarm::ConsoleAlarm::new(registry),
                gauges: crate::gauges::Gauges::new(registry),
                storage: StorageSite::new(registry),
                pumped,
                river,
                endgame,
                compute: crate::compute::ComputeRooms::new(registry),
                vault_towers: VaultSite::new(registry),
                vault_signals: mw_mod_endgame_site::VaultSignals::new(registry),
                resolvers,
                catalyst_forges,
                drills,
                warp_gates,
                gravity,
                hot_line,
                dense_works,
                quantum,
                press_lines: mw_mod_machine::PressLineSite::new(registry),
                process,
                process_blocks,
                extraction,
                rigs: crate::rigs::site(registry),
                cold: mw_mod_cold::ColdSite::new(registry),
                radio: mw_mod_machine::RadioSite::new(registry),
                star_forges,
                optics: mw_mod_machine::OpticsSite::new(registry),
                standoff: mw_mod_machine::StandoffSite::new(registry),
                heat_links: mw_mod_machine::HeatLinkSite::new(registry),
                outage: OutageSite::new(registry),
                meter_log: MeterLog::default(),
                sites: None,
                camera_loads: Default::default(),
                site_loads: crate::camera_power::CameraLoads::skipping(crate::site_power::SEQ_BASE),
                generation: Default::default(),
                circuit_ahead: 0,
                signal_sent: Default::default(),
                pending,
                site_pages,
                recalled,
            },
            now,
        ))
    }
}
