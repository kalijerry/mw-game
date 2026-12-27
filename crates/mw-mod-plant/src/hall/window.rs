//! 工艺窗口接进厂房：按终端里的工艺卡改这条配方的良率、耗时和用电。
//!
//! 规则在 `mw_process_window`。没声明窗口的配方不受影响；声明了窗口而没有卡、或机台没接到
//! 工艺库时，耗时用电照旧、出八分之七。

use mw_machine::Recipe;
use mw_plant_line::{DeviceKey, GroupId, TICK_MS};
use mw_process_window::{Card, Goal, Settings, Trial, Window, UNTUNED};
use mw_world::BlockPos;
use mw_yield::Reading;

use super::Hall;
use crate::catalog::{Catalog, DeviceSpec};
use crate::site::PlantSite;

/// 换做另一份配方要停多久（暂定）。
const CHANGEOVER_MS: u64 = 8_000;

/// 卡和窗口按“设备型号#配方号”记。
fn key(spec: &DeviceSpec) -> String {
    format!("{}#{}", spec.model, spec.recipe.id)
}

/// 这种设备的工艺窗口。
pub(crate) fn window_of(spec: &DeviceSpec) -> Window {
    Window::of(&key(spec))
}

/// 按卡跑的那一组，配方号另加这一位，和没卡的同种机台分开记账。
pub(crate) const TUNED: u32 = 1 << 31;

impl Hall {
    /// 这一组的良率读数：按卡跑的组看卡，其余按没卡算。
    pub(super) fn window_reading(&self, spec: &DeviceSpec, group: u32) -> Reading {
        let card = self.cards.card(&key(spec)).filter(|_| group & TUNED != 0);
        card.map_or(UNTUNED, |c| c.effect().yield_reading)
    }

    /// 有卡时按卡改过耗时和每刻用电的那份配方。
    pub(super) fn tuned(&self, spec: &DeviceSpec) -> Option<Recipe> {
        let card = self.cards.card(&key(spec)).filter(|_| spec.window)?;
        let mut recipe = spec.recipe.clone();
        recipe.id |= TUNED;
        let effect = card.effect();
        let time = u64::from(effect.time_permille);
        for mode in &mut recipe.modes {
            // 表里给的是整批能耗的倍数；每秒用电还要除掉耗时的倍数。
            let power = mode.power * u64::from(effect.energy_permille);
            mode.power = power.div_ceil(time);
            mode.duration_ms = (mode.duration_ms * time / 1000).max(TICK_MS);
        }
        Some(recipe)
    }

    /// 让每台机器落在该在的组里：接着工艺库又有卡的按卡跑。
    pub(super) fn assign(&mut self, catalog: &Catalog) {
        let mut moved = Vec::new();
        for (&pos, &index) in &self.devices {
            let Some(spec) = catalog.devices.get(index) else {
                continue;
            };
            let card = self.linked.contains(&pos).then(|| self.tuned(spec));
            let recipe = card.flatten().unwrap_or_else(|| spec.recipe.clone());
            let at = [pos.x, pos.y, pos.z];
            if self.placed.get(&pos) == Some(&recipe.id) {
                continue;
            }
            match self.line.move_device(at, &spec.model, &recipe, 0) {
                Ok(_) => drop(self.placed.insert(pos, recipe.id)),
                Err(e) => eprintln!("厂内设备 {} 装不上：{e}", spec.model),
            }
            moved.push((at, index));
        }
        for (at, index) in moved {
            if let Some(spec) = catalog.devices.get(index) {
                self.add_alternates(at, spec);
            }
        }
    }

    /// 给能轮着做几份配方的设备装上其余配方。库里有卡换型快。
    pub(super) fn add_alternates(&mut self, at: DeviceKey, spec: &DeviceSpec) {
        for recipe in &spec.also {
            let card = format!("{}#{}", spec.model, recipe.id);
            let setup = self.cards.changeover_ms(&card, CHANGEOVER_MS);
            if let Err(e) = self.line.add_alternate(at, &spec.model, recipe, setup) {
                eprintln!("厂内设备 {} 装不上：{e}", spec.model);
            }
        }
    }

    /// 换卡之后按卡的那一组换节拍（在做的批次退料），没进组的机台补进去。
    fn recard(&mut self, catalog: &Catalog, spec: &DeviceSpec) {
        self.restore_line(catalog);
        if let Some(recipe) = self.tuned(spec) {
            let id = GroupId {
                model: spec.model.clone(),
                recipe: recipe.id,
            };
            self.line.retune(&id, &recipe, 0);
        }
        self.assign(catalog);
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
        hall.recard(&self.catalog, &spec);
        Some(card)
    }

    /// `terminal` 这间厂房里第 `device` 种设备现用的工艺卡。
    pub fn card(&self, terminal: BlockPos, device: usize) -> Option<Card> {
        let spec = self.windowed(device)?;
        self.halls.get(&terminal)?.cards.card(&key(spec)).copied()
    }
}
