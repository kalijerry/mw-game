//! 单机阶段 3 挖掘请求规划：`silk_shape`/`auto_smelt` 替代标记、`area_work`（潜行降级 1×1）
//! 与 `vein_chain`（六邻域 BFS）额外目标请求拼装。

use super::{Action, Req, Tag, ACTIONS_ID};
use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_actions::BREAK_NO_DROP;
use mw_items::{ItemRegistry, ItemStack, ToolKind as ItemTool};
use mw_player::Hit;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, MiningTool, ToolKind as WorldTool};

/// 从物品堆读取对应的世界挖掘工具参数，非工具返回 `None`。
pub(crate) fn mining_tool_of(items: &ItemRegistry, stack: ItemStack) -> Option<MiningTool> {
    let spec = items.get(stack.item).tool?;
    let kind = match spec.kind {
        ItemTool::Pickaxe => WorldTool::Pickaxe,
        ItemTool::Axe => WorldTool::Axe,
        ItemTool::Shovel => WorldTool::Shovel,
        ItemTool::Shears => WorldTool::Shears,
    };
    Some(MiningTool {
        kind,
        tier: spec.tier,
        speed_pct: spec.speed_pct,
    })
}

impl VoxelGame {
    /// 拼装单机主格与附加范围/连锁挖掘请求，命中 `silk_shape`/`auto_smelt` 时改传 `BREAK_NO_DROP`。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn push_enchant_break_requests(
        &mut self,
        at: BlockPos,
        block: BlockId,
        tool: Option<ItemStack>,
        claimed: bool,
        creative: bool,
        sneak: bool,
        held_tool: Option<MiningTool>,
        items: Option<&ItemRegistry>,
        harvest: bool,
        requests: &mut Vec<Req>,
    ) {
        let replaces = !claimed
            && !creative
            && items.is_some_and(|reg| self.enchant_replaces_drop(block, tool, reg, harvest));
        let face = if claimed || replaces {
            BREAK_NO_DROP
        } else {
            0
        };
        requests.push(Req {
            action: Action::Break {
                pos: [at.x, at.y, at.z],
                face,
            },
            tag: Tag::Break {
                at,
                block,
                tool,
                face,
            },
        });
        if claimed || creative {
            return;
        }
        let Some(reg) = items else {
            return;
        };
        let hit_face = self.life.last_hit_face;
        let extras = self.enchant_extra_targets(at, block, hit_face, sneak, tool, reg);
        let mut valid_extras = Vec::new();
        let mut extra_replaces = Vec::new();
        for ep in extras {
            if let Some(eb) = self.dim.streamer.world().block(ep) {
                let ok = mw_world::can_harvest(self.registry.harvest(eb), held_tool);
                if self.enchant_replaces_drop(eb, tool, reg, ok) {
                    extra_replaces.push(ep);
                }
                valid_extras.push((ep, eb));
            }
        }
        if let Some(st) = self.dim.simulation.edit(ACTIONS_ID) {
            if replaces {
                st.actions.ench.replace_drops.insert(at);
            }
            st.actions.ench.last_extra_count = valid_extras.len();
            st.actions
                .ench
                .extra_targets
                .extend(valid_extras.iter().map(|&(ep, _)| ep));
            st.actions
                .ench
                .replace_drops
                .extend(extra_replaces.iter().copied());
        }
        for (ep, eb) in valid_extras {
            let eface = if extra_replaces.contains(&ep) {
                BREAK_NO_DROP
            } else {
                0
            };
            requests.push(Req {
                action: Action::Break {
                    pos: [ep.x, ep.y, ep.z],
                    face: eface,
                },
                tag: Tag::Break {
                    at: ep,
                    block: eb,
                    tool,
                    face: eface,
                },
            });
        }
    }

    /// 联机挖掘时主格之外要一起挖的格子：按主手工具的范围或连锁铭刻算。
    pub(crate) fn remote_extra_breaks(
        &self,
        at: BlockPos,
        block: BlockId,
        target: Option<Hit>,
        sneak: bool,
        survival: Option<&Survival<'_>>,
    ) -> Vec<BlockPos> {
        let Some(s) = survival.filter(|s| s.mode == Mode::Survival) else {
            return Vec::new();
        };
        let face = target
            .and_then(|h| crate::game_edit::face_of(h.normal))
            .unwrap_or(0);
        self.enchant_extra_targets(at, block, face, sneak, s.inv.held(), s.items)
    }
}
