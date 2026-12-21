//! 站点型模块：存储网络与注谐台装进运行时的入口。

use crate::{
    EssenceNet, InfusionTable, PORT_BLOCKS, STORE_BLOCK, STORE_ID, TABLE_BLOCKS, TABLE_ID,
};
use mw_runtime::{BuildError, Builder, Module};

/// 谐质存储终端站点模块，供站点宿主装入。
pub struct EssenceStoreModule;
impl Module for EssenceStoreModule {
    fn id(&self) -> &'static str {
        STORE_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids(
            "block",
            std::iter::once(STORE_BLOCK)
                .chain(PORT_BLOCKS.map(|(b, _)| b))
                .map(str::to_owned),
        )?;
        b.system(EssenceNet::default())
    }
}

/// 注谐台站点模块，供站点宿主装入。
pub struct InfusionTableModule;
impl Module for InfusionTableModule {
    fn id(&self) -> &'static str {
        TABLE_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", TABLE_BLOCKS.map(str::to_owned))?;
        b.system(mw_runtime::sites::Sites::<InfusionTable>::new(b.seed()))
    }
}
