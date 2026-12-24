//! 调用方挂载的自定义玩法包在联机局里认得的内容：本机只据此决定发哪条现成命令，
//! 回调在服务端（`mw_packs::server`）。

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
}
