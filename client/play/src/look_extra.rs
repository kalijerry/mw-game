//! 准星信息的扩展点和几类内置摘要：箱子、储罐、地上的掉落物。
//!
//! 别的模块想在准星面板里多放几行，不用碰这里的内部：调用
//! [`crate::VoxelGame::add_look_provider`] 登记一个函数，拿到 [`LookTarget`]，
//! 返回 [`LookLine`] 列表即可。

use crate::game::VoxelGame;
use mw_items::ItemId;
use mw_world::BlockPos;

/// 准星指着的方块。
pub struct LookTarget<'a> {
    pub pos: BlockPos,
    /// 完整的方块 id，例如 `base:press`。
    pub id: &'a str,
}

pub use mw_pack_view::LookLine;

/// 别的模块登记的额外行提供者。随世界借给模拟线程，不能捕获仅主线程可用的资源。
pub type LookProvider = Box<dyn Fn(&LookTarget<'_>) -> Vec<LookLine> + Send>;

/// 登记的提供者，按登记顺序依次调用。
#[derive(Default)]
pub(crate) struct LookRegistry {
    providers: Vec<LookProvider>,
}

impl LookRegistry {
    pub(crate) fn add(&mut self, p: LookProvider) {
        self.providers.push(p);
    }

    pub(crate) fn lines(&self, t: &LookTarget<'_>) -> Vec<LookLine> {
        self.providers.iter().flat_map(|p| p(t)).collect()
    }
}

/// 方块 id 的来源模块，即冒号前面的部分；没有冒号时记作 `base`。
pub(crate) fn module_of(id: &str) -> &str {
    id.split_once(':').map_or("base", |(m, _)| m)
}

impl VoxelGame {
    /// 登记一个准星信息提供者，之后每次看着方块都会调用它。
    pub fn add_look_provider(&mut self, p: LookProvider) {
        self.look.add(p);
    }

    /// 箱子的内容摘要：占用格数，展开时列出数量最多的几种。
    pub(crate) fn chest_lines(&mut self, pos: BlockPos) -> Vec<LookLine> {
        let Some(chest) = self.chest_at(pos) else {
            return Vec::new();
        };
        let chest = chest.read().unwrap_or_else(|e| e.into_inner());
        let slots = chest.slots();
        let used = slots.iter().flatten().count();
        let (used_s, total_s) = (used.to_string(), slots.len().to_string());
        let mut lines = vec![LookLine::brief(crate::i18n::tr_args(
            "play.look.chest.capacity",
            &[("used", &used_s), ("total", &total_s)],
        ))];
        let mut totals: Vec<(ItemId, u32)> = Vec::new();
        for s in slots.iter().flatten() {
            match totals.iter_mut().find(|t| t.0 == s.item) {
                Some(t) => t.1 = t.1.saturating_add(s.count),
                None => totals.push((s.item, s.count)),
            }
        }
        totals.sort_by_key(|t| std::cmp::Reverse(t.1));
        let items = &self.dim.simulation.state().base.items;
        if let Some(memory) = chest.memory() {
            lines.extend(self.crafter_lines(memory, slots));
        }
        for (item, n) in totals.into_iter().take(5) {
            let name = crate::dropped::item_def(items, item.0)
                .map_or_else(|| format!("#{}", item.0), crate::i18n::item_def_name);
            lines.push(LookLine::detail(format!("{name} × {n}")));
        }
        lines
    }

    /// 合成器记着的配方：在做什么、还缺什么。
    fn crafter_lines(
        &self,
        memory: &mw_mod_containers::Memory,
        slots: &[Option<crate::chests::ChestStack>],
    ) -> Vec<LookLine> {
        let (items, recipes) = self.shared_catalog();
        let Some(made) = recipes.get(&memory.recipe).map(|r| r.output) else {
            return Vec::new();
        };
        let name = |id| crate::i18n::item_def_name(items.get(id));
        let what = name(made.item);
        let mut lines = vec![LookLine::brief(crate::i18n::tr_args(
            "play.look.crafter.making",
            &[("name", &what)],
        ))];
        let missing = memory.missing(slots, &items);
        let list: Vec<_> = missing
            .iter()
            .filter_map(|(key, n)| Some(format!("{}×{n}", name(items.id(key)?))))
            .collect();
        if !list.is_empty() {
            let list = list.join(" ");
            lines.push(LookLine::brief(crate::i18n::tr_args(
                "play.look.crafter.missing",
                &[("list", &list)],
            )));
        }
        lines
    }

    /// 底座燃料熔炉的准星摘要行：燃烧状态、剩余燃料、进度与展开时的槽位内容。
    pub(crate) fn furnace_lines(&self, pos: BlockPos) -> Vec<LookLine> {
        let base = &self.dim.simulation.state().base;
        let furnaces = &base.furnaces;
        let items = &base.items;
        if !furnaces.is_furnace(self.dim.streamer.world(), pos) {
            return Vec::new();
        }
        // 联机局没有模拟器，看服务端回来的那一份。
        let shared = match &self.remote_life {
            Some(life) => (life.furnace.as_ref())
                .filter(|(at, _)| *at == pos)
                .map(|(_, f)| f.clone()),
            None => furnaces.peek(pos),
        };
        let Some(shared) = shared else {
            return vec![LookLine::brief(crate::i18n::tr("play.look.furnace.idle"))];
        };
        let f = shared.read().unwrap_or_else(|e| e.into_inner());
        let status = crate::i18n::tr(if f.fuel_left_ms > 0 {
            "play.look.furnace.burning"
        } else if f.active_recipe.is_some() {
            "play.look.furnace.no_fuel"
        } else {
            "play.look.furnace.idle"
        });
        let mut lines = vec![LookLine::brief(status)];
        if f.fuel_left_ms > 0 {
            let secs = format!("{:.1}", f.fuel_left_ms as f32 / 1000.0);
            lines.push(LookLine::detail(crate::i18n::tr_args(
                "play.look.furnace.fuel_left",
                &[("secs", &secs)],
            )));
        }
        if f.duration_ms > 0 && f.active_recipe.is_some() {
            let (cur_s, total_s) = (f.progress_ms.to_string(), f.duration_ms.to_string());
            lines.push(LookLine::detail(crate::i18n::tr_args(
                "play.look.furnace.progress",
                &[("cur", &cur_s), ("total", &total_s)],
            )));
        }
        let item_name = |i: u32| {
            crate::dropped::item_def(items, i)
                .map_or_else(|| format!("#{i}"), crate::i18n::item_def_name)
        };
        for s in f.inputs.iter().flatten() {
            let (name, count) = (item_name(s.item.0), s.count.to_string());
            lines.push(LookLine::detail(crate::i18n::tr_args(
                "play.look.furnace.input",
                &[("name", &name), ("count", &count)],
            )));
        }
        if let Some(s) = f.fuel {
            let (name, count) = (item_name(s.item.0), s.count.to_string());
            lines.push(LookLine::detail(crate::i18n::tr_args(
                "play.look.furnace.fuel",
                &[("name", &name), ("count", &count)],
            )));
        }
        if let Some(s) = f.output {
            let (name, count) = (item_name(s.item.0), s.count.to_string());
            lines.push(LookLine::detail(crate::i18n::tr_args(
                "play.look.furnace.output",
                &[("name", &name), ("count", &count)],
            )));
        }
        lines
    }
}
