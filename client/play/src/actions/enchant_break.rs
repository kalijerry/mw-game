//! 单机阶段 3 工具铭刻采掘接线：`area_work`（潜行降级 1×1）、`vein_chain`、
//! `auto_smelt`（含 `MoltenMagnet` 直收与掉落回退）、`silk_shape`、`fortune_ore`、
//! `unbreaking`、`dig_mend`、`curse_overheat`、`curse_greed` 与 `ArtisanBeat`。

use crate::game::VoxelGame;
use mw_actions::enchant::is_vein_target;
use mw_items::enchant::{area_work_offsets, vein_chain_bfs};
use mw_items::enchant_stats::tool_enchant_state;
use mw_items::{ItemRegistry, ItemStack};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Coord};

impl VoxelGame {
    /// 计算 `area_work`（潜行降级 1×1）与 `vein_chain`（六邻域 BFS）额外目标格。
    pub(crate) fn enchant_extra_targets(
        &self,
        origin: BlockPos,
        origin_block: BlockId,
        face: u8,
        sneaking: bool,
        held: Option<ItemStack>,
        items: &ItemRegistry,
    ) -> Vec<BlockPos> {
        let Some(stack) = held else {
            return Vec::new();
        };
        let rt = self.enchant_runtime();
        let (tool_mod, _, active, _) = tool_enchant_state(items, stack, rt.tool.unstable_suspended);
        if !active {
            return Vec::new();
        }
        if tool_mod.area_work_level > 0 {
            return area_work_offsets(tool_mod.area_work_level, face, sneaking)
                .into_iter()
                .filter(|d| *d != [0, 0, 0])
                .map(|d| origin.offset(d))
                .collect();
        }
        if tool_mod.vein_chain_limit > 0 {
            let name = self
                .registry
                .def(origin_block)
                .map(|d| d.name.as_str())
                .unwrap_or("");
            if !is_vein_target(name) {
                return Vec::new();
            }
            let world = self.dim.streamer.world();
            let to_bp = |p: [i64; 3]| BlockPos::new(p[0] as Coord, p[1] as Coord, p[2] as Coord);
            let start = [origin.x, origin.y, origin.z].map(i64::from);
            return vein_chain_bfs(start, tool_mod.vein_chain_limit, |p| {
                world.block(to_bp(p)) == Some(origin_block)
            })
            .into_iter()
            .skip(1)
            .map(to_bp)
            .collect();
        }
        Vec::new()
    }
}
