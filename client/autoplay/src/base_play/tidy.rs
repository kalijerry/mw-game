//! 纯底座安全背包清理与搭桥垫脚方块选择。

use crate::bot::{Bot, Stuck};
use mw_play::Action;

/// 必须保留、清理背包时绝不可丢弃的物品键。
const KEEP_KEYS: &[&str] = &[
    "deep_crystal",
    "crystal_pick",
    "crystal_sword",
    "crystal_helmet",
    "crystal_chestplate",
    "crystal_leggings",
    "crystal_boots",
    "rift_stone",
    "rift_igniter",
    "cinder_shard",
    "rift_dust",
    "sanctum_locator",
    "sanctum_key",
    "sanctum_trophy",
    "iron_pick",
    "iron_sword",
    "iron_ingot",
    "workbench",
    "furnace",
    "torch",
    "bed",
    "berry",
    "plank",
    "stick",
    "coal",
    "charcoal",
];

/// 安全的纯底座腾背包：丢弃多余杂石/泥土，绝不丢弃工具、主线材料、垫脚基石与食物。
pub(crate) fn safe_tidy(bot: &mut Bot) {
    let free_slots = bot.inv.inv.slots().iter().filter(|s| s.is_none()).count();
    if free_slots >= 6 {
        return;
    }
    let junk = [
        "dirt",
        "gravel",
        "sand",
        "red_sand",
        "leaves",
        "grass",
        "clay",
        "sandstone",
        "limestone",
        "deep_stone",
        "cobble",
    ];
    for key in junk {
        let keep_one = matches!(key, "cobble" | "deep_stone");
        while bot.inv.inv.slots().iter().filter(|s| s.is_none()).count() < 8 {
            let total = bot.have(key);
            if total == 0 || (keep_one && total <= 128) {
                break;
            }
            let Some(slot) = bot.slot_of(key) else { break };
            if bot.hold_slot(slot).is_err() {
                break;
            }
            let count = bot.inv.held().map_or(0, |s| s.count);
            if count == 0 {
                break;
            }
            let aim = bot.game.throw_aim();
            let _ = bot.click(Action::Throw {
                from: mw_play::FROM_HELD,
                count,
                aim,
            });
        }
    }
    // 兜底：仍满则丢最末一格非保留物。
    for slot in (0..bot.inv.inv.slots().len()).rev() {
        if bot.inv.inv.slots().iter().filter(|s| s.is_none()).count() >= 4 {
            break;
        }
        let Some(st) = bot.inv.inv.get(slot) else {
            continue;
        };
        let key = bot.items.get(st.item).key.clone();
        if KEEP_KEYS.contains(&key.as_str()) || bot.items.get(st.item).tool.is_some() {
            continue;
        }
        let count = st.count;
        if bot.hold_slot(slot).is_ok() {
            let aim = bot.game.throw_aim();
            let _ = bot.click(Action::Throw {
                from: mw_play::FROM_HELD,
                count,
                aim,
            });
        }
    }
}

/// 若手里有足够的垫脚方块（`cobble`、`deep_stone`、`stone`、`dirt`），切到手上并返回键名；绝不使用 `rift_stone`。
pub(crate) fn hold_bridge_block(bot: &mut Bot) -> Result<String, Stuck> {
    for k in ["cobble", "deep_stone", "stone", "dirt"] {
        if bot.have(k) > 0 && bot.hold(k).is_ok() {
            return Ok(k.to_owned());
        }
    }
    Err("没有可用的搭桥垫脚方块".into())
}

impl Bot {
    /// 按采集门槛挑选合适工具：挖低阶方块（`min_tier < 2`）优先用低阶（≥1 级，如石镐/铜镐），避免在圆石/深岩上消耗铁镐与深晶镐。
    pub(crate) fn fit_tool(
        &self,
        kind: mw_world::ToolKind,
        min_tier: u8,
    ) -> Option<(usize, mw_world::MiningTool)> {
        if min_tier >= 2 {
            return self.best_tool(kind);
        }
        let want = min_tier.max(1);
        let picked = self
            .inv
            .inv
            .slots()
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((i, self.items.get(s.as_ref()?.item).tool?)))
            .filter(|(_, t)| crate::know::same_kind(t.kind, kind) && t.tier >= want)
            .min_by_key(|(_, t)| (t.tier, std::cmp::Reverse(t.speed_pct)))
            .map(|(i, t)| {
                (
                    i,
                    mw_world::MiningTool {
                        kind,
                        tier: t.tier,
                        speed_pct: t.speed_pct,
                    },
                )
            });
        picked.or_else(|| self.best_tool(kind))
    }
}
