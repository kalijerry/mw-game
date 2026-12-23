//! 发射场在工厂运行态里的接线：事件、用电、发射台和转运坞的进出货格、存档与只读查询。
//!
//! 发射台和转运坞是没有配方的普通机器，所以管道、分拣和漏斗按机器的规则进出它们的货格。

use mw_items::ItemRegistry;
use mw_machine::{machine_bodies::hulls, Dropped, Factory};
use mw_mod_factory::{parse_launch, LaunchOrder};
use mw_mod_launch::{Blocks, LaunchIo, LaunchSite, Model, Phase, SiteView};
use mw_world::{body::turned, BlockPos, BlockRegistry, World, WorldEvent};

use crate::camera_power::CameraLoads;
use crate::{FactoryState, Industry};

/// 发射场的四种方块。
const BLOCKS: Blocks<'static> = Blocks {
    pad: "launch_pad_t6",
    dock: "crawler_dock_t6",
    tower: "launch_tower_t6",
    desk: "launch_desk_t6",
};
/// 推进剂。
const CAN: &str = "propellant_can";
/// 用电登记的序号从这里起，与探头、站点、港口、仓库错开。
const SEQ_BASE: u32 = 1 << 23;

/// 一种火箭：物品、推进剂罐数、任务时长（毫秒）、带回的星际微粒、落回来的助推级。全部暂定。
type Row = (&'static str, u64, u64, u64, Option<&'static str>);

/// 全部火箭。存档只记序号，画面也按序号挑造型，所以只往后加。
const ROCKETS: [Row; 3] = [
    ("rocket_sounding", 6, 120_000, 8, None),
    ("rocket_carrier", 32, 600_000, 64, None),
    (
        "rocket_reusable",
        40,
        600_000,
        96,
        Some("rocket_booster_used"),
    ),
];
/// 返回舱带回的东西。
const GAIN: &str = "stellar_particle";

/// 物品表里没有的火箭换成谁也不会送来的编号，序号因此不会错位。
const NOBODY: u32 = u32::MAX;

fn models(items: &ItemRegistry) -> Vec<Model> {
    let id = |key: &str| items.id(key).map(|i| i.0);
    let rows = ROCKETS.iter();
    rows.map(|&(rocket, cans, mission_ms, gain, booster)| Model {
        rocket: id(rocket).unwrap_or(NOBODY),
        cans,
        mission_ms,
        gains: id(GAIN).map(|item| (item, gain)).into_iter().collect(),
        booster: booster.and_then(id),
    })
    .collect()
}

/// 一个世界里的发射场连同它们的用电登记。
pub(crate) struct Launch {
    site: LaunchSite,
    loads: CameraLoads,
    /// 控制台主格以外的格子，朝北时相对主格。
    desk: Vec<[i32; 3]>,
}

/// 发射台和转运坞的进出货格。
struct Slots<'a>(&'a mut Industry);

impl LaunchIo for Slots<'_> {
    fn take(&mut self, at: BlockPos, item: u32, n: u64) -> u64 {
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        let got = self.0.with_machine(at, |slot| slot.input.extract(item, n));
        u64::from(got.unwrap_or(0))
    }

    fn put(&mut self, at: BlockPos, item: u32, n: u64) -> u64 {
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        let put = self.0.with_machine(at, |slot| slot.output.insert(item, n));
        u64::from(put.unwrap_or(0))
    }
}

impl Launch {
    pub(crate) fn new(blocks: &dyn BlockRegistry, items: &ItemRegistry) -> Self {
        let can = items.id(CAN).map(|i| i.0);
        Self {
            site: LaunchSite::new(blocks, BLOCKS, can, models(items)),
            loads: CameraLoads::skipping(SEQ_BASE),
            desk: hulls()
                .iter()
                .find(|h| h.block == BLOCKS.desk)
                .map_or_else(Vec::new, |h| h.cells()),
        }
    }

    /// 喂世界事件，返回拆掉的发射台名下的火箭和推进剂。
    pub(crate) fn apply(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let gone = self.site.apply(world, events).into_iter();
        gone.map(|(pos, stock)| Dropped {
            pos,
            items: stock
                .into_iter()
                .map(|(item, n)| (item, u32::try_from(n).unwrap_or(u32::MAX)))
                .collect(),
            fluids: Vec::new(),
        })
        .collect()
    }

    /// 推进前把用电申请对齐。
    pub(crate) fn sync_loads(&mut self, factory: &mut Factory) {
        let desks = self.site.demands();
        let want = desks.iter().map(|&(at, _, need)| (at, need)).collect();
        // 控制台五格宽，线缆贴在哪一格都行。
        self.loads.sync_bodies(factory, want, |at| {
            let turn = desks.iter().find(|d| d.0 == at).map_or(0, |d| d.1);
            let cells = self.desk.iter();
            cells.map(|c| at.offset(turned(*c, turn))).collect()
        });
    }

    /// 电网结算之后调用：先收下供电结果，再推进发射。
    pub(crate) fn advance(&mut self, industry: &mut Industry, ms: u64) {
        for (desk, on) in self.loads.results() {
            self.site.set_power(desk, on);
        }
        self.site.advance(ms, &mut Slots(industry));
    }

    /// `pos` 处的发射场方块动不动：加注和倒计时时塔架和台子在忙。不是发射场的方块为 `None`。
    pub(crate) fn motion(&self, pos: BlockPos) -> Option<bool> {
        if !self.site.is_part(pos) {
            return None;
        }
        let view = self.site.view(pos);
        let busy = |v: SiteView| matches!(v.state.phase, Phase::Fuel { .. } | Phase::Count { .. });
        Some(view.is_some_and(busy))
    }

    pub(crate) fn save(&self) -> Vec<u8> {
        self.site.save()
    }

    pub(crate) fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.site.load(bytes)
    }

    /// 全部发射场。
    pub(crate) fn views(&self) -> impl Iterator<Item = SiteView> + '_ {
        self.site.pads().filter_map(|p| self.site.view(p))
    }
}

/// 邻近发射场给星航 HUD 用的只读状态摘要。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaunchHudSummary {
    /// 阶段名称语言键。
    pub phase_key: &'static str,
    /// 倒计时或当前阶段剩余秒数（无倒计时时为 `None`）。
    pub countdown_sec: Option<f32>,
    /// 推进剂加注进度（`0.0..=1.0`）。
    pub fuel_ratio: f32,
    /// 是否处于人工等待放行态。
    pub held: bool,
}

impl FactoryState {
    /// `pos` 处的发射台或它的配套所在发射场的状态；都不是为 `None`。
    pub fn launch_view(&self, pos: BlockPos) -> Option<SiteView> {
        self.launch.site.view(pos)
    }

    /// 查找距离 `me` 在 `max_dist` 格内最近的活跃发射场摘要。
    pub fn nearest_launch_hud(&self, me: [f64; 3], max_dist: f64) -> Option<LaunchHudSummary> {
        use mw_mod_launch::TICK_MS;
        let sec = |ticks: u64| Some((ticks * TICK_MS) as f32 / 1000.0);
        let mut best: Option<(f64, LaunchHudSummary)> = None;
        for view in self.launch.views() {
            let p = view.pad;
            let dist = ((p.x as f64 - me[0]).powi(2) + (p.z as f64 - me[2]).powi(2)).sqrt();
            if dist > max_dist {
                continue;
            }
            let st = &view.state;
            let held = st.hold && !st.go;
            let entry = match st.phase {
                Phase::Empty => {
                    let f = st.flights.iter().min_by_key(|f| f.left)?;
                    LaunchHudSummary {
                        phase_key: "desk.space.launch_return",
                        countdown_sec: sec(f.left),
                        fuel_ratio: 1.0,
                        held: false,
                    }
                }
                Phase::Roll { left, .. } => LaunchHudSummary {
                    phase_key: "desk.space.launch_roll",
                    countdown_sec: sec(left),
                    fuel_ratio: 0.0,
                    held,
                },
                Phase::Fuel { cans, .. } => LaunchHudSummary {
                    phase_key: "desk.space.launch_fuel",
                    countdown_sec: None,
                    fuel_ratio: if st.need > 0 {
                        (cans as f32 / st.need as f32).clamp(0.0, 1.0)
                    } else {
                        1.0
                    },
                    held,
                },
                Phase::Count { left, .. } => LaunchHudSummary {
                    phase_key: "desk.space.launch_count",
                    countdown_sec: sec(left),
                    fuel_ratio: 1.0,
                    held,
                },
                Phase::Climb { left, .. } => LaunchHudSummary {
                    phase_key: "desk.space.launch_climb",
                    countdown_sec: sec(left),
                    fuel_ratio: 1.0,
                    held: false,
                },
            };
            if best.as_ref().is_none_or(|(d, _)| dist < *d) {
                best = Some((dist, entry));
            }
        }
        best.map(|(_, e)| e)
    }

    /// `pos` 处是不是发射场的方块，没配上发射台的也算。
    pub fn is_launch_part(&self, pos: BlockPos) -> bool {
        self.launch.site.is_part(pos)
    }

    /// 型号序号对应的火箭物品键。
    pub fn rocket_key(kind: u8) -> Option<&'static str> {
        ROCKETS.get(usize::from(kind)).map(|r| r.0)
    }

    /// 按发射按钮的设置文本（`launch:<动作>`）下令；不是发射场或现在不能发射返回 `false`。
    pub fn order_launch(&mut self, pos: BlockPos, spec: &str) -> bool {
        let site = &mut self.launch.site;
        match parse_launch(spec) {
            Some(LaunchOrder::Auto) => site.set_hold(pos, false),
            Some(LaunchOrder::Hold) => site.set_hold(pos, true),
            Some(LaunchOrder::Go) => site.go(pos),
            None => false,
        }
    }
}
