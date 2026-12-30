//! 单机 `player.json` v2 的外层：模式名加一份统一的玩家物品。
//!
//! 内层沿用 [`player_to_json`]。读取旧版 v1（含 `survival` 与 `creative` 两份）时，
//! **以生存那份为准**，保留其全部槽位、选中格、锁定格与光标；创造那份里的物品按生存背包自身
//! 堆叠上限尝试放入剩余空位或同类未满堆，放不下或多余的物品直接丢弃。模式名是否合法由调用方判断。

use super::{from_json, player_from_json, player_to_json, to_json};
use crate::{BoundChest, Inventory, ItemRegistry, ItemStack, PlayerInv, PlayerProgress};
use serde_json::{json, Value};

/// 外层读取失败的原因。
#[derive(Debug, PartialEq, Eq)]
pub enum PlayerFileError {
    /// 不是合法 JSON，或内层物品无法还原。
    Corrupt(String),
    /// 缺少必需字段，附字段名。
    MissingField(String),
    /// 当前物品表缺少的稳定物品键。
    MissingItem(String),
}

fn put_legacy_stack(
    reg: &ItemRegistry,
    inv: &mut Inventory,
    mut stack: ItemStack,
    factor: u32,
) -> Option<ItemStack> {
    let base = reg.get(stack.item).max_stack;
    let scale = if base == 1 { 1 } else { factor };
    let cap = base.saturating_mul(scale).max(1);
    for i in 0..inv.len() {
        if stack.count == 0 {
            break;
        }
        if let Some(s) = inv.get(i) {
            if s.same_kind(&stack) && s.count < cap {
                let moved = (cap - s.count).min(stack.count);
                inv.set(i, Some(s.with_count(s.count + moved)));
                stack.count -= moved;
            }
        }
    }
    for i in 0..inv.len() {
        if stack.count == 0 {
            break;
        }
        if inv.get(i).is_none() {
            let moved = cap.min(stack.count);
            inv.set(i, Some(stack.with_count(moved)));
            stack.count -= moved;
        }
    }
    (stack.count > 0).then_some(stack)
}

/// 合并旧双背包存档：**以 `survival` 为准**保留全部格位、选中格、锁定格与光标；
/// `creative` 中的非空物品按 `survival` 自身堆叠上限试放入空位/同类未满堆，放不下的丢弃。
/// 不修改 [`ItemRegistry`] 的全局堆叠倍数。
pub fn merge_legacy_creative(
    reg: &ItemRegistry,
    mut survival: PlayerInv,
    creative: &PlayerInv,
) -> PlayerInv {
    let factor = survival.stack_factor(reg);
    for stack in creative.saved_stacks() {
        let packable = reg.get(stack.item).expand.is_none();
        let rest = if packable && survival.pack.count(stack.item) > 0 {
            put_legacy_stack(reg, &mut survival.pack, stack, factor)
        } else {
            Some(stack)
        };
        let Some(rest) = rest else { continue };
        let Some(rest) = put_legacy_stack(reg, &mut survival.inv, rest, factor) else {
            continue;
        };
        if packable {
            let _ = put_legacy_stack(reg, &mut survival.pack, rest, factor);
        }
    }
    survival
}

/// 编码外层。`mode` 是当前模式的稳定名字。
pub fn player_file_to_json(reg: &ItemRegistry, mode: &str, inv: &PlayerInv) -> String {
    player_file_with_progress_to_json(reg, mode, inv, PlayerProgress::default())
}

/// 编码外层并按需写入可选的 [`PlayerProgress`]（全零时省略以保持紧凑格式）。
pub fn player_file_with_progress_to_json(
    reg: &ItemRegistry,
    mode: &str,
    inv: &PlayerInv,
    progress: PlayerProgress,
) -> String {
    player_file_with_bound_to_json(reg, mode, inv, progress, &BoundChest::default())
}

/// 编码外层并按需写入可选的 [`PlayerProgress`] 与 [`BoundChest`]（默认空值时省略字段）。
pub fn player_file_with_bound_to_json(
    reg: &ItemRegistry,
    mode: &str,
    inv: &PlayerInv,
    progress: PlayerProgress,
    bound: &BoundChest,
) -> String {
    let mut obj = json!({
        "version": 2,
        "mode": mode,
        "inv": player_to_json(reg, inv),
    });
    if !progress.is_default() {
        obj["progress"] = serde_json::to_value(progress).expect("玩家历练进度可序列化");
    }
    if !bound.is_empty() {
        obj["bound_chest"] = Value::String(to_json(reg, bound.inventory()));
    }
    obj.to_string()
}

/// 解码外层，返回模式名与统一背包（兼容旧版 v1 双背包，以生存那份为准）。
pub fn player_file_from_json(
    reg: &ItemRegistry,
    text: &str,
) -> Result<(String, PlayerInv), PlayerFileError> {
    let (mode, inv, _) = player_file_with_progress_from_json(reg, text)?;
    Ok((mode, inv))
}

/// 解码外层并返回可选的 [`PlayerProgress`]（旧档无 `progress` 字段时读作全零）。
/// 兼容旧版 v1（`survival` + `creative`）：以 `survival` 为准，放不下的 `creative` 物品丢弃。
pub fn player_file_with_progress_from_json(
    reg: &ItemRegistry,
    text: &str,
) -> Result<(String, PlayerInv, PlayerProgress), PlayerFileError> {
    let (mode, inv, progress, _) = player_file_with_bound_from_json(reg, text)?;
    Ok((mode, inv, progress))
}

/// 解码外层并返回可选的 [`PlayerProgress`] 与 [`BoundChest`]（旧档缺失时读作默认空值）。
pub fn player_file_with_bound_from_json(
    reg: &ItemRegistry,
    text: &str,
) -> Result<(String, PlayerInv, PlayerProgress, BoundChest), PlayerFileError> {
    let v: Value =
        serde_json::from_str(text).map_err(|e| PlayerFileError::Corrupt(e.to_string()))?;
    let field = |name: &str| {
        v[name]
            .as_str()
            .ok_or_else(|| PlayerFileError::MissingField(name.to_owned()))
    };
    let mode = field("mode")?.to_owned();
    let load = |name: &str| {
        let raw = field(name)?;
        player_from_json(reg, raw).map_err(|e| {
            missing_item(raw, reg).map_or_else(
                || PlayerFileError::Corrupt(e.to_string()),
                PlayerFileError::MissingItem,
            )
        })
    };
    let inv = if v.get("inv").is_some() {
        load("inv")?
    } else {
        // 旧版 v1 双背包：以生存那份为准，创造那份试放进剩余空位，放不下的丢弃。
        let survival = load("survival")?;
        let creative = if v.get("creative").is_some() {
            load("creative")?
        } else {
            PlayerInv::new()
        };
        merge_legacy_creative(reg, survival, &creative)
    };
    let progress = match v.get("progress") {
        None | Some(Value::Null) => PlayerProgress::default(),
        Some(raw) => serde_json::from_value(raw.clone())
            .map_err(|e| PlayerFileError::Corrupt(e.to_string()))?,
    };
    let bound = match v.get("bound_chest") {
        None | Some(Value::Null) => BoundChest::default(),
        Some(raw) => {
            let text = raw
                .as_str()
                .ok_or_else(|| PlayerFileError::Corrupt("bound_chest 字段不是文本".into()))?;
            let inv = from_json(reg, text).map_err(|e| {
                missing_inv_item(text, reg).map_or_else(
                    || PlayerFileError::Corrupt(e.to_string()),
                    PlayerFileError::MissingItem,
                )
            })?;
            let bound = BoundChest(inv);
            bound
                .validate(reg)
                .map_err(|e| PlayerFileError::Corrupt(e.to_string()))?;
            bound
        }
    };
    Ok((mode, inv, progress, bound))
}

fn missing_inv_item(raw: &str, items: &ItemRegistry) -> Option<String> {
    let data: Value = serde_json::from_str(raw).ok()?;
    let slots = data["slots"].as_array()?;
    for key in slots.iter().filter_map(|slot| slot["item"].as_str()) {
        if items.id(key).is_none() {
            return Some(key.to_owned());
        }
    }
    None
}

// 只在反序列化失败时检查实际槽位，避免解析或匹配底层错误文案。
fn missing_item(raw: &str, items: &ItemRegistry) -> Option<String> {
    let data: Value = serde_json::from_str(raw).ok()?;
    for section in [
        "inv", "upgrades", "back", "pack", "off", "trinkets", "armor",
    ] {
        let Some(slots) = data[section]["slots"].as_array() else {
            continue;
        };
        for key in slots.iter().filter_map(|slot| slot["item"].as_str()) {
            if items.id(key).is_none() {
                return Some(key.to_owned());
            }
        }
    }
    None
}
