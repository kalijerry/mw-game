//! 从 `site_modules` 拆出：`module_slow_transmuter_module`、`module_research_desk_module`、`module_furnace_module` 等。

use super::*;

impl Module for SlowTransmuterModule {
    fn id(&self) -> &'static str {
        TRANSMUTE_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [TRANSMUTER_BLOCK.to_owned()])?;
        b.system(mw_runtime::sites::Sites::<SlowTransmuter>::new(b.seed()))
    }
}

impl Module for ResearchDeskModule {
    fn id(&self) -> &'static str {
        RESEARCH_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [RESEARCH_BLOCK.to_owned()])?;
        b.system(TeamResearch::default())
    }
}

impl Module for FurnaceModule {
    fn id(&self) -> &'static str {
        FURNACE_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [FURNACE_BLOCK.to_owned()])?;
        b.system(mw_runtime::sites::Sites::<EssenceFurnace>::new(b.seed()))
    }
}

impl Module for InfusionArmModule {
    fn id(&self) -> &'static str {
        crate::ARM_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", ARM_BLOCKS.map(str::to_owned))?;
        b.system(mw_runtime::sites::Sites::<crate::InfusionArm>::new(
            b.seed(),
        ))
    }
}

impl Module for FlowerGeneratorModule {
    fn id(&self) -> &'static str {
        crate::GENERATOR_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", GENERATOR_BLOCKS.map(|(b, _)| b.to_owned()))?;
        b.system(mw_runtime::sites::Sites::<crate::FlowerGenerator>::new(
            b.seed(),
        ))
    }
}

impl Module for ChargerModule {
    fn id(&self) -> &'static str {
        crate::CHARGER_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", std::iter::once(CHARGER_BLOCK.to_owned()))?;
        b.system(mw_runtime::sites::Sites::<crate::ChargerView>::new(
            b.seed(),
        ))
    }
}

impl Module for SewingModule {
    fn id(&self) -> &'static str {
        crate::SEWING_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(mw_runtime::sites::Sites::<crate::SewingView>::new(b.seed()))
    }
}

impl Module for EnrichModule {
    fn id(&self) -> &'static str {
        crate::ENRICH_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(mw_runtime::sites::Sites::<crate::EnrichView>::new(b.seed()))
    }
}

impl Module for DyeModule {
    fn id(&self) -> &'static str {
        crate::DYE_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(mw_runtime::sites::Sites::<crate::DyeView>::new(b.seed()))
    }
}
