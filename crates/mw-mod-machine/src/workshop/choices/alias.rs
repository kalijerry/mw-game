//! 工艺结构控制器复用已有工位配方表与输入物品集合的辅助方法。
use super::Choices;
use mw_world::BlockId;

impl Choices {
    /// 让工艺结构控制器复用已有工位的全部配方表。
    pub(crate) fn alias_station(&mut self, controller: BlockId, station: BlockId) {
        if let Some(cloned) = self.0.get(&station).cloned() {
            self.0.entry(controller).or_insert(cloned);
        }
    }

    pub(in crate::workshop) fn station_recipes(&self, block: BlockId) -> Vec<mw_machine::Recipe> {
        self.0
            .get(&block)
            .map_or_else(Vec::new, |station| station.recipes.clone())
    }

    /// 成型车间明确选择工艺，保持自动排产与已选配方使用同一件模具。
    pub(crate) fn forming_mode(&mut self, controller: BlockId) {
        if let Some(station) = self.0.get_mut(&controller) {
            station.pick_first = true;
            station.upgrades.clear();
        }
    }

    /// 某个工位全部配方涉及的输入物品编号，已去重排序。
    pub(crate) fn station_inputs(&self, block: BlockId) -> Vec<u32> {
        let Some(station) = self.0.get(&block) else {
            return Vec::new();
        };
        let mut out: Vec<u32> = station
            .recipes
            .iter()
            .flat_map(|r| r.inputs.iter().map(|&(i, _)| i))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}
