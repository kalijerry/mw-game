//! 方块名到解析炉部件的对照，以及宿主给的物品与流体编号。

use mw_structure::resolver_blueprint::{
    resolver_block_names, resolver_controller_name, resolver_port_name, RESOLVER_LEVELS,
    RESOLVER_MEDIUM_IN, RESOLVER_MEDIUM_OUT, RESOLVER_OUTPUT_PORT, RESOLVER_SAMPLE_PORT,
};
use mw_world::{BlockId, BlockRegistry};
use std::collections::BTreeMap;

/// 三级解析炉一份样本的满额基础产出；高档结构按 [`sample_yields_for_level`] 倍数拉开，
/// 产物槽位固定 3 项以保持 `remainders` 存档格式向后兼容。
pub const SAMPLE_YIELDS: [(&str, u32); 3] = [
    ("powder_aluminum", 600),
    ("powder_quartz", 300),
    ("powder_platinum", 15),
];

/// 按解析炉结构等级（3..=7）给出的产出倍率：`1, 2, 3, 4, 6`。
///
/// 最高档 6× 下单批铝粉满额 3,600 份，可完整落入 `resolver_output_port` 的 `output_cap = 4096`。
pub fn yield_multiplier_for_level(level: u8) -> u32 {
    match level {
        0..=3 => 1,
        4 => 2,
        5 => 3,
        6 => 4,
        _ => 6,
    }
}

/// 按结构等级展开一份样本的满额产出表。
pub fn sample_yields_for_level(level: u8) -> [(&'static str, u32); 3] {
    let mul = yield_multiplier_for_level(level);
    SAMPLE_YIELDS.map(|(k, n)| (k, n * mul))
}
/// 轻质工质气体的流体键。
pub const MEDIUM_GAS: &str = "resolver_medium_gas";
/// 高温工质的流体键。
pub const MEDIUM_HOT: &str = "resolver_medium_hot";

/// 口的角色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    Sample,
    Output,
    MediumIn,
    MediumOut,
    Power(u8),
}

/// 宿主编号：各级样本、产出物品与两种工质。缺的项让解析炉不开工。
#[derive(Clone, Default)]
pub struct ResolverIds {
    /// 样本物品到样本等级。
    pub(crate) samples: BTreeMap<u32, u8>,
    pub(crate) yields: Vec<(u32, u32)>,
    pub(crate) mark: Option<u32>,
    pub(crate) gas: Option<u32>,
    pub(crate) hot: Option<u32>,
}

impl ResolverIds {
    /// 把稳定键换成宿主里的编号。
    pub fn resolve(
        item: impl Fn(&str) -> Option<u32>,
        fluid: impl Fn(&str) -> Option<u32>,
    ) -> Self {
        Self {
            samples: RESOLVER_LEVELS
                .chain(1..=2)
                .filter_map(|n| Some((item(&format!("region_sample_t{n}"))?, n)))
                .collect(),
            yields: SAMPLE_YIELDS
                .iter()
                .filter_map(|&(k, n)| Some((item(k)?, n)))
                .collect(),
            mark: item("star_mark_crystal"),
            gas: fluid(MEDIUM_GAS),
            hot: fluid(MEDIUM_HOT),
        }
    }

    /// 按结构等级缩放后的 `(物品编号, 满额数量)` 产出表。
    pub(crate) fn yields_for(&self, level: u8) -> Vec<(u32, u32)> {
        let mul = yield_multiplier_for_level(level);
        self.yields
            .iter()
            .map(|&(item, n)| (item, n * mul))
            .collect()
    }
}

/// 方块表里认得的解析炉部件。
pub(crate) struct ResolverParts {
    controllers: BTreeMap<BlockId, u8>,
    roles: BTreeMap<BlockId, Role>,
    names: BTreeMap<BlockId, String>,
}

impl ResolverParts {
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        let id = |n: &str| blocks.lookup(n);
        let mut roles = BTreeMap::new();
        for (name, role) in [
            (RESOLVER_SAMPLE_PORT, Role::Sample),
            (RESOLVER_OUTPUT_PORT, Role::Output),
            (RESOLVER_MEDIUM_IN, Role::MediumIn),
            (RESOLVER_MEDIUM_OUT, Role::MediumOut),
        ] {
            roles.extend(id(name).map(|b| (b, role)));
        }
        for n in RESOLVER_LEVELS {
            roles.extend(id(&resolver_port_name(n)).map(|b| (b, Role::Power(n))));
        }
        Self {
            controllers: RESOLVER_LEVELS
                .filter_map(|n| Some((id(&resolver_controller_name(n))?, n)))
                .collect(),
            roles,
            names: resolver_block_names()
                .into_iter()
                .filter_map(|n| Some((id(&n)?, n)))
                .collect(),
        }
    }

    /// 控制器方块的结构等级。
    pub fn controller(&self, b: BlockId) -> Option<u8> {
        self.controllers.get(&b).copied()
    }

    pub fn role(&self, b: BlockId) -> Option<Role> {
        self.roles.get(&b).copied()
    }

    pub fn name(&self, b: BlockId) -> Option<&str> {
        self.names.get(&b).map(String::as_str)
    }

    pub fn is_empty(&self) -> bool {
        self.controllers.is_empty()
    }
}
