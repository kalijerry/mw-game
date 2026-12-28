//! 一间厂房的运行态：能力点、设备、出入口、洁净度与整厂生产。

use std::collections::{BTreeMap, BTreeSet};

use mw_enclosure::{Formed, RoomId};
use mw_plant_hall::{Air, Assessment, Capability};
use mw_plant_line::{inputs, Conditions, Line, Port, Res, Stock, TICK_MS};
use mw_process_window::Library;
use mw_world::{BlockId, BlockPos, Coord};

use crate::aisle::Aisles;
use crate::bottleneck::Gauge;
use crate::catalog::{Catalog, Part};
use crate::crew::Crew;
use crate::haul::{Floor, Haul, LOAD};
use crate::survey::Survey;
use crate::trial::Trial;
use crate::view::{HallIo, PortKind};
use mw_plant_parts::Rigs;
mod conditions;
mod library;
mod window;
pub use library::{DATA_LINE, LIBRARY};
pub(crate) use window::{window_of, TUNED};

/// 每个进料口或出料口每秒通过的件数，流体按每百毫升一件折算（暂定）。
pub(crate) const PORT_RATE: u64 = LOAD;
/// 每种产物的厂内出库缓冲（暂定）。
pub(crate) const BUFFER: u64 = 4096;
/// 过滤风量每这么多点耗一单位电（暂定）。
const AIRFLOW_PER_POWER: u64 = 1000;

pub(crate) struct Hall {
    pub kind: usize,
    pub room: RoomId,
    pub formed: Option<Formed>,
    pub assessment: Option<Assessment>,
    pub gaps: Vec<BlockPos>,
    pub depth: usize,
    pub required: u8,
    pub ports: BTreeMap<BlockPos, PortKind>,
    /// 能干活的设备（工位）；缺配套的不在里面，见 `rigs`。
    pub devices: BTreeMap<BlockPos, usize>,
    /// 全部设备与配套组件的方块，区块不在场时沿用。
    pub pieces: BTreeMap<BlockPos, BlockId>,
    /// 组件怎么分的组。
    pub rigs: Rigs,
    /// 没排进长件直线而停着的设备。
    pub off_lane: BTreeSet<BlockPos>,
    /// 离别的工位太近而停着的放射线工位。
    pub exposed: BTreeSet<BlockPos>,
    /// 离热源太近、停着的粉尘工位。
    pub sparked: BTreeSet<BlockPos>,
    /// 离锻压设备太近、停着的精密工位。
    pub shaken: BTreeSet<BlockPos>,
    /// 玩家关掉的控制柜。
    pub off: BTreeSet<BlockPos>,
    /// 宿主停着的工位，见 `PlantSite::hold`；不入档。
    pub held: BTreeSet<BlockPos>,
    pub open_doors: BTreeSet<BlockPos>,
    pub air: Air,
    pub line: Line,
    /// 同一间里管事的另一个终端；有它在，这个终端不管设备和出入口。
    pub yields_to: Option<BlockPos>,
    /// 厂内在路上的货。
    pub haul: Haul,
    /// 地面机器人走的过道。
    pub aisles: Aisles,
    /// 岗位上有谁。
    pub crew: Crew,
    /// 换代工位的试产与改造前后的账。
    pub trial: Trial,
    /// 按实际记录找瓶颈；不入档。
    pub gauge: Gauge,
    /// 固化在这台终端里的工艺卡。
    pub cards: Library,
    /// 接到工艺库的机台，只有它们用得上卡；清点时重算，不入档。
    pub linked: BTreeSet<BlockPos>,
    /// 每台机器装进生产线时用的配方号，认得出它在哪一组。
    pub placed: BTreeMap<BlockPos, u32>,
    /// 终端上调参台的状态，不入档。
    pub bench: Option<crate::bench::Bench>,
    /// 读档后等设备装好再接回的生产状态。
    pub saved_line: Option<Vec<u8>>,
    /// 上一刻实得电力，只用来说明停工原因；还没推进过为 `None`。
    pub power: Option<u64>,
    /// 内部形状变过，要从头清点。
    pub stale: bool,
    /// 只有几格部件（见 `edits`）或嵌套层数变过，改那几格就行。
    pub dirty: bool,
    /// 还没做完的清点；做完之前不开新批。
    pub survey: Option<Survey>,
    /// 上次汇总时没载入的一格；它载入后要再汇总一次。
    pub waiting: Option<BlockPos>,
    /// 上次汇总之后改过的部件。漏着的时候不汇总，改完又流出的格要靠它才知道变成了什么。
    pub edits: BTreeMap<BlockPos, Option<BlockId>>,
    /// 上次汇总到的能力点来源，区块不在场时沿用。
    pub providers: BTreeMap<BlockPos, (Capability, u64)>,
}

impl Hall {
    pub fn new(kind: usize, room: RoomId) -> Self {
        Self {
            kind,
            room,
            formed: None,
            assessment: None,
            gaps: Vec::new(),
            depth: 1,
            required: 0,
            ports: BTreeMap::new(),
            devices: BTreeMap::new(),
            pieces: BTreeMap::new(),
            rigs: Rigs::default(),
            off_lane: BTreeSet::new(),
            exposed: BTreeSet::new(),
            sparked: BTreeSet::new(),
            shaken: BTreeSet::new(),
            off: BTreeSet::new(),
            held: BTreeSet::new(),
            open_doors: BTreeSet::new(),
            air: Air::default(),
            line: Line::new(Port::default(), Port::default(), BUFFER),
            yields_to: None,
            haul: Haul::default(),
            aisles: Aisles::default(),
            crew: Crew::default(),
            trial: Trial::default(),
            gauge: Gauge::default(),
            cards: Library::default(),
            linked: BTreeSet::new(),
            placed: BTreeMap::new(),
            bench: None,
            saved_line: None,
            power: None,
            stale: false,
            dirty: false,
            survey: None,
            waiting: None,
            edits: BTreeMap::new(),
            providers: BTreeMap::new(),
        }
    }

    /// 漏了：不再成形，洁净度清零。
    pub fn breach(&mut self, gaps: Vec<BlockPos>) {
        self.gaps = gaps;
        self.formed = None;
        self.survey = None;
        self.air.breach();
    }

    /// 终端拆掉时厂内的全部实物。读档后还没等到设备的，先按设备表接回生产状态再清点。
    pub fn dismantle(mut self, catalog: &Catalog) -> Stock {
        self.restore_line(catalog);
        self.empty_out()
    }

    /// 交出厂内的全部实物，生产线清空。
    pub fn empty_out(&mut self) -> Stock {
        let mut out = self.line.dismantle();
        for (res, n) in self.haul.goods() {
            *out.entry(res).or_default() += n;
        }
        if !out.is_empty() {
            self.line = Line::new(Port::default(), Port::default(), BUFFER);
            self.haul.trips.clear();
        }
        out
    }

    /// 接回存档里的生产状态。设备已经拆掉的批次把投料退回库存，不丢。
    pub(crate) fn restore_line(&mut self, catalog: &Catalog) {
        let Some(bytes) = self.saved_line.take() else {
            return;
        };
        // 每种设备先临时放一台，让每一批都有工位组可回；撤掉时多出来的批次自动退料。
        let stand_in = |i: usize| [i as Coord, Coord::MIN, 0];
        for (i, spec) in catalog.devices.iter().enumerate() {
            let _ = self
                .line
                .add_device(stand_in(i), &spec.model, &spec.recipe, 0);
            self.add_alternates(stand_in(i), spec);
            if let Some(recipe) = self.tuned(spec) {
                let at = stand_in(catalog.devices.len() + i);
                let _ = self.line.add_device(at, &spec.model, &recipe, 0);
            }
        }
        if let Err(e) = self.line.restore(&bytes) {
            eprintln!("厂房生产状态读不出，已跳过：{e}");
        }
        for i in 0..2 * catalog.devices.len() {
            self.line.remove_device(stand_in(i));
        }
    }

    pub(crate) fn sync_devices(
        &mut self,
        catalog: &Catalog,
        mut devices: BTreeMap<BlockPos, usize>,
    ) {
        devices.retain(|pos, _| !self.held.contains(pos));
        let key = |p: BlockPos| [p.x, p.y, p.z];
        self.off_lane = crate::lane::off_lane(catalog, &self.pieces);
        self.sparked = crate::zone::sparked(catalog, &self.pieces);
        let mut idle = self.rigs.idle();
        idle.extend(self.sparked.iter().filter_map(|p| devices.remove(p)));
        self.shaken = crate::zone::shaken(catalog, &self.pieces);
        idle.extend(self.shaken.iter().filter_map(|p| devices.remove(p)));
        idle.extend(self.off_lane.iter().filter_map(|p| devices.remove(p)));
        self.exposed = crate::exclusion::exposed(catalog, &self.pieces);
        idle.extend(self.exposed.iter().filter_map(|p| devices.remove(p)));
        self.hold_for_trial(catalog, &mut devices, &mut idle);
        let idle = idle.iter().filter_map(|&i| catalog.devices.get(i));
        self.line.hold(
            idle.flat_map(|d| d.recipes().flat_map(inputs))
                .map(|i| i.0)
                .collect(),
        );
        self.linked = self.linked_devices(catalog, &devices);
        for (&pos, index) in &self.devices {
            if devices.get(&pos) != Some(index) {
                self.line.remove_device(key(pos));
                self.placed.remove(&pos);
            }
        }
        self.devices = devices;
        self.assign(catalog);
    }

    /// 有新换代工位就开始试产；试产中的换代工位挪进停着的那一堆。
    fn hold_for_trial(
        &mut self,
        catalog: &Catalog,
        devices: &mut BTreeMap<BlockPos, usize>,
        idle: &mut BTreeSet<usize>,
    ) {
        let new = |block: &BlockId| match catalog.part(*block) {
            Some(Part::Device(i)) => catalog.devices[i].trial,
            _ => false,
        };
        // 还没清点完时部件不全，不据此判断。
        if self.formed.is_some() && self.survey.is_none() {
            let here = self.pieces.iter().filter(|(_, b)| new(b));
            self.trial.present(here.map(|(&p, _)| p).collect());
        }
        if self.trial.left > 0 {
            devices.retain(|_, i| {
                let held = catalog.devices[*i].trial;
                if held {
                    idle.insert(*i);
                }
                !held
            });
        }
    }

    pub(crate) fn filter_draw(&self) -> u64 {
        let airflow = self.assessment.as_ref().map_or(0, |a| a.airflow);
        airflow.div_ceil(AIRFLOW_PER_POWER)
    }

    /// 满载用电：过滤加全部设备。
    pub fn demand(&self) -> u64 {
        if self.formed.is_none() || self.yields_to.is_some() {
            return 0;
        }
        self.filter_draw() + self.line.full_power()
    }
}
