//! 工艺窗口接进厂房：按终端里的工艺卡改这条配方的良率、耗时和用电。
//!
//! 规则在 `mw_process_window`。没声明窗口的配方不受影响；声明了窗口而没有卡时，
//! 耗时用电照旧、出八分之七。

use mw_machine::Recipe;
use mw_plant_line::TICK_MS;
use mw_process_window::{Card, Goal, Settings, Trial, Window, UNTUNED};
use mw_world::BlockPos;
use mw_yield::Reading;

use super::Hall;
use crate::catalog::{Catalog, DeviceSpec};
use crate::site::PlantSite;

/// 卡和窗口按“设备型号#配方号”记。
fn key(spec: &DeviceSpec) -> String {
    format!("{}#{}", spec.model, spec.recipe.id)
}

impl Hall {
    pub(super) fn window_reading(&self, spec: &DeviceSpec) -> Reading {
        let card = self.cards.card(&key(spec));
        card.map_or(UNTUNED, |c| c.effect().yield_reading)
    }

    /// 装进生产线的那份配方：有卡时按卡改耗时和每刻用电。
    pub(super) fn tuned(&self, spec: &DeviceSpec) -> Recipe {
        let mut recipe = spec.recipe.clone();
        let Some(card) = self.cards.card(&key(spec)).filter(|_| spec.window) else {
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

    /// 换卡之后让这种工位按新节拍重装，在做的批次退料。
    fn retune(&mut self, catalog: &Catalog, spec: &DeviceSpec) {
        self.restore_line(catalog);
        for (&pos, &index) in &self.devices {
            if catalog
                .devices
                .get(index)
                .is_some_and(|d| key(d) == key(spec))
            {
                self.line.remove_device([pos.x, pos.y, pos.z]);
            }
        }
        let devices = std::mem::take(&mut self.devices);
        let kept = |i: &usize| catalog.devices.get(*i).is_some_and(|d| key(d) != key(spec));
        self.devices = devices
            .iter()
            .filter(|(_, i)| kept(i))
            .map(|(&p, &i)| (p, i))
            .collect();
        self.sync_devices(catalog, devices);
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

    /// 把参数固化进 `terminal` 这间厂房的工艺卡。没有这间厂房、设备没有窗口、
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
