//! 手持工具右键方块：判断交给 `mw-factory-host` 的通用钩子，拆除沿用挖掘那一套规则。

use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_player::{FrameInput, FrameOutput, Hit};
#[cfg(feature = "factory")]
use mw_world::BlockRegistry;

impl VoxelGame {
    /// 手持工具对 `hit` 指着的方块使用是否有效果。没有工厂线时一律没有。
    #[cfg_attr(not(feature = "factory"), allow(unused_variables))]
    fn tool_applies(&self, hit: Hit, survival: Option<&Survival<'_>>) -> bool {
        #[cfg(feature = "factory")]
        {
            let c = hit.cell;
            let held = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item)));
            let block = self.block(mw_world::BlockPos::new(c.x, c.y, c.z));
            let def = block.and_then(|id| self.registry.def(id));
            held.zip(def).is_some_and(|(item, def)| {
                mw_factory_host::tool_use(&item.key, &def.name)
                    == Some(mw_factory_host::ToolEffect::Dismantle)
            })
        }
        #[cfg(not(feature = "factory"))]
        false
    }

    /// 联机取芯与工具走同一条使用命令。
    #[cfg_attr(not(feature = "factory"), allow(unused_variables))]
    fn cores(&self, hit: Hit, survival: Option<&Survival<'_>>) -> bool {
        #[cfg(feature = "factory")]
        {
            let c = hit.cell;
            let pos = mw_world::BlockPos::new(c.x, c.y, c.z);
            self.core_sample_at(pos, survival).is_some()
        }
        #[cfg(not(feature = "factory"))]
        false
    }

    /// 联机要交给服务端处理的库网工具：扳手（潜行时照常挖）、探针、切割刀、染色器、区域封存盘。
    #[cfg_attr(not(feature = "vault"), allow(unused_variables))]
    fn vault_tool_applies(&self, hit: Hit, survival: Option<&Survival<'_>>) -> bool {
        #[cfg(feature = "vault")]
        {
            use mw_vault_host::tools;
            let c = hit.cell;
            let held = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item)));
            let block = self.block(mw_world::BlockPos::new(c.x, c.y, c.z));
            let def = block.and_then(|id| self.registry.def(id));
            held.zip(def)
                .is_some_and(|(item, def)| match item.key.as_str() {
                    // 线缆不潜行时是开关断面，走 `pick_remote_cut`。
                    tools::WRENCH => {
                        tools::wrench_removes(&def.name)
                            && (self.player.body.crouching || tools::repaint(&def.name).is_none())
                    }
                    tools::PROBE => def.name.starts_with("base:vault_"),
                    tools::CUTTER => tools::recut(&def.name).is_some(),
                    tools::PAINTER => tools::repaint(&def.name).is_some(),
                    tools::ENTROPY => {
                        tools::entropy(&def.name, self.player.body.crouching).is_some()
                    }
                    // 区域封存盘点封存口。
                    key => {
                        def.name == mw_vault_host::REGION_PORT
                            && mw_vault_host::region_tier(key).is_some()
                    }
                })
        }
        #[cfg(not(feature = "vault"))]
        false
    }

    /// 选区权杖和扳手：这一下归工具，不再挖、放、开窗。
    pub(crate) fn step_hand_tools(
        &mut self,
        input: &FrameInput,
        out: &mut FrameOutput,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        self.step_sculpt_tool(input, out, notes) || self.pick_remote_wrench(input, out, survival)
    }

    /// 扳手指着能换朝向的方块（潜行时是能拆的方块）时接手右键。按住不放只算一次，
    /// 也不开那台机器的窗口。没有朝向可换的方块照常开窗。
    #[cfg_attr(not(feature = "factory"), allow(unused_variables))]
    fn pick_remote_wrench(
        &mut self,
        input: &FrameInput,
        out: &FrameOutput,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        #[cfg(feature = "factory")]
        {
            let held = survival.and_then(|s| Some(s.items.get(s.inv.held()?.item)));
            let wrench = held.is_some_and(|i| mw_factory_host::is_wrench(&i.key));
            let Some(hit) = out.target.filter(|_| wrench) else {
                return false;
            };
            if !input.use_pressed && !input.use_held {
                return false;
            }
            let c = hit.cell;
            let at = self.machine_home(mw_world::BlockPos::new(c.x, c.y, c.z));
            let Some(block) = self.block(at) else {
                return false;
            };
            let takes = if self.player.body.crouching {
                let def = self.registry.def(block);
                def.is_some_and(mw_factory_host::wrench_removes)
            } else {
                !mw_factory_host::wrench_turns(&*self.registry, block).is_empty()
            };
            if takes && input.use_pressed {
                let pos = c.to_array();
                self.push_remote_use(crate::remote::RemoteCmd::ToolUse { pos });
            }
            takes
        }
        #[cfg(not(feature = "factory"))]
        false
    }

    /// 联机：只发使用命令，服务端用同一钩子判断并拆除；本机不预测。返回右键是否已有去处。
    pub(crate) fn pick_remote_tool(
        &mut self,
        use_pressed: bool,
        target: Option<Hit>,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        #[cfg(feature = "vault")]
        if use_pressed && self.pick_remote_cut(target, survival) {
            return true;
        }
        let applies = |h: Hit| {
            self.tool_applies(h, survival)
                || self.cores(h, survival)
                || self.vault_tool_applies(h, survival)
        };
        let Some(hit) = target.filter(|&h| use_pressed && applies(h)) else {
            return false;
        };
        let pos = hit.cell.to_array();
        self.push_remote_use(crate::remote::RemoteCmd::ToolUse { pos });
        true
    }
}
