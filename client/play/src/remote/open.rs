//! 联机右键：点在箱子、工作台或其他可使用的方块上，决定开哪一种窗口。
//!
//! 本机没有工厂状态，不知道哪些方块是机器。凡是可使用、又不是门、床、箱子、工作台的方块
//! 都登记为“可能的机器”，由宿主向服务端查询；服务端说那里没有机器就什么也不开。

use crate::{Survival, VoxelGame};
use mw_actions::enchant::{station_block, EnchantStation};
use mw_player::UseAction;
use mw_player::{FrameInput, FrameOutput};
use mw_world::{BlockPos, BlockRegistry};

/// 这一帧右键请求的窗口。
#[derive(Default)]
pub(crate) struct WindowAsk {
    /// 箱子。
    pub chest: Option<BlockPos>,
    /// 底座燃料熔炉。
    pub furnace: Option<BlockPos>,
    /// 三乘三合成台。
    pub bench: bool,
    /// 可能是机器，待服务端确认。
    pub opened: Option<BlockPos>,
    /// 储罐：待服务端回连柱内容。
    pub tank: Option<BlockPos>,
    /// 库网终端：待服务端回内容。
    pub vault: Option<BlockPos>,
    /// 铭刻台、熔铸台或祛魔盆。
    pub enchant: Option<(BlockPos, EnchantStation)>,
}

impl WindowAsk {
    /// 这次右键没有要开的窗口。
    pub(crate) fn is_empty(&self) -> bool {
        [self.chest, self.furnace, self.opened, self.tank, self.vault]
            .iter()
            .all(Option::is_none)
            && !self.bench
            && self.enchant.is_none()
    }
}

impl VoxelGame {
    /// 把这一帧的右键翻成窗口请求，写进 `out` 的 `chest`、`furnace`、`bench`、`opened`。门与床已在前面被拿走（见 `pick_remote_use`）。
    pub(crate) fn pick_remote_window(&self, action: Option<UseAction>) -> WindowAsk {
        let mut ask = WindowAsk::default();
        let Some(UseAction::Use(c)) = action else {
            return ask;
        };
        let at = BlockPos::new(c.x, c.y, c.z);
        let Some(id) = self.block(at) else {
            return ask;
        };
        // 快速投料也会单独询问这里。砂轮只接收手摇指令，没有机器窗口。
        #[cfg(feature = "factory")]
        if self.registry.lookup(mw_packs::GRINDSTONE) == Some(id) {
            return ask;
        }
        if self
            .dim
            .simulation
            .state()
            .base
            .chests
            .is_chest(self.dim.streamer.world(), at)
            || self.is_disposal(at)
        {
            ask.chest = Some(at);
        } else if self
            .dim
            .simulation
            .state()
            .base
            .furnaces
            .is_furnace(self.dim.streamer.world(), at)
        {
            ask.furnace = Some(at);
        } else if self.registry.lookup("base:workbench") == Some(id) {
            ask.bench = true;
        } else if let Some(station) = self.enchant_station(id) {
            ask.enchant = Some((at, station));
        } else if let Some(tank) = self.tank_here(at).then_some(at).or_else(|| self.gauge(at)) {
            ask.tank = Some(tank);
        } else if self.vault_here(id) {
            ask.vault = Some(at);
        } else if self.registry.is_usable(id) || self.site_here(id) {
            ask.opened = Some(at);
        }
        ask
    }
}

impl VoxelGame {
    /// 这种方块是哪一种铭刻设施。
    fn enchant_station(&self, id: mw_world::BlockId) -> Option<EnchantStation> {
        use EnchantStation::{DisenchantBasin, FusionForge, InscriptionTable};
        let name = &self.registry.def(id)?.name;
        [InscriptionTable, FusionForge, DisenchantBasin]
            .into_iter()
            .find(|&kind| name == station_block(kind))
    }

    /// 这种方块有没有站点页；工厂包没编进来时永远没有。
    pub(crate) fn site_here(&self, id: mw_world::BlockId) -> bool {
        #[cfg(feature = "factory")]
        {
            let def = self.registry.def(id);
            def.is_some_and(|d| {
                mw_packs::has_site_page(&d.name) || mw_factory_host::is_plant_piece(&d.name)
            })
        }
        #[cfg(not(feature = "factory"))]
        {
            let _ = id;
            false
        }
    }

    /// 是不是流体管：接不成线时服务端有话说，所以准星和空手右键都要问。
    pub(crate) fn fluid_pipe_here(&self, id: mw_world::BlockId) -> bool {
        let def = self.registry.def(id);
        def.is_some_and(|d| d.name.starts_with("base:fluid_pipe"))
    }

    /// 这一帧右键要问服务端开哪个窗口。流体管不是可使用方块，空手右键它不会生成
    /// `UseAction`，按准星指着的格子另算。拿着东西时不问：方块是接着铺管，面件是往上装。
    pub(crate) fn pick_window(
        &mut self,
        input: &FrameInput,
        out: &FrameOutput,
        survival: Option<&Survival<'_>>,
    ) -> WindowAsk {
        let mut ask = self.pick_remote_window(out.action);
        let Some(hit) = out.target.filter(|_| input.use_pressed) else {
            return ask;
        };
        let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let empty = survival.is_some_and(|s| s.inv.inv.get(s.inv.selected).is_none());
        let pipe = self.block(at).is_some_and(|id| self.fluid_pipe_here(id));
        if ask.is_empty() && empty && pipe {
            ask.opened = Some(at);
        }
        #[cfg(feature = "vault")]
        self.ask_port_cards(input, out.target, survival, &mut ask);
        #[cfg(feature = "vault")]
        self.ask_memory_copy(input, out.target, survival, &mut ask);
        ask
    }

    /// 这一格右键是直接拨动而不是开窗，即使服务端说得出它的读数：目前只有创造电源。
    pub fn switches_on_use(&self, at: BlockPos) -> bool {
        let source = self.registry.lookup("base:creative_source");
        source.is_some() && self.block(at) == source
    }

    /// 空手右键这台机器是手筛而不是开窗：`data` 是服务端回的窗口内容。
    /// 车上的机器停工，照常开窗。
    #[cfg(feature = "factory")]
    pub fn sifts_by_hand(&self, at: BlockPos, data: &[u8]) -> bool {
        let inner = crate::LockWindow::window(data).map(|(_, inner)| inner);
        let window = inner.and_then(mw_factory_host::MachineWindow::decode);
        !self.is_aboard(at) && window.is_ok_and(|w| w.reason == mw_factory_host::HAND_SIEVE)
    }

    /// 这一格是不是储罐；工厂包没编进来时永远不是。
    fn vault_here(&self, id: mw_world::BlockId) -> bool {
        #[cfg(feature = "vault")]
        {
            self.online_terminal_at(id)
        }
        #[cfg(not(feature = "vault"))]
        {
            let _ = id;
            false
        }
    }

    /// 液位显示板读的储罐。
    fn gauge(&self, at: BlockPos) -> Option<BlockPos> {
        #[cfg(feature = "factory")]
        {
            self.gauge_target(at)
        }
        #[cfg(not(feature = "factory"))]
        {
            let _ = at;
            None
        }
    }

    pub(crate) fn tank_here(&self, at: BlockPos) -> bool {
        #[cfg(feature = "factory")]
        {
            self.is_tank_at(at)
        }
        #[cfg(not(feature = "factory"))]
        {
            let _ = at;
            false
        }
    }
}
