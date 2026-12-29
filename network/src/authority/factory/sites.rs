//! 站点宿主的装配与天气通知。
use super::FactoryHost;
use mw_coord::Coord;
use mw_factory_host::{FactoryState, SiteBinding};
use mw_world::{PrecipitationAt, Registry};

/// 装配站点型玩法模块，与单机同一份汇总；装不上只记日志。
pub(super) fn install(state: &mut FactoryState, registry: &Registry) {
    // 箱子内容每步中途刷新，控制器要等刷新之后再执行。
    state.defer_controllers();
    let packs = mw_packs::pack_sites();
    let bindings: Vec<SiteBinding> = packs
        .sites
        .iter()
        .map(|s| SiteBinding {
            block: s.block,
            target: s.target,
            place_args: s.place_args,
        })
        .collect();
    if let Err(e) = state.install_sites(&packs.modules, &bindings, registry) {
        eprintln!("mw-network: 站点宿主未装配：{e}");
    }
    if let Some(sites) = &mut state.sites {
        sites.set_world_sites(packs.world_sites);
        sites.watch_crafts::<mw_packs::EssenceNetView>(mw_packs::ESSENCE_NET_ID);
        sites.watch_stock::<mw_packs::net_lab::Lab>(mw_packs::net_lab::ID);
        sites.set_resolver(super::domain::site_button);
        sites.watch_stock::<mw_packs::PuzzleView>(mw_packs::PUZZLE_ID);
        {
            use mw_packs::expedition as exp;
            sites.watch_stock::<exp::DepotView>(exp::DEPOT_ID);
            sites.watch_stock::<exp::PumpView>(exp::PUMP_ID);
            sites.watch_stock::<exp::LockerView>(exp::LOCKER_ID);
        }
        sites.watch_world::<mw_packs::FarmDeviceView>(
            mw_packs::FARM_DEVICES_ID,
            &mw_packs::DEVICE_PROBES,
            registry,
        );
        sites.watch_stock::<mw_packs::KitchenView>(mw_packs::KITCHEN_SITES_ID);
        sites.watch_stock::<mw_packs::ApiaryView>(mw_packs::APIARY_SITES_ID);
        sites.watch_power::<mw_packs::ApiaryView>(mw_packs::APIARY_SITES_ID);
        sites.watch_specimens::<mw_packs::ApiaryView>(mw_packs::APIARY_SITES_ID);
        sites.watch_world::<mw_packs::ApiaryView>(
            mw_packs::APIARY_SITES_ID,
            &mw_packs::APIARY_PROBES,
            registry,
        );
        sites.watch_climate::<mw_packs::ApiaryView>(mw_packs::APIARY_SITES_ID);
        sites.watch_fluid::<mw_packs::ApiaryView>(mw_packs::APIARY_SITES_ID);
        sites.watch_specimens::<mw_packs::CultureView>(mw_packs::LAB_ID);
        sites.watch_port_stock::<mw_packs::FarmDeviceView>(mw_packs::FARM_DEVICES_ID);
        sites.watch_stock::<mw_packs::FarmManagerView>(mw_packs::FARM_MANAGER_ID);
        sites.watch_stock::<mw_packs::GreenhouseView>(mw_packs::GREENHOUSE_STATION_ID);
        sites.watch_fluid::<mw_packs::GreenhouseView>(mw_packs::GREENHOUSE_STATION_ID);
        sites.watch_stock::<mw_packs::CultureView>(mw_packs::LAB_ID);
        sites.watch_power::<mw_packs::CultureView>(mw_packs::LAB_ID);
        sites.watch_world::<mw_packs::CultureView>(
            mw_packs::LAB_ID,
            &mw_packs::LAB_PARTS,
            registry,
        );
        sites.watch_stock::<mw_packs::GeneratorView>(mw_packs::GENERATOR_ID);
        sites.watch_generation::<mw_packs::GeneratorView>(mw_packs::GENERATOR_ID);
        sites.watch_needs::<mw_packs::GeneratorView>(mw_packs::GENERATOR_ID);
        sites.watch_fed_by_chest::<mw_packs::GeneratorView>(mw_packs::GENERATOR_ID);
        sites.watch_beams::<mw_packs::BeamView>(mw_packs::BEAM_ID);
        sites.watch_signals::<mw_packs::BeamView>(mw_packs::BEAM_ID);
        sites.watch_stock::<mw_packs::BeamView>(mw_packs::BEAM_ID);
        sites.watch_generation::<mw_packs::LatticeView>(mw_packs::LATTICE_ID);
        sites.watch_power::<mw_packs::PlanterView>(mw_packs::PLANTER_ID);
        sites.watch_stock::<mw_packs::Garden>(mw_packs::GARDEN_ID);
        sites.watch_stock::<mw_packs::PlanterView>(mw_packs::PLANTER_ID);
        sites.watch_fed_by_chest::<mw_packs::PlanterView>(mw_packs::PLANTER_ID);
        sites.watch_stock::<mw_packs::BrewView>(mw_packs::BREW_ID);
        sites.watch_stock::<mw_packs::DistillView>(mw_packs::DISTILL_ID);
        sites.watch_power::<mw_packs::DistillView>(mw_packs::DISTILL_ID);
        sites.watch_fluid::<mw_packs::DistillView>(mw_packs::DISTILL_ID);
        sites.watch_stock::<mw_packs::FurnaceView>(mw_packs::FURNACE_ID);
        sites.watch_power::<mw_packs::FurnaceView>(mw_packs::FURNACE_ID);
        sites.watch_supplies::<mw_packs::FurnaceView>(mw_packs::FURNACE_ID);
        sites.watch_stock::<mw_packs::TableView>(mw_packs::TABLE_ID);
        sites.watch_needs::<mw_packs::TableView>(mw_packs::TABLE_ID);
        sites.watch_handled::<mw_packs::TableView>(mw_packs::TABLE_ID);
        sites.watch_needs::<mw_packs::ChargerView>(mw_packs::CHARGER_ID);
        sites.watch_needs::<mw_packs::AugmentPodView>(mw_packs::AUGMENT_ID);
        sites.watch_stock::<mw_packs::ReactorView>(mw_packs::REACTOR_ID);
        sites.watch_pulses::<mw_packs::AltarView>(mw_packs::ALTAR_ID);
        sites.watch_haste::<mw_packs::AltarView>();
        sites.watch_supplies::<mw_packs::ReactorView>(mw_packs::REACTOR_ID);
        sites.watch_stock::<mw_packs::CoreView>(mw_packs::CORE_ID);
        sites.watch_needs::<mw_packs::CoreView>(mw_packs::CORE_ID);
        sites.watch_stock::<mw_packs::SewingView>(mw_packs::SEWING_ID);
        sites.watch_stock::<mw_packs::DyeView>(mw_packs::DYE_ID);
        sites.watch_stock::<mw_packs::EnrichView>(mw_packs::ENRICH_ID);
        sites.watch_needs::<mw_packs::EnrichView>(mw_packs::ENRICH_ID);
        sites.watch_hands::<mw_packs::ArmView>(mw_packs::ARM_ID);
        sites.watch_beside_chest::<mw_packs::ArmView>(mw_packs::ARM_ID);
        sites.watch_power::<mw_packs::ArmView>(mw_packs::ARM_ID);
        sites.watch_stock::<mw_packs::AltarView>(mw_packs::ALTAR_ID);
        sites.watch_rain::<mw_packs::FarmDeviceView>(mw_packs::FARM_DEVICES_ID);
        sites.watch_world::<mw_packs::FarmManagerView>(
            mw_packs::FARM_MANAGER_ID,
            &[mw_packs::FRAME_BLOCK],
            registry,
        );
    }
}

impl FactoryHost {
    /// 要下发的大型设备景象，和各自归属的格子。
    pub(in crate::authority) fn spectacles(
        &self,
    ) -> Vec<(mw_world::BlockPos, mw_world::spectacle::Spectacle)> {
        self.state.spectacles(&self.mirror)
    }

    /// 给管道格定流向；`from`、`toward` 不是相邻的管道格时返回假。
    pub(in crate::authority) fn set_arrow(
        &mut self,
        from: mw_world::BlockPos,
        toward: mw_world::BlockPos,
    ) -> bool {
        self.state.conduits.set_arrow(&self.mirror, from, toward)
    }

    /// 往 `at` 处的独立储罐灌液，返回灌进的毫升；方块不是储罐时返回 `None`。
    pub(in crate::authority) fn pour_tank(
        &mut self,
        at: mw_world::BlockPos,
        fluid: &str,
        ml: u32,
    ) -> Option<Option<u32>> {
        let tank = self.state.tanks.tank_at(&self.mirror, at)?;
        let id = self.state.industry.shop.fluid_id(fluid);
        Some(id.and_then(|id| tank.write().ok()?.fill(id, ml).ok()))
    }

    /// `at` 处独立储罐里有多少毫升 `fluid`；方块不是储罐时返回 `None`。
    pub(in crate::authority) fn tank_holds(
        &mut self,
        at: mw_world::BlockPos,
        fluid: &str,
    ) -> Option<u32> {
        let tank = self.state.tanks.tank_at(&self.mirror, at)?;
        let id = self.state.industry.shop.fluid_id(fluid);
        let held = tank.read().ok()?.contents();
        Some(held.filter(|h| Some(h.0) == id).map_or(0, |h| h.1))
    }

    /// `at` 处控制器外面配套厂房的逐格图；那里不是控制器、或设备没有配套厂房时返回 `None`。
    pub(in crate::authority) fn structure_hall(
        &self,
        at: [Coord; 3],
        blocks: &dyn mw_world::BlockRegistry,
    ) -> Option<Vec<(mw_world::BlockPos, mw_world::BlockId)>> {
        let at = mw_world::BlockPos::new(at[0], at[1], at[2]);
        self.state.structures.hall_cells(at, blocks)
    }

    /// 报告当前天气：集雨桶和光伏按所在地区算。
    pub(in crate::authority) fn report_weather(&mut self, raining: bool, at: PrecipitationAt) {
        self.state.report_weather(raining, at);
    }

    /// 报告牲口所在的格子：畜力转盘按它决定转不转。
    pub(in crate::authority) fn report_animals(&mut self, animals: &[mw_world::BlockPos]) {
        self.state.report_animals(animals);
    }

    /// 报告各地气候：蜂箱的突变条件按所在地区算。
    pub(in crate::authority) fn report_climate(
        &mut self,
        at: std::sync::Arc<dyn Fn(mw_world::BlockPos) -> (u8, u8) + Send + Sync>,
    ) {
        self.state.report_climate(at);
    }
}

impl FactoryHost {
    /// 漏斗只预留一件放得下的成品；与窗口手取共用库存核对和日志格式。
    pub(in crate::authority) fn stage_output(
        &self,
        pos: [Coord; 3],
        items: &mw_items::ItemRegistry,
        stage: &mut mw_mod_factory::FactoryStage,
        fits: &dyn Fn(mw_items::ItemStack) -> bool,
    ) -> Option<mw_items::ItemStack> {
        use mw_mod_factory::{apply_in, FactoryOp, Kind, Plan};
        let at = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
        let tray = self.state.port_tray(&self.mirror, at);
        for (item, _) in tray {
            let Some(id) = items.id(&item) else { continue };
            let one = mw_items::ItemStack::new(id, 1);
            if fits(one) {
                let op = FactoryOp {
                    kind: Kind::Take,
                    pos,
                    item,
                    n: 1,
                };
                if apply_in(&self.view(), stage, &Plan { op }).is_ok() {
                    return Some(one);
                }
            }
        }
        None
    }
}
