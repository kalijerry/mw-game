//! 调用方挂载的自定义玩法包在联机局里认得的内容：本机只据此决定发哪条现成命令，
//! 回调在服务端（`mw_packs::server`）。

use super::open::WindowAsk;
use super::RemoteCmd;
use crate::game_edit::face_of;
use crate::pack::GameplayPack;
use crate::VoxelGame;
use mw_player::{FrameInput, FrameOutput as PlayerOutput, UseAction};
use mw_world::{BlockId, BlockPos, BlockRegistry, Registry};
use std::collections::BTreeSet;

/// 自定义包的生物种类与方块。
#[derive(Default)]
pub(crate) struct Custom {
    /// 挂了至少一个自定义包。
    loaded: bool,
    kinds: BTreeSet<&'static str>,
    blocks: BTreeSet<BlockId>,
}

/// 清单不属于内置包的就是调用方自己的包。
pub(crate) fn is_custom(pack: &dyn GameplayPack) -> bool {
    pack.manifest()
        .is_some_and(|m| mw_packs::builtin().get(m.id).is_none())
}

impl Custom {
    pub(super) fn gather(
        packs: &[Box<dyn GameplayPack>],
        registry: &Registry,
    ) -> Result<Self, String> {
        let mut own = Self::default();
        let mut declared = Registry::new();
        for pack in packs.iter().filter(|p| is_custom(p.as_ref())) {
            own.loaded = true;
            own.kinds
                .extend(pack.register_actors().iter().map(|a| a.kind));
            pack.register_blocks(&mut declared)?;
        }
        own.blocks = (1..declared.len() as u32)
            .filter_map(|i| registry.lookup(&declared.def(BlockId(i))?.name))
            .collect();
        Ok(own)
    }
}

impl VoxelGame {
    /// `kind` 是不是自定义包的生物种类。
    pub(super) fn custom_kind(&self, kind: &str) -> bool {
        self.remote_edits
            .as_ref()
            .is_some_and(|e| e.custom.kinds.contains(kind))
    }

    /// 没有别的去处时右键自定义方块：发主手使用命令交给服务端的包。拿着方块能贴着放时
    /// 走放置，那条命令服务端同样先问包。返回这次右键是否已有去处。
    pub(crate) fn pick_custom_use(&mut self, input: &FrameInput, out: &PlayerOutput) -> bool {
        if matches!(out.action, Some(UseAction::Place(_))) {
            return false;
        }
        if !input.use_pressed && out.action.is_none() {
            return false;
        }
        let Some(hit) = out.target else {
            return false;
        };
        let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let custom = self.block(at).is_some_and(|id| {
            self.remote_edits
                .as_ref()
                .is_some_and(|e| e.custom.blocks.contains(&id))
        });
        if !custom {
            return false;
        }
        if let Some(face) = face_of(hit.normal).filter(|_| input.use_pressed) {
            let pos = [at.x, at.y, at.z];
            self.push_remote_use(RemoteCmd::UseBlock { pos, face });
        }
        true
    }

    /// 没别处接走的右键内置方块，在单机会问玩法包的两种情况下交给服务端的包：点着可使用的
    /// 方块而没有窗口要开；手里没有可放置的方块（空手或拿着非方块物品）点任意方块。
    /// 这一帧已经排了别的使用命令就不发。
    pub(crate) fn pick_custom_plain_use(
        &mut self,
        input: &FrameInput,
        out: &PlayerOutput,
        ask: &WindowAsk,
        empty_hand: bool,
    ) {
        let idle = self
            .remote_edits
            .as_ref()
            .is_some_and(|e| e.custom.loaded && e.sync.uses.is_empty());
        let Some(hit) = out.target.filter(|_| idle && input.use_pressed) else {
            return;
        };
        let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        let wanted = match out.action {
            Some(UseAction::Use(_)) => !self.opens_on_use(at, ask),
            None => empty_hand,
            Some(UseAction::Place(_)) => false,
        };
        if let Some(face) = face_of(hit.normal).filter(|_| wanted) {
            let pos = [at.x, at.y, at.z];
            self.push_remote_use(RemoteCmd::UseBlock { pos, face });
        }
    }

    /// 右键这个可使用的方块会不会开窗口。机器窗口本机认不全，由服务端再挡一次。
    fn opens_on_use(&self, at: BlockPos, ask: &WindowAsk) -> bool {
        let windows = [ask.chest, ask.furnace, ask.tank, ask.vault];
        if ask.bench || windows.iter().any(Option::is_some) {
            return true;
        }
        #[cfg(feature = "factory")]
        if self.factory_window_target(at).is_some() {
            return true;
        }
        self.block(at)
            .and_then(|b| self.registry.def(b))
            .is_some_and(|d| {
                use mw_actions::enchant::{station_block, EnchantStation};
                [
                    EnchantStation::InscriptionTable,
                    EnchantStation::FusionForge,
                    EnchantStation::DisenchantBasin,
                ]
                .into_iter()
                .any(|kind| d.name == station_block(kind))
            })
    }
}
