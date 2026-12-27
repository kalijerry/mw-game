//! 工艺窗口接进厂房：按终端里的工艺卡改这条配方的良率、耗时和用电。
//!
//! 规则在 `mw_process_window`。没声明窗口的配方不受影响；声明了窗口而没有卡、或机台没接到
//! 工艺库时，耗时用电照旧、出八分之七。

use mw_machine::Recipe;
use mw_plant_line::{GroupId, TICK_MS};
use mw_process_window::{Card, Goal, Settings, Trial, Window, UNTUNED};
use mw_world::BlockPos;
use mw_yield::Reading;

use super::Hall;
use crate::catalog::{Catalog, DeviceSpec};
use crate::site::PlantSite;

/// 卡和窗口按“设备型号#配方号”记。
pub(crate) fn key(spec: &DeviceSpec) -> String {
    format!("{}#{}", spec.model, spec.recipe.id)
}

/// 这种设备的工艺窗口。
pub(crate) fn window_of(spec: &DeviceSpec) -> Window {
    Window::of(&key(spec))
}

impl Hall {
    /// 这种机台现在用得上的卡：存着卡，并且整组接到了工艺库。
    fn applied(&self, spec: &DeviceSpec) -> Option<Card> {
        let key = key(spec);
        let linked = spec.window && self.linked.contains(&key);
        self.cards.card(&key).copied().filter(|_| linked)
    }

    pub(super) fn window_reading(&self, spec: &DeviceSpec) -> Reading {
        let card = self.applied(spec);
        card.map_or(UNTUNED, |c| c.effect().yield_reading)
    }

    /// 装进生产线的那份配方：有卡时按卡改耗时和每刻用电。
    pub(super) fn tuned(&self, spec: &DeviceSpec) -> Recipe {
        let mut recipe = spec.recipe.clone();
        let Some(card) = self.applied(spec) else {
            return recipe;
        };
        let effect = card.effect();
        let time = u64::from(effect.time_permille);
        for mode in &mut recipe.modes {
            // 表里给的是整批能耗的倍数；每秒用电还要除掉耗时的倍数。
            let power = mode.power * u64::from(effect.energy_permille);
            mode.power = power.div_ceil(time);
            mode.duration_ms = (mode.duration_ms * time / 1000).max(TICK_MS);
        }
        recipe
    }

    /// 换卡之后让这种工位按新节拍干，在做的批次退料。
    fn retune(&mut self, catalog: &Catalog, spec: &DeviceSpec) {
        self.restore_line(catalog);
        let id = GroupId {
            model: spec.model.clone(),
            recipe: spec.recipe.id,
        };
        let recipe = self.tuned(spec);
        self.line.retune(&id, &recipe, 0);
    }
}

impl PlantSite {
    fn windowed(&self, device: usize) -> Option<&DeviceSpec> {
        self.catalog.devices.get(device).filter(|d| d.window)
    }

    /// 按这组参数试产目录里第 `device` 种设备的配方，给出量测结果；没有窗口为 `None`。
    pub fn trial(&self, device: usize, settings: Settings) -> Option<Trial> {
        let spec = self.windowed(device)?;
        Some(Window::of(&key(spec)).trial(settings))
    }

    /// 把参数固化进 `terminal` 这间厂房的工艺卡。没有这间厂房或厂房里没有工艺库、设备没有窗口、
    /// 或分数不够时返回 `None`，什么都不改。
    pub fn fix_card(
        &mut self,
        terminal: BlockPos,
        device: usize,
        settings: Settings,
        goal: Goal,
    ) -> Option<Card> {
        let spec = self.windowed(device)?.clone();
        let card = Card::fix(Window::of(&key(&spec)), settings, goal)?;
        let hall = self.halls.get_mut(&terminal)?;
        if !hall.has_library(&self.catalog) {
            return None;
        }
        hall.cards.store(&key(&spec), card);
        hall.retune(&self.catalog, &spec);
        Some(card)
    }

    /// `terminal` 这间厂房里第 `device` 种设备现用的工艺卡。
    pub fn card(&self, terminal: BlockPos, device: usize) -> Option<Card> {
        let spec = self.windowed(device)?;
        self.halls.get(&terminal)?.cards.card(&key(spec)).copied()
    }
}
