//! 方块工场。配方、加工状态和工厂时钟归工场所有，设备和管线在同一工厂内推进。
mod auto_marks;
mod blocks_save;
mod choices;
mod diagnose;
mod haste;
mod overview;
mod precision;
mod regions;
mod researched;
mod share;
use crate::process_site::forming;
pub use haste::HasteZone;
use mw_content::default_items;
use mw_content::Content;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_machine::ItemId;
use mw_machine::{Factory, Machine, Plant, Recipe};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_world::{BlockPos, BlockRegistry};
pub use overview::{MachineOverview, MachineStall};
mod set_recipe_choice;

/// 一个机器一次最多自动排的批数。
const AUTO_BATCHES: u64 = 1_000;

/// 桌面和无窗口方块模拟共用的加工现场，按世界的方块注册顺序解析配方。
pub struct Workshop {
    /// 电力与管线接入同一份工厂。
    pub factory: Factory,
    content: Content,
    chem: Content,
    choices: std::sync::Arc<choices::Choices>,
    research: researched::Research,
    selector: std::sync::Arc<mw_machine::OrderSelector>,
    items: ItemRegistry,
    pub(crate) item_keys: std::sync::Arc<[String]>,
    pub(crate) pages: mw_machine::BlockPages,
    pub(crate) forming_catalog: std::sync::Arc<forming::Catalog>,
    haste: haste::Haste,
}

impl Workshop {
    /// 安装基础和化工配方，内容校验失败时不创建现场。
    pub fn new(blocks: &dyn BlockRegistry) -> Result<Self, String> {
        let (items, recipes): (ItemRegistry, RecipeRegistry) =
            default_items().map_err(|e| format!("物品表：{e:?}"))?;
        Self::with_catalog(blocks, items, &recipes)
    }

    /// 与 [`Self::new`] 相同，但不打印缺物品配方提示，供连接臂规则等只读接线查询使用。
    pub fn new_quiet(blocks: &dyn BlockRegistry) -> Result<Self, String> {
        mw_content::quiet_unmade(|| Self::new(blocks))
    }

    /// 用调用方装配好的物品与配方表建立工场，避免强行拉入未启用的扩展表。
    pub fn with_catalog(
        blocks: &dyn BlockRegistry,
        items: ItemRegistry,
        recipes: &RecipeRegistry,
    ) -> Result<Self, String> {
        let mut content = Content::load(&items, recipes, blocks).map_err(|e| e.0)?;
        let mut factory = Factory::new(Plant::new(
            Grid::new(GridSpec::default()),
            Box::new(FlowAllocator),
        ));
        let mut chem = Content::load_chem(&items, recipes, blocks).map_err(|e| e.0)?;
        // 机器壳的行为映射：方块表里没有的壳跳过，不影响只装旧方块的宿主。
        let mut shell = Content::load_shell(&items, recipes, blocks).map_err(|e| e.0)?;
        content.install(&mut factory);
        chem.install(&mut factory);
        shell.install(&mut factory);
        let mut shell_chem = Content::load_shell_chem(&items, recipes, blocks).map_err(|e| e.0)?;
        shell_chem.install(&mut factory);
        // 电力分片：已登记的燃料发电机接入同一电网。
        let mut power = Content::load_power_shard(&items, recipes, blocks).map_err(|e| e.0)?;
        power.install(&mut factory);
        for spec in crate::PROCESS_SPECS {
            if let Some(ctrl) = blocks.lookup(spec.controller_block) {
                factory
                    .machines
                    .register(ctrl, spec.default_kind.machine_kind());
            }
        }
        crate::glow::alias_glow_blocks(&mut factory, blocks);
        factory.register_bodies(blocks);
        let tables = [&content, &chem, &shell, &shell_chem, &power];
        let research =
            researched::Research::new(recipes, tables.into_iter().flat_map(|t| t.labs()));
        let mut defaults = auto_marks::default_ids(&items, recipes)?;
        defaults.retain(|id| !research.all().contains(id));
        let mut choices = choices::Choices::new(
            [
                &mut content,
                &mut chem,
                &mut shell,
                &mut shell_chem,
                &mut power,
            ],
            &defaults,
            &auto_marks::manual_ids(recipes),
            &research.all(),
        );
        for spec in crate::PROCESS_SPECS {
            if let (Some(ctrl), Some(station)) = (
                blocks.lookup(spec.controller_block),
                blocks.lookup(spec.station_block),
            ) {
                choices.alias_station(ctrl, station);
                if forming::controller(spec.controller_block) {
                    choices.forming_mode(ctrl);
                }
                if mw_structure::chem_reactor_blueprint::BLUEPRINTS.contains(&spec.blueprint_id) {
                    choices.pick_first(ctrl);
                }
            }
        }
        for key in auto_marks::PICK_FIRST {
            if let Some(block) = blocks.lookup(key) {
                choices.pick_first(block);
            }
        }
        let choices = choices.graded(precision::Precision::new(
            &items,
            mw_content::precision::GRADED,
        ));
        choices.install_recipe_inputs(&mut factory);
        let choices = share::shared(choices);
        let selector = researched::selector(&choices, &research);
        let item_keys = (0..items.len())
            .map(|i| items.get(mw_items::ItemId(i as u32)).key.clone())
            .collect();
        Ok(Self {
            factory,
            content,
            chem,
            choices,
            research,
            selector,
            forming_catalog: std::sync::Arc::new(forming::Catalog::new(&items, recipes)),
            items,
            item_keys,
            pages: Default::default(),
            haste: Default::default(),
        })
    }

    /// 用流体稳定名称为外部供料闸门建立索引。
    pub fn source_fluids(&self) -> std::collections::BTreeMap<u32, String> {
        ["water", "crude_oil", "light_gas"]
            .into_iter()
            .filter_map(|k| self.chem.fluid_id(k).map(|id| (id, k.to_string())))
            .collect()
    }

    /// 当前世界的物品表。
    pub fn items(&self) -> &ItemRegistry {
        &self.items
    }

    /// 流体编号对应的键，例如 `water`。
    pub fn fluid_key(&self, id: u32) -> Option<&str> {
        self.content
            .fluid_key(id)
            .or_else(|| self.chem.fluid_key(id))
    }

    /// 将存档中的流体名称还原为当前工场的编号。
    pub fn fluid_id(&self, key: &str) -> Option<u32> {
        self.content
            .fluid_id(key)
            .or_else(|| self.chem.fluid_id(key))
    }

    /// 现场游戏时钟，单位毫秒。
    pub fn now_ms(&self) -> u64 {
        self.factory.plant.now_ms()
    }

    /// 按机器创建时绑定的方块类型和当前库存排产。推进期间无需访问地形。
    pub fn advance(&mut self, ms: u64) -> Result<(), &'static str> {
        let target = self.now_ms().checked_add(ms).ok_or("游戏时钟溢出")?;
        self.factory
            .tick_with_orders(target, self.selector.as_ref())
    }

    /// 在宿主预算内跑完整事件循环。共享端口的交接仍在阶段屏障处按顺序发生。
    pub fn advance_scheduled(
        &mut self,
        ms: u64,
        pool: Option<&mw_runtime::SimPool>,
        phase: impl FnMut(&'static str) + Send,
    ) -> Result<(), &'static str> {
        let target = self.now_ms().checked_add(ms).ok_or("游戏时钟溢出")?;
        // 连续推进的短区间和上次只有少量申请的现场不必先付一次线程池往返。
        // 实际结算仍会核验条件，突发补货也能通过 par 分派大批次。
        let plant = &self.factory.plant;
        let small = pool.is_some()
            && (plant.local_window()
                || plant.can_defer_step(ms)
                || plant.flows().loads.len() < 1536);
        let run = |par| {
            self.factory
                .tick_indexed(target, &Pages(par), &self.selector, phase)
        };
        match pool {
            Some(pool) if small => run(pool.par()),
            Some(pool) => pool.install(|| run(pool.par())),
            None => run(mw_runtime::Par::serial()),
        }
    }

    /// 向复用的缓冲区读取所有机器的生产计数。读取期间外部端口应停止写入。
    pub fn read_production_into(
        &self,
        input: ItemId,
        output: ItemId,
        pool: Option<&mw_runtime::SimPool>,
        rows: &mut Vec<mw_machine::ProductionRow>,
    ) {
        let par = pool.map_or_else(mw_runtime::Par::serial, mw_runtime::SimPool::par);
        self.factory
            .plant
            .read_production_into(input, output, &Pages(par), rows);
    }

    /// 该位置有机器就以只读方式借给 `f`，没有则返回 `None`。
    pub fn read_machine<R>(&self, pos: BlockPos, f: impl FnOnce(&Machine) -> R) -> Option<R> {
        let id = self.factory.machines.machine_at(pos)?;
        let machine = self.factory.plant.machine(id);
        Some(f(&machine))
    }

    /// 该位置有机器就借给 `f`，没有则返回 `None`。
    pub fn with_machine<R>(
        &mut self,
        pos: BlockPos,
        f: impl FnOnce(&mut Machine) -> R,
    ) -> Option<R> {
        let id = self.factory.machines.machine_at(pos)?;
        let mut machine = self.factory.plant.machine_mut(id);
        Some(f(&mut machine))
    }

    /// 该位置机器所在方块能跑的全部配方，按配方表顺序。没有机器时为空。
    pub fn recipes_at(&self, pos: BlockPos) -> Vec<Recipe> {
        let open = self.research.open();
        self.read_machine(pos, |m| self.choices.recipes(m, open).cloned().collect())
            .unwrap_or_default()
    }

    /// 该位置的机器现在是否要玩家先指定配方：整台都要选，或投的料能做出几种东西还没指定。
    /// 没有机器为 `false`。
    pub fn must_pick_at(&self, pos: BlockPos) -> bool {
        let open = self.research.open();
        self.read_machine(pos, |m| self.choices.must_pick(m, open))
            .unwrap_or(false)
    }

    /// 自动化照订单做配方 `id` 前是否要先指定它。
    pub fn needs_choice_at(&self, pos: BlockPos, id: u32) -> bool {
        let open = self.research.open();
        self.read_machine(pos, |m| self.choices.needs_choice(m, id, open))
            .unwrap_or(false)
    }

    /// 这种方块有没有加工配方。
    pub fn has_recipes(&self, block: mw_world::BlockId) -> bool {
        self.choices.has(block)
    }

    pub(crate) fn station_recipes(&self, block: mw_world::BlockId) -> Vec<Recipe> {
        self.choices.station_recipes(block)
    }

    /// 某个工位全部配方用到的输入物品编号（供工艺结构入口口开容量）。
    pub(crate) fn station_inputs(&self, block: mw_world::BlockId) -> Vec<u32> {
        self.choices.station_inputs(block)
    }

    /// 该位置的机器放进 `item` 时自动会做的配方（默认配方）。没有机器或不能加工该料为 `None`。
    pub fn default_recipe_at(&self, pos: BlockPos, item: u32) -> Option<u32> {
        self.read_machine(pos, |m| {
            self.choices.default_for(m, item, self.research.open())
        })
        .flatten()
    }
}

struct Pages<'a>(mw_runtime::Par<'a>);
