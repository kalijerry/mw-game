//! 花魔力网络的站点模块：光束中继与元胞阵核。

use mw_runtime::{BuildError, Builder, Module};

/// 光束中继与分流镜方块及放置参数。
pub const BEAM_BLOCKS: [(&str, &str); 2] = [
    ("base:beam_relay", "relay"),
    ("base:beam_splitter", "splitter"),
];

/// 光束中继站点模块，供站点宿主装入。
pub struct BeamModule;
impl Module for BeamModule {
    fn id(&self) -> &'static str {
        crate::BEAM_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", BEAM_BLOCKS.map(|(b, _)| b.to_owned()))?;
        b.system(mw_runtime::sites::Sites::<crate::BeamRelay>::new(b.seed()))
    }
}

/// 元胞阵核方块。
pub const LATTICE_BLOCK: &str = "base:lattice_core";

/// 元胞阵核站点模块，供站点宿主装入；活格方块随它登记。
pub struct LatticeModule;
impl Module for LatticeModule {
    fn id(&self) -> &'static str {
        crate::LATTICE_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids(
            "block",
            [LATTICE_BLOCK, crate::CELL_BLOCK].map(str::to_owned),
        )?;
        b.system(mw_runtime::sites::Sites::<crate::LatticeCore>::new(
            b.seed(),
        ))
    }
}
