//! 厂房和港口给联机玩家看的：终端、设备和调度台的页面，搬运车和货船的位置。页面描述与单机同一份。

use super::FactoryHost;
use mw_coord::Coord;
use mw_factory_host::{
    CartMark, FactoryState, MachineWindow, RocketMark, ShipMark, TetherMark, TrainMark,
};
use mw_packs::SitePage;
use mw_world::{BlockAccess, BlockPos};

impl FactoryHost {
    /// 从 `at` 旁边的磁阱给回本土的货舱取一份推进剂；不够返回 `false`。
    pub(in crate::authority) fn take_freight_propellant(&mut self, at: BlockPos) -> bool {
        self.state.take_freight_propellant(at)
    }

    /// `at` 处厂房终端、厂内设备或港口调度台的页面，单独放着的设备说该放到哪；都不是为 `None`。
    pub(super) fn plant_page(&self, at: BlockPos) -> Option<SitePage> {
        let state = &self.state;
        if let Some(view) = state.industry.control_room_view(at) {
            let loops: Vec<_> = view.loops.iter().map(control_loop).collect();
            return Some(mw_packs::control_room_page(view.stopped, &loops));
        }
        if let Some(view) = state.plant_view(at) {
            let short = state.plant_short(&view);
            let neck = state.plant_neck_res(&view);
            let mut page = mw_packs::plant_page(&view, short, neck, &state.plant_prints(at));
            if let Some(bench) = state.process_bench(at) {
                mw_packs::add_bench(&mut page, &bench);
            }
            return Some(page);
        }
        if let Some(view) = state.park_view(at) {
            return Some(mw_packs::park_page(&view));
        }
        if let Some(view) = state.contract_view(at) {
            let rides = state.contract_ride(at).is_some();
            let page = self.with_slots(at, mw_packs::contract_page(&view));
            return Some(mw_packs::with_ride(page, rides));
        }
        if let Some(view) = state.contract_site_view(at) {
            let rides = state.contract_ride(at).is_some();
            let page = self.with_slots(at, mw_packs::contract_site_page(&view));
            return Some(mw_packs::with_ride(page, rides));
        }
        if let Some(view) = state.bay_view(at) {
            return Some(mw_packs::bay_page(&view, |id| state.item_key(id)));
        }
        if let Some(view) = state.tether_view(at) {
            // 下行运回的成品和退回的货舱在出货格里，页面上要能取走；多投的料也能拿回来。
            let window = state.machine_window(at, self.rev);
            let (inputs, outputs) = window.map(|w| (w.inputs, w.outputs)).unwrap_or_default();
            let mut page = mw_packs::tether_page(&view, &inputs);
            page.add_stock(&outputs);
            page.add_held(&inputs);
            return Some(page);
        }
        if let Some(view) = state.antimatter_trap(at) {
            return Some(mw_packs::antimatter_page(&view));
        }
        if let Some(view) = state.antimatter_dock(at) {
            return Some(mw_packs::antimatter_dock_page(&view));
        }
        if let Some(all) = state.beam_view(at) {
            return Some(mw_packs::beam_page(&all));
        }
        if let Some(tally) = state.switch_view(at) {
            return Some(mw_packs::compute_page(&tally));
        }
        if let Some(view) = state.dock_view(at) {
            return Some(mw_packs::dock_page(at, &view, |id| state.item_key(id)));
        }
        if let Some(view) = state.rail_view(at) {
            return Some(mw_packs::rail_page(&view));
        }
        if let Some(view) = state.haul_view(at) {
            return Some(mw_packs::haul_page(&view));
        }
        if state.is_launch_part(at) {
            let rocket = |kind| FactoryState::rocket_key(kind).map(str::to_owned);
            let view = state.launch_view(at);
            return Some(mw_packs::launch_page(view.as_ref(), rocket, |id| {
                state.item_key(id)
            }));
        }
        let block = self.mirror.block(at);
        let name = block.and_then(|id| self.origin.block_name(id));
        if let Some(hosts) = name.and_then(|n| state.lone_piece(at, n)) {
            return Some(mw_packs::lone_page(&hosts));
        }
        let view = state.plant_piece(at)?;
        Some(mw_packs::piece_page(&view, |res| state.res_key(res)))
    }

    /// 台子没有机器窗口：出货格的取出和进货格里剩料的取回列在它自己的页面上。
    fn with_slots(&self, at: BlockPos, mut page: SitePage) -> SitePage {
        if let Some(window) = self.state.machine_window(at, self.rev) {
            page.add_stock(&window.outputs);
            page.add_held(&window.inputs);
        }
        page
    }

    pub(in crate::authority) fn take_park_milestones(&mut self) -> Vec<&'static str> {
        self.state.take_park_milestones()
    }

    /// 合同验收后还没长出来的方块。
    pub(in crate::authority) fn contract_builds(
        &self,
    ) -> impl Iterator<Item = (BlockPos, &str)> + '_ {
        self.state.contract_builds()
    }

    pub(in crate::authority) fn contract_built(&mut self, cells: &[BlockPos]) {
        self.state.contract_built(cells);
    }

    pub(in crate::authority) fn take_contract_milestones(&mut self) -> Vec<String> {
        self.state.take_contract_milestones()
    }

    /// `at` 处终局设备的页面。
    pub(super) fn endgame_page(&self, at: BlockPos) -> Option<SitePage> {
        let hot = self.state.hot_line_view(at);
        let hot = hot.map(|view| mw_packs::hot_line_page(&view));
        let quantum = || Some(mw_packs::quantum_page(&self.state.quantum_view(at)?));
        let dense = || {
            Some(mw_packs::dense_works_page(
                &self.state.dense_works.reading(at)?,
            ))
        };
        let endgame = || Some(mw_packs::endgame_page(&self.state.endgame_view(at)?));
        hot.or_else(quantum).or_else(dense).or_else(endgame)
    }

    /// `at` 处机器的窗口。引力压机、跃迁门这类自己也是机器的终局设备附上专用页面，
    /// 页面上另列能取走的成品和还没用掉的料；手持投料和扳手仍按机器窗口走。
    pub(super) fn machine_page(&self, at: BlockPos) -> Option<MachineWindow> {
        let mut window = self.state.machine_window(at, self.rev)?;
        if let Some(mut page) = self.endgame_page(at) {
            page.add_stock(&window.outputs);
            page.add_held(&window.inputs);
            window.page = page.encode();
        }
        // 车站自己也是机器，线路页附在机器窗口里。
        if let Some(view) = self.state.rail_view(at) {
            window.page = mw_packs::rail_page(&view).encode();
        }
        if let Some(view) = self.state.haul_view(at) {
            window.page = mw_packs::haul_page(&view).encode();
        }
        Some(window)
    }

    /// `at` 处统筹台、打包器或拆包器的页面。
    pub(super) fn works_page(&self, at: BlockPos) -> Option<SitePage> {
        let state = &self.state;
        let name = |id| state.item_key(id);
        let desk = state.works_desk(at);
        let desk = desk.map(|view| mw_packs::works_page(&view, name));
        desk.or_else(|| Some(mw_packs::depot_page(&state.works_depot(at)?, name)))
    }

    /// `center` 各轴 `radius` 格以内的搬运车。
    pub(in crate::authority) fn cart_marks(
        &self,
        center: [Coord; 3],
        radius: i32,
    ) -> Vec<CartMark> {
        self.state.cart_marks(center, radius)
    }

    /// `center` 水平 `radius` 格以内的货船。
    pub(in crate::authority) fn ship_marks(
        &self,
        center: [Coord; 3],
        radius: i32,
    ) -> Vec<ShipMark> {
        self.state.ship_marks(center, radius)
    }

    /// 铁路上次以来交货换成的任务计数。
    pub(in crate::authority) fn take_rail_signals(&mut self) -> Vec<(String, u32)> {
        let mut out = self.state.take_rail_signals();
        out.extend(self.state.take_haul_signals());
        out
    }

    /// `center` 水平 `radius` 格以内的列车。
    pub(in crate::authority) fn train_marks(
        &self,
        center: [Coord; 3],
        radius: i32,
    ) -> Vec<TrainMark> {
        self.state.train_marks(center, radius)
    }

    /// 发射台在 `center` 水平 `radius` 格以内的火箭和转运车。
    pub(in crate::authority) fn rocket_marks(
        &self,
        center: [Coord; 3],
        radius: i32,
    ) -> Vec<RocketMark> {
        self.state.rocket_marks(center, radius)
    }

    /// `center` 附近的缆绳和爬升器。
    pub(in crate::authority) fn tether_marks(
        &self,
        center: [Coord; 3],
        radius: i32,
    ) -> Vec<TetherMark> {
        self.state.tether_marks(center, radius)
    }

    pub(in crate::authority) fn wire_marks(
        &self,
        center: [Coord; 3],
        radius: i32,
    ) -> Vec<mw_factory_host::WireMark> {
        self.state.wire_marks(center, radius)
    }
}

/// 回路读数换成页面用的语言条目后缀。
fn control_loop(l: &mw_factory_host::LoopReading) -> mw_packs::ControlLoop {
    use mw_factory_host::{Effect, Process};
    mw_packs::ControlLoop {
        process: match l.process {
            Process::Cooling => "cooling",
            Process::Distilling => "distilling",
            Process::Electrolysis => "electrolysis",
            Process::Kiln => "kiln",
        },
        effect: match l.effect {
            None => "untuned",
            Some(Effect::Steady) => "steady",
            Some(Effect::Plain) => "plain",
            Some(Effect::Degraded) => "degraded",
            Some(Effect::Tripped) => "tripped",
        },
        running: l.running,
    }
}
