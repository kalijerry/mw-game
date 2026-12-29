use crate::bulk::scaled;
use crate::gate::GateRef;
use crate::inventory::Inventory;
use crate::recipe::Product;
use crate::recipe::{FluidId, ItemId, Mode, Recipe};
use mw_logistics::client::Shared;
use mw_logistics::store::Tank;
use mw_power::{Energy, LoadReq, Port, Wait};
mod hand;
mod start;

/// Why a machine cannot start another batch right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    NoOrder,
    /// The machine is below the recipe's tier.
    TierTooLow,
    MissingInput(ItemId),
    /// Not enough output room, counting reservations of running batches.
    OutputFull(ItemId),
    SlotsBusy,
    /// The input tank holds too little of the fluid, or another fluid.
    MissingFluid(FluidId),
    /// The output tank lacks room, or holds another fluid.
    FluidFull(FluidId),
    /// Stopped from outside by a switch; contents and batch progress stay as they are.
    Switched,
    /// 旁边缺它要的控制柜、配电柜一类配套，或配套已经带满；缺哪样问宿主。
    Unserved,
    /// 这条配方要隔离区，现在旁边挤着别的机器。
    Crowded,
    /// 这条配方要恒温，现在附近有热源（或反过来：降级做法只在不恒温时走）。
    Unsteady,
}

/// A running batch. Its recipe, mode and reserved outputs are fixed at start, so a
/// later change of order or mode never touches it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch {
    pub seq: u64,
    pub recipe_id: u32,
    pub min_tier: u8,
    pub mode: Mode,
    pub progress_ms: u64,
    pub inputs: Vec<(ItemId, u32)>,
    pub outputs: Vec<(ItemId, u32)>,
    pub fluid_in: Vec<(FluidId, u32)>,
    pub fluid_out: Vec<(FluidId, u32)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Order {
    pub(crate) recipe: std::sync::Arc<Recipe>,
    pub(crate) remaining: u64,
    pub(crate) mode: usize,
}

/// 激光工位拿到的光。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beam {
    /// 精度，0 到 100，定这批的合格数。
    pub quality: u8,
    /// 耗电是配方基准的百分之多少，随激光种类。
    pub power_pct: u16,
}

#[derive(Clone, Debug)]
pub struct Machine {
    pub(crate) recipe_block: Option<mw_world::BlockId>,
    pub(crate) tier: u8,
    pub(crate) slots: usize,
    pub(crate) port: Port,
    pub input: Inventory,
    pub output: Inventory,
    /// Fluid tanks, matched by position to the recipe's fluid inputs and outputs.
    pub tanks_in: Vec<Shared<Tank>>,
    pub tanks_out: Vec<Shared<Tank>>,
    pub(crate) reserved_out: Vec<u32>,
    pub(crate) gate: Option<GateRef>,
    pub(crate) order: Option<Order>,
    /// Recipe id the player pinned; `None` lets the host pick by stock.
    pub(crate) choice: Option<u32>,
    /// 本方块各配方的原料物品清单（不入档，由方块实体登记时挂接）。
    pub(crate) recipe_inputs: std::sync::Arc<crate::recipe_filter::RecipeInputs>,
    /// 当前 `choice` 对应的已排序去重原料缓存；`None` 表示不限进料。
    pub(crate) allowed_inputs: Option<std::sync::Arc<[ItemId]>>,
    /// 每面两位，见 [`crate::FaceMode`]。
    pub(crate) faces: u16,
    pub(crate) batches: crate::batches::Batches,
    pub(crate) next_seq: u64,
    pub(crate) energy_used: Energy,
    pub(crate) last_wait: Wait,
    pub(crate) turn: crate::turn::Turn,
    /// 冷启动要多烧的时间（毫秒），0 表示没有升温。由方块种类给定（暂定待平衡）。
    pub(crate) warmup_ms: u64,
    /// 当前热度（半毫秒，范围 `0..=2 * warmup_ms`）；升温 +2/ms，停烧降温 -1/ms。
    pub(crate) warm_half_ms: u64,
    /// 方块需要的世界条件（水面或白天），由方块种类给定。
    pub(crate) world_input: Option<crate::WorldInput>,
    /// 世界条件当前是否不满足（不入档，由宿主事件与时钟同步）。
    pub(crate) world_blocked: bool,
    /// 是否为手动/信号控制的阀门（默认关闭）。
    pub(crate) controlled: bool,
    /// 手动开关状态（仅对受控阀门生效，入档保存）。
    pub(crate) valve_open: bool,
    /// 信号覆盖状态（不入档；`None` 退回手动状态）。
    pub(crate) signal_open: Option<bool>,
    /// Set by the host's switch, never saved: the host derives it from its own state.
    pub(crate) paused: bool,
    /// 无线遥控停机，不入档，宿主按自己的状态设定。
    pub(crate) remote_off: bool,
    /// 旁边缺配套，见 [`Machine::set_unserved`]；不入档，宿主按自己的状态设定。
    pub(crate) unserved: bool,
    /// 暂时开不了的工序（按出料认），见 [`Machine::set_withheld`]；不入档。
    pub(crate) withheld: Vec<Product>,
    /// 照到工位上的激光，见 [`Machine::set_beam`]；不入档，宿主按光路设定。
    pub(crate) beam: Option<Beam>,
    /// 被调度控制器停着；不入档，由控制器按自己的状态设定。
    pub(crate) held: bool,
    /// 最多还能新开的批数（`None` 不限，`Some(n)` 由工艺结构按耗材核定；不入档）。
    pub(crate) start_budget: Option<u64>,
    /// 一批最多并成几份配方，见 [`Machine::set_bulk`]；不入档，宿主按自己的状态设定。
    pub(crate) bulk: u32,
    /// 换产清洗表：配方号到清洗毫秒数，只收会在釜里留残料的配方。由方块种类给定。
    pub(crate) flush: std::sync::Arc<std::collections::BTreeMap<u32, u64>>,
    /// 釜里上一批留下的残料是哪条配方的，入档保存。
    pub(crate) residue: Option<u32>,
    /// 要和别的机器拉开距离才能开工的配方号，由方块种类给定。
    pub(crate) standoff: std::sync::Arc<crate::Standoff>,
    /// 隔离区里挤着别的机器，见 [`Machine::set_crowded`]；入档保存。
    pub(crate) crowded: bool,
    /// 附近有热源，见 [`Machine::set_unsteady`]；入档保存。
    pub(crate) unsteady: bool,
    pub(crate) heat_recipes: std::sync::Arc<std::collections::BTreeSet<u32>>,
    /// 旁边有没有热源，见 [`Machine::set_heat_linked`]；不入档，区块载入时重算。
    pub(crate) heat_linked: bool,
    /// 见 [`Machine::set_haste`]。
    pub(crate) haste_pct: u32,
    /// 变流柜省下的耗电千分比。
    pub(crate) saved_permille: u32,
    /// 单机电机的提速百分比。
    pub(crate) motor_pct: u32,
    /// 见 [`Machine::set_cold`]。
    pub(crate) cold_permille: u16,
    /// 见 [`Machine::set_regulation`]。
    pub(crate) regulation: (u32, u32),
    /// 电镀线的摆法，只有镀槽一类机器有；不入档，接线后按方块重算。
    pub(crate) rack: Option<Result<mw_plating::Rack, mw_plating::Fault>>,
    /// 机床在车间里的摆法，接线时定；不是机床为 `None`。
    pub(crate) layout: Option<mw_tolerance::Layout>,
}

impl Machine {
    /// `port.tier` is overwritten with the machine tier.
    pub fn new(
        tier: u8,
        slots: usize,
        mut port: Port,
        input: Inventory,
        output: Inventory,
    ) -> Self {
        port.tier = tier;
        Self {
            recipe_block: None,
            tier,
            slots,
            port,
            input,
            output,
            tanks_in: Vec::new(),
            tanks_out: Vec::new(),
            reserved_out: Vec::new(),
            gate: None,
            order: None,
            choice: None,
            recipe_inputs: Default::default(),
            allowed_inputs: None,
            faces: 0,
            batches: Default::default(),
            next_seq: 0,
            energy_used: 0,
            last_wait: Wait::None,
            turn: Default::default(),
            warmup_ms: 0,
            warm_half_ms: 0,
            flush: Default::default(),
            residue: None,
            standoff: Default::default(),
            crowded: false,
            unsteady: false,
            heat_recipes: Default::default(),
            heat_linked: false,
            world_input: None,
            world_blocked: false,
            controlled: false,
            valve_open: false,
            signal_open: None,
            paused: false,
            remote_off: false,
            unserved: false,
            withheld: Vec::new(),
            beam: None,
            held: false,
            start_budget: None,
            bulk: 1,
            haste_pct: 0,
            saved_permille: 0,
            motor_pct: 0,
            cold_permille: 1000,
            regulation: (1000, 1000),
            rack: None,
            layout: None,
        }
    }

    /// The grid node this machine draws power from.
    pub fn node(&self) -> usize {
        self.port.node
    }

    /// Move the power port to another grid node after the network was rebuilt.
    pub fn set_node(&mut self, node: usize) {
        self.port.node = node;
    }

    /// Replace the order. Running batches keep what they started with.
    pub fn set_order(
        &mut self,
        recipe: Recipe,
        batches: u64,
        mode: usize,
    ) -> Result<(), &'static str> {
        if !recipe.is_valid() || mode >= recipe.modes.len() {
            return Err("recipe needs a mode with positive duration and a valid mode choice");
        }
        self.order = Some(Order {
            recipe: recipe.into(),
            remaining: batches,
            mode,
        });
        Ok(())
    }

    /// 正在下的单用哪条配方；没下单为 `None`。
    pub fn ordered(&self) -> Option<&Recipe> {
        self.order.as_ref().map(|o| &*o.recipe)
    }

    /// Stops new batches. Batches already started still finish.
    pub fn cancel_order(&mut self) {
        self.order = None;
    }

    pub fn remaining_batches(&self) -> u64 {
        self.order.as_ref().map_or(0, |o| o.remaining)
    }

    /// How many new batches could start now, or the reason none can.
    pub fn startable(&self) -> Result<u64, Block> {
        if self.is_blocked() {
            return Err(self.stopped());
        }
        let order = self
            .order
            .as_ref()
            .filter(|o| o.remaining > 0)
            .ok_or(Block::NoOrder)?;
        if self.is_withheld(&order.recipe) {
            return Err(Block::Unserved);
        }
        if order.recipe.min_tier > self.tier {
            return Err(Block::TierTooLow);
        }
        if self.crowded && self.standoff.crowd.contains(&order.recipe.id) {
            return Err(Block::Crowded);
        }
        if !self.suits_climate(order.recipe.id) {
            return Err(Block::Unsteady);
        }
        let free = self.slots.saturating_sub(self.batches.len()) as u64;
        let free = self.start_budget.map_or(free, |b| free.min(b));
        if free == 0 {
            let blocked = self.start_budget == Some(0) && self.batches.len() < self.slots;
            return Err(if blocked {
                Block::Unserved
            } else {
                Block::SlotsBusy
            });
        }
        self.startable_recipe(&order.recipe, free.min(order.remaining))
    }

    /// The mode a new batch would use, with the recipe's tier floor.
    pub(crate) fn candidate(&self) -> Option<(Mode, u8)> {
        self.order
            .as_ref()
            .map(|o| (self.hastened(o.recipe.modes[o.mode]), o.recipe.min_tier))
    }
}
