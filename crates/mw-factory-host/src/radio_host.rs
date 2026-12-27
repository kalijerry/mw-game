//! 无线链路的宿主接线：存取状态域、页面按钮，以及高频链路的地下空洞雷达。

use crate::domains::{load_domain, RADIO};
use crate::FactoryState;
use mw_mod_machine::{MachineOverview, Remote, RADIO_REACH};
use mw_mod_powerplant::StationView;
use mw_save::StateStore;
use mw_world::{BlockAccess, BlockPos, Coord, World, AIR};

/// 换频道、放开遥控的按钮键。
const CHANNEL: &str = "radio_channel";
const OPEN: &str = "radio_open";
/// 停下或放开第几座终端的按钮键前缀，从 1 起。
const STOP: &str = "radio_stop_";
/// 控制台上最多给几座终端放按钮。
pub const RADIO_BUTTONS: usize = 4;

impl FactoryState {
    /// 读回无线状态；读不出的跳过并打日志。
    pub(crate) fn load_radio(&mut self, store: &mut dyn StateStore) {
        load_domain(store, RADIO, "无线状态", |b| self.radio.load(b));
        self.radio.relink(&mut self.industry.shop.factory);
    }

    /// 写出无线状态，失败记进 `failed`。
    pub(crate) fn save_radio(&self, store: &mut dyn StateStore, failed: &mut Vec<String>) {
        if let Err(e) = store.write_state(RADIO, &self.radio.save()) {
            failed.push(format!("{RADIO}：{e}"));
        }
    }

    fn radio_target(&self, p: BlockPos, key: &str) -> Option<BlockPos> {
        let n: usize = key.strip_prefix(STOP)?.parse().ok()?;
        let remote = *self.radio.remotes(p).get(n.checked_sub(1)?)?;
        (n <= RADIO_BUTTONS && remote.open && remote.payload >= mw_radio::Payload::Command)
            .then_some(remote.at)
    }

    /// 那里有没有这个无线按钮。
    pub(crate) fn radio_pressable(&self, p: BlockPos, key: &str) -> bool {
        match key {
            CHANNEL => self.radio.antenna(p).is_some(),
            OPEN => self.radio.terminal(p).is_some(),
            _ => self.radio_target(p, key).is_some(),
        }
    }

    /// 按下无线按钮；不是这里的按钮返回 `false`。
    pub(crate) fn press_radio(&mut self, p: BlockPos, key: &str) -> bool {
        let factory = &mut self.industry.shop.factory;
        match key {
            CHANNEL => self.radio.next_channel(p),
            OPEN => self.radio.toggle_open(factory, p),
            _ => match self.radio_target(p, key) {
                Some(at) => self
                    .radio
                    .toggle_stop(&mut self.industry.shop.factory, p, at),
                None => false,
            },
        }
    }

    /// 控制台经链路看到的终端和它们身边机器的现状。`allowed` 回答玩家能不能看那一格。
    pub fn radio_remotes(
        &self,
        console: BlockPos,
        allowed: impl Fn([Coord; 3]) -> bool,
    ) -> Vec<(Remote, MachineOverview)> {
        let shop = &self.industry.shop;
        self.radio
            .remotes(console)
            .into_iter()
            .filter(|r| allowed([r.at.x, r.at.y, r.at.z]))
            .map(|r| {
                let view = shop.overview(r.at, RADIO_REACH, |p| allowed([p.x, p.y, p.z]));
                (r, view)
            })
            .collect()
    }
}

impl FactoryState {
    /// 终端身边的发电设备，读数同发电站控制台。
    pub fn radio_power(&self, at: BlockPos, allowed: impl Fn([Coord; 3]) -> bool) -> StationView {
        self.powerplants.station(at, |p| allowed([p.x, p.y, p.z]))
    }
}

/// 雷达往下看几格、水平看多远。
const DEPTH: i32 = 32;
const SPREAD: i32 = 16;

/// `at` 下方最浅的一处空洞：空气格且头顶是实心的。没载入的格子看不到。
pub fn cavity_below(world: &World, at: BlockPos) -> Option<BlockPos> {
    for depth in 2..=DEPTH {
        for dx in (-SPREAD..=SPREAD).step_by(2) {
            for dz in (-SPREAD..=SPREAD).step_by(2) {
                let p = at.offset([dx, -depth, dz]);
                let roof = world.block(p.offset([0, 1, 0]));
                if world.block(p) == Some(AIR) && roof.is_some_and(|b| b != AIR) {
                    return Some(p);
                }
            }
        }
    }
    None
}
