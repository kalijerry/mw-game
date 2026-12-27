//! 按方块名查对照表：这种方块有没有自己的页面，哪座厂房用得上它。

use super::{shared, Plant, Step, PLANTS};
use mw_mod_plant::Module;

/// 这种方块是不是厂房里的设备、配套组件、大机器的工序段或要配套的变压器，也就是右键有没有自己的页面。`block` 带 `base:`，朝向后缀可有可无。
pub fn is_plant_piece(block: &str) -> bool {
    let name = block.strip_prefix("base:").unwrap_or(block);
    let name = name.split(':').next().unwrap_or(name);
    let device = |p: &&Plant| p.all_steps().any(|s| s.block == name);
    PLANTS.iter().any(device)
        || shared::MODULES.iter().any(|(m, _)| *m == name)
        || crate::rigs::has_page(name)
}

/// 用得上 `name`（设备或工序段）的厂房，给出终端方块；都不带 `base:`。
pub(crate) fn halls_for(name: &str) -> impl Iterator<Item = &'static str> + '_ {
    let uses = move |s: &Step| {
        s.block == name
            || s.modules
                .iter()
                .any(|m| matches!(m, Module::Stage(n) if *n == name))
    };
    let halls = PLANTS.iter().filter(move |p| p.all_steps().any(uses));
    halls.map(|p| p.terminal)
}

/// 一道有物品产出的工序。物品和方块名都不带 `base:`。
pub struct PlantStep {
    /// 做这道工序的设备方块。
    pub block: &'static str,
    /// 投料与件数。
    pub inputs: &'static [(&'static str, u32)],
    /// 产物与件数。
    pub outputs: &'static [(&'static str, u32)],
    /// 投入的流体与毫升数。
    pub fluids_in: &'static [(&'static str, u32)],
    /// 产出的流体与毫升数。
    pub fluids_out: &'static [(&'static str, u32)],
}

/// 全部整厂工序里出物品的那些，供物品来源查询。
pub fn plant_steps() -> impl Iterator<Item = PlantStep> {
    all_flows().filter(|s| !s.outputs.is_empty()).map(view)
}

/// 全部整厂工序的投料与产出，连只出流体的也算，供配平核对。
/// 按图纸总装载具的工序不在内：它的用料写在图纸上。
pub fn plant_flows() -> impl Iterator<Item = PlantStep> {
    all_flows().filter(|s| s.vehicle.0.is_empty()).map(view)
}

fn all_flows() -> impl Iterator<Item = &'static Step> {
    PLANTS.iter().flat_map(|p| p.all_steps())
}

fn view(s: &Step) -> PlantStep {
    PlantStep {
        block: s.block,
        inputs: s.inputs,
        outputs: s.outputs,
        fluids_in: s.fluids_in,
        fluids_out: s.fluids_out,
    }
}

/// 厂房类型编号对应的类型名。
pub(crate) fn plant_name(hall: usize) -> Option<&'static str> {
    PLANTS.get(hall).map(|p| p.name)
}

/// 全部厂房类型名。
pub fn plant_names() -> impl Iterator<Item = &'static str> {
    PLANTS.iter().map(|p| p.name)
}

/// 这种厂房有没有哪道工序产出这种货，名字不带 `base:`。
pub fn plant_makes(name: &str, key: &str) -> bool {
    let steps = PLANTS.iter().filter(|p| p.name == name);
    let mut made = steps.flat_map(|p| p.all_steps());
    made.any(|s| {
        let out = s.outputs.iter().chain(s.fluids_out);
        out.clone().any(|&(k, _)| k == key)
    })
}
