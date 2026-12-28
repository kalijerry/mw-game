//! 一道工序的写法和它怎样变成机器配方。各座工厂在各自文件里填这张表。

use mw_machine::{FluidIo, Mode, Recipe};
use mw_mod_plant::Module;

use super::assembly;
use crate::Industry;

/// 料与数量。
pub(super) type Goods = &'static [(&'static str, u32)];

/// 一道工序：一种设备方块做一种东西。
pub(super) struct Step {
    /// 设备方块。
    pub(super) block: &'static str,
    /// 配方编号，同一种方块内不重复即可。
    pub(super) recipe: u32,
    /// 设备档位。
    pub(super) tier: u8,
    /// 投料，按件。
    pub(super) inputs: Goods,
    /// 总装哪种载具：图纸编号，以及这道工序用图纸上的哪些东西；编号空着就没有。
    pub(super) vehicle: (&'static str, assembly::Uses),
    /// 投入的流体，按毫升。
    pub(super) fluids_in: Goods,
    /// 产物，按件。
    pub(super) outputs: Goods,
    /// 产出的流体，按毫升。
    pub(super) fluids_out: Goods,
    /// 工时，毫秒。
    pub(super) ms: u64,
    /// 每秒用电。
    pub(super) power: u64,
    /// 首个产物的件数是否按洁净度定。
    pub(super) graded: bool,
    /// 量具的精度档位。
    pub(super) precision: Option<u8>,
    /// 是否有工艺窗口：要调参固化工艺卡才满产。
    pub(super) window: bool,
    /// 换代工位：装进来要先试产。
    pub(super) trial: bool,
    /// 分级设备少出的件数返还成这种废料；空着表示不返还。
    pub(super) scrap: &'static str,
    /// 要挨着哪些配套组件才开工；空着表示这种方块就是整台。
    pub(super) modules: &'static [Module],
    /// 做长件的工位：同一厂房里这些工位要排在一条直线上。
    pub(super) long: bool,
    /// 要和别的工位隔开的工位（放射线）。
    pub(super) isolated: bool,
    /// 在粉尘分区规则里算哪一类。
    pub(super) zone: Zone,
}

/// 粉尘分区：敞开处理金属粉的是 `Dust`，熔炼热压是 `Heat`，磨削是 `Finish`。
#[derive(Clone, Copy)]
pub(super) enum Zone {
    Plain,
    Dust,
    Heat,
    /// 精加工：和热源一样，敞开处理粉的工位要离它远。
    Finish,
    /// 锻压：是热源，也震地。
    Press,
    /// 精密加工和试验：算精加工，还要离锻压够远。
    Precision,
}

/// 按名字查编号；有一个查不到就整行作废。
fn ids<K>(list: &[(&'static str, u32)], find: impl Fn(&str) -> Option<K>) -> Option<Vec<(K, u32)>> {
    list.iter().map(|&(key, n)| Some((find(key)?, n))).collect()
}

impl Step {
    /// 什么都没填的一行，各厂在它上面改。
    pub(super) const EMPTY: Step = Step {
        block: "",
        recipe: 1,
        tier: 1,
        inputs: &[],
        vehicle: ("", assembly::Uses::Fittings),
        fluids_in: &[],
        outputs: &[],
        fluids_out: &[],
        ms: 0,
        power: 0,
        graded: false,
        precision: None,
        window: false,
        trial: false,
        scrap: "",
        modules: &[],
        long: false,
        isolated: false,
        zone: Zone::Plain,
    };

    pub(super) fn recipe(&self, industry: &Industry) -> Option<Recipe> {
        let item = |key: &str| industry.items().id(key).map(|i| i.0);
        let fluid = |key: &str| industry.shop.fluid_id(key);
        let mut inputs = self.inputs.to_vec();
        let (plan, uses) = self.vehicle;
        if !plan.is_empty() {
            inputs.extend(uses.goods(plan)?);
        }
        Some(Recipe {
            id: self.recipe,
            min_tier: self.tier,
            inputs: ids(&inputs, item)?,
            outputs: ids(self.outputs, item)?,
            fluids: FluidIo {
                inputs: ids(self.fluids_in, fluid)?,
                outputs: ids(self.fluids_out, fluid)?,
                ..FluidIo::default()
            },
            modes: vec![Mode {
                duration_ms: self.ms,
                power: self.power,
            }],
        })
    }
}
