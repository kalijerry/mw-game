//! 联机准星：本机没有容器和机器的状态，记下在看哪一格，由连接那边向服务端问，回来的内容
//! 供信息卡用，不开窗。

use crate::game::VoxelGame;
#[cfg(feature = "factory")]
use mw_world::BlockRegistry;
use mw_world::{BlockId, BlockPos};

/// 没有窗口、状态只在准星上说明的方块：母线、出线间隔、变流柜、逆变站和线路开关。
/// 试玩自查据此不要求它们开窗。
#[cfg(feature = "factory")]
pub fn is_status_only(name: &str) -> bool {
    [
        "busbar",
        "line_bay",
        "rectifier_",
        "frequency_drive",
        "central_inverter",
        "grid_switch",
        "zone_breaker",
    ]
    .iter()
    .any(|k| name.contains(k))
}

/// 准星问到了哪一步。
#[derive(Default)]
pub(crate) struct Looked {
    /// 上一帧指着、想知道里面有什么的箱子或熔炉。
    pub(crate) chest: Option<BlockPos>,
    /// 上一帧指着的机器或储罐。
    #[cfg(feature = "factory")]
    machine: Option<BlockPos>,
    /// 最近一次问回来的机器或储罐内容。
    #[cfg(feature = "factory")]
    pub(crate) content: Option<(BlockPos, Content)>,
    /// 最近一次问回来、贴着读数件的格子；机器另带存量。
    #[cfg(feature = "factory")]
    pub(crate) readout: Option<Readout>,
}

/// 贴着读数件的格子和服务端给的机器存量（现量、容量）。
#[cfg(feature = "factory")]
pub(crate) type Readout = (BlockPos, Option<(u32, u32)>);

/// 从面件设置行里认出读数件。
#[cfg(feature = "factory")]
fn readout_of(pos: BlockPos, lines: &[String]) -> Option<Readout> {
    use mw_factory_host::{parse_cover, CoverWant, COVER_STOCK};
    let on =
        |l: &String| parse_cover(l).is_some_and(|c| matches!(c.want, Some(CoverWant::Readout)));
    lines.iter().any(on).then(|| {
        let stock = lines.iter().find_map(|l| l.strip_prefix(COVER_STOCK));
        let pair = stock.and_then(|s| s.split_once(' '));
        (
            pos,
            pair.and_then(|(v, c)| Some((v.parse().ok()?, c.parse().ok()?))),
        )
    })
}

/// 问回来的窗口内容。
#[cfg(feature = "factory")]
pub(crate) enum Content {
    Machine(Box<mw_factory_host::MachineWindow>),
    Tank(mw_factory_host::TankWindow),
    Storage(mw_factory_host::StorageCard),
    Line(mw_factory_host::LineCard),
    Quarry(mw_factory_host::QuarryCard),
    Probe(mw_factory_host::ProbeCard),
    /// 库网方块的接网状况。
    #[cfg(feature = "vault")]
    Vault(Vec<String>),
    Cooling(mw_factory_host::CoolingCard),
    Grid(mw_factory_host::GridCard),
    Switch(mw_factory_host::SwitchCard),
    #[cfg(feature = "farm")]
    Farm(mw_mod_farm::host::FarmCard),
}

impl VoxelGame {
    /// 联机时记下这一格要问什么；单机什么也不做。
    pub(crate) fn want_looked(&mut self, pos: BlockPos, block: BlockId) {
        if self.remote_life.is_none() {
            return;
        }
        let kind = self.window_block(pos).unwrap_or(block);
        let furnaces = &self.dim.simulation.state().base.furnaces;
        let boxed = self.chests().size_of(kind).is_some()
            || furnaces.is_furnace(self.dim.streamer.world(), pos);
        #[cfg(feature = "factory")]
        // 箱子也问：面件装没装读数件只有这条查询带得回来。
        let machine = boxed
            || self.registry.is_usable(block)
            || self.site_here(block)
            || self.tank_here(pos)
            || self.farm_here(block)
            || self.vault_part(block)
            || self.fluid_pipe_here(block)
            // 采石机也不能右键，深部缺设备时要在准星上说明。
            || self.registry().def(block).is_some_and(|d| {
                d.name.starts_with("base:quarry") || d.name == "base:mine_probe"
            })
            // 母线、出线间隔、变流柜和逆变站不能右键，状态要在准星上说明。
            || self.registry().def(block).is_some_and(|d| is_status_only(&d.name));
        if let Some(life) = self.remote_life.as_mut() {
            life.looked.chest = boxed.then_some(pos);
            #[cfg(feature = "factory")]
            {
                life.looked.machine = machine.then_some(pos);
            }
        }
    }

    /// 装下服务端回的箱子或熔炉内容；解不开就保持原样。
    pub fn install_looked_box(&mut self, pos: BlockPos, data: &[u8]) {
        let furnaces = &self.dim.simulation.state().base.furnaces;
        let _ = if furnaces.is_furnace(self.dim.streamer.world(), pos) {
            self.install_remote_furnace(pos, data)
        } else {
            self.install_remote_chest(pos, data)
        };
    }

    /// 取走上一帧准星指着的箱子或熔炉。
    pub fn take_looked_chest(&mut self) -> Option<BlockPos> {
        self.remote_life.as_mut()?.looked.chest.take()
    }
}

#[cfg(feature = "factory")]
impl VoxelGame {
    /// 取走上一帧准星指着的机器或储罐。
    pub fn take_looked_machine(&mut self) -> Option<BlockPos> {
        self.remote_life.as_mut()?.looked.machine.take()
    }

    /// 装下服务端回的 `pos` 处窗口内容；不是机器也不是储罐就清掉。
    pub fn install_looked_machine(&mut self, pos: BlockPos, data: Option<&[u8]>) {
        use mw_factory_host::ProbeCard;
        use mw_factory_host::{
            CoolingCard, GridCard, LineCard, MachineWindow, PipeWindow, QuarryCard, StorageCard,
            SwitchCard, TankWindow,
        };
        let split = data.and_then(|d| PipeWindow::split_covers(d).ok());
        let readout = split.as_ref().and_then(|(lines, _)| readout_of(pos, lines));
        let inner = data.map(|d| split.map_or(d, |(_, inner)| inner));
        let content = inner.and_then(|d| {
            #[cfg(feature = "vault")]
            if let Some(lines) = mw_vault_host::decode_status(d) {
                return Some(Content::Vault(lines));
            }
            if TankWindow::is_tank(d) {
                return TankWindow::decode(d).ok().map(Content::Tank);
            }
            #[cfg(feature = "farm")]
            if mw_mod_farm::host::FarmCard::is_farm_card(d) {
                return mw_mod_farm::host::FarmCard::decode(d).map(Content::Farm);
            }
            if StorageCard::is_storage(d) {
                return StorageCard::decode(d).ok().map(Content::Storage);
            }
            if LineCard::is_line(d) {
                return LineCard::decode(d).ok().map(Content::Line);
            }
            if QuarryCard::is_quarry(d) {
                return QuarryCard::decode(d).ok().map(Content::Quarry);
            }
            if CoolingCard::is_cooling(d) {
                return CoolingCard::decode(d).ok().map(Content::Cooling);
            }
            if GridCard::is_grid(d) {
                return GridCard::decode(d).ok().map(Content::Grid);
            }
            if SwitchCard::is_switch(d) {
                return SwitchCard::decode(d).ok().map(Content::Switch);
            }
            if ProbeCard::is_probe(d) {
                return ProbeCard::decode(d).ok().map(Content::Probe);
            }
            let machine = MachineWindow::decode(d).ok()?;
            Some(Content::Machine(Box::new(machine)))
        });
        if let Some(life) = self.remote_life.as_mut() {
            life.looked.content = content.map(|c| (pos, c));
            life.looked.readout = readout;
        }
    }

    /// 联机时问回来的 `pos` 处内容。
    pub(crate) fn looked_content(&self, pos: BlockPos) -> Option<&Content> {
        let (at, content) = self.remote_life.as_ref()?.looked.content.as_ref()?;
        (*at == pos).then_some(content)
    }
}

#[cfg(feature = "factory")]
impl VoxelGame {
    /// 这种方块是不是库网的一部分（线缆、控制核或设备）。
    fn vault_part(&self, block: BlockId) -> bool {
        #[cfg(feature = "vault")]
        {
            let def = self.registry.def(block);
            def.is_some_and(|d| mw_vault_host::role_of(&d.name).is_some())
        }
        #[cfg(not(feature = "vault"))]
        {
            let _ = block;
            false
        }
    }

    /// 服务端回的库网接网状况，一句一行。
    #[cfg(feature = "vault")]
    pub(crate) fn vault_look_lines(&self, pos: BlockPos) -> Vec<crate::look_extra::LookLine> {
        let Some(Content::Vault(lines)) = self.looked_content(pos) else {
            return Vec::new();
        };
        let brief = |l: &String| crate::look_extra::LookLine::brief(l.clone());
        lines.iter().map(brief).collect()
    }

    /// 这种方块是不是要向服务端问农田读数的耕地或作物。
    fn farm_here(&self, block: BlockId) -> bool {
        #[cfg(feature = "farm")]
        {
            use mw_mod_farm::host::{crop_stage_of, FARMLAND_BLOCK};
            let def = self.registry.def(block);
            def.is_some_and(|d| d.name == FARMLAND_BLOCK || crop_stage_of(&d.name).is_some())
        }
        #[cfg(not(feature = "farm"))]
        {
            let _ = block;
            false
        }
    }

    /// 联机时服务端回的农田读数行；单机由农耕玩法包自己给。
    #[cfg(feature = "farm")]
    pub(crate) fn remote_farm_lines(
        &self,
        pos: BlockPos,
        id: &str,
    ) -> Vec<crate::look_extra::LookLine> {
        let Some(Content::Farm(c)) = self.looked_content(pos) else {
            return Vec::new();
        };
        mw_pack_view::farm_lines(&c.cell, c.crop, id, c.traits)
    }
}

/// 这段查询回复是不是只给信息卡、没有窗口的内容（储能柜、线路开关）：
/// 右键这类方块要当作“使用”，不能当成开窗。
#[cfg(feature = "factory")]
pub fn is_look_only(data: &[u8]) -> bool {
    #[cfg(feature = "vault")]
    if mw_vault_host::decode_status(data).is_some() {
        return true;
    }
    mw_factory_host::StorageCard::is_storage(data) || mw_factory_host::SwitchCard::is_switch(data)
}
