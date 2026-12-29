//! 篝火直烤、浇灭/复燃与信号炊烟规则。
//!
//! 保留 [`crate::campfire`] 的全部火焰认矿规则；本模块仅补充纯整数直烤挂位（最多 4 份，
//! 免燃料、按游戏时间推进、烤熟弹出）、水桶/铁铲浇灭与引燃器复燃判定，以及下方垫干草捆
//! 时的炊烟高度规则。

use crate::camping::HAY_BALE;

/// 篝火最多同时直烤的食物份数。
pub const CAMPFIRE_COOK_SLOTS: usize = 4;
/// 篝火直烤单份食物所需游戏毫秒。
pub const CAMPFIRE_COOK_MS: u64 = 15_000;
/// 普通篝火炊烟高度（格）。
pub const SMOKE_HEIGHT_NORMAL: u32 = 10;
/// 下方垫干草捆时信号篝火的炊烟高度（格）。
pub const SMOKE_HEIGHT_SIGNAL: u32 = 24;
/// 复燃熄灭篝火的引燃器物品键。
pub const FIRE_STARTER: &str = "fire_starter";

/// 右键篝火时对火态的切换意图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CampfireToggle {
    /// 浇灭点燃中的篝火；`wear_tool` 表示消耗一次工具耐久（铲类）。
    Extinguish {
        /// 是否消耗手持铲类耐久。
        wear_tool: bool,
    },
    /// 复燃已熄灭的篝火。
    Relight,
}

/// 判断手持物品右键当前篝火是否应切换燃/熄状态。
pub fn toggle_action(is_lit: bool, item_key: &str) -> Option<CampfireToggle> {
    let bare = item_key.strip_prefix("base:").unwrap_or(item_key);
    if is_lit {
        if bare == "bucket_water" {
            return Some(CampfireToggle::Extinguish { wear_tool: false });
        }
        if bare.ends_with("_shovel") || bare == "shovel" {
            return Some(CampfireToggle::Extinguish { wear_tool: true });
        }
        None
    } else if bare == FIRE_STARTER {
        Some(CampfireToggle::Relight)
    } else {
        None
    }
}

/// 篝火免燃料直烤映射：返回烤熟后的纯底座物品键；不可直烤返回 `None`。
pub fn cook_output(item_key: &str) -> Option<&'static str> {
    let bare = item_key.strip_prefix("base:").unwrap_or(item_key);
    match bare {
        "raw_fish" => Some("cooked_fish"),
        "raw_meat" | "raw_beef" | "raw_pork" | "raw_chicken" | "raw_mutton" | "raw_rabbit"
        | "raw_venison" => Some("roast_meat"),
        _ => None,
    }
}

/// 判断篝火正下方方块是否为信号干草捆。
pub fn is_signal_smoke_base(below_block: &str) -> bool {
    below_block == HAY_BALE
}

/// 按正下方方块计算篝火炊烟高度（格）。
pub fn smoke_height(below_block: &str) -> u32 {
    if is_signal_smoke_base(below_block) {
        SMOKE_HEIGHT_SIGNAL
    } else {
        SMOKE_HEIGHT_NORMAL
    }
}

/// 篝火上的单个直烤食物挂位。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CampfireCookSlot {
    /// 烤前原料物品键。
    pub input: String,
    /// 烤熟后产出物品键。
    pub output: String,
    /// 已烤制的游戏毫秒。
    pub elapsed_ms: u64,
    /// 完成所需游戏毫秒。
    pub duration_ms: u64,
}

/// 一堆篝火的直烤挂位集合（最多 [`CAMPFIRE_COOK_SLOTS`] 份）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CampfireCook {
    slots: Vec<CampfireCookSlot>,
}

impl CampfireCook {
    /// 当前挂着的食物数量。
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// 是否没有任何挂烤食物。
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// 只读查看全部挂烤食物。
    pub fn slots(&self) -> &[CampfireCookSlot] {
        &self.slots
    }

    /// 放上一份可直烤生食；已满 4 份或不可直烤返回 `false`。
    pub fn push(&mut self, item_key: &str) -> bool {
        if self.slots.len() >= CAMPFIRE_COOK_SLOTS {
            return false;
        }
        let Some(output) = cook_output(item_key) else {
            return false;
        };
        let bare = item_key.strip_prefix("base:").unwrap_or(item_key);
        self.slots.push(CampfireCookSlot {
            input: bare.to_owned(),
            output: output.to_owned(),
            elapsed_ms: 0,
            duration_ms: CAMPFIRE_COOK_MS,
        });
        true
    }

    /// 按游戏时间增量 `dt_ms` 推进全部挂位，返回本次烤熟弹出的熟食键。
    pub fn advance(&mut self, dt_ms: u64) -> Vec<String> {
        let mut popped = Vec::new();
        let mut kept = Vec::with_capacity(self.slots.len());
        for mut slot in std::mem::take(&mut self.slots) {
            slot.elapsed_ms = slot.elapsed_ms.saturating_add(dt_ms);
            if slot.elapsed_ms >= slot.duration_ms {
                popped.push(slot.output);
            } else {
                kept.push(slot);
            }
        }
        self.slots = kept;
        popped
    }

    /// 拆毁篝火时弹出全部未烤熟原料。
    pub fn take_all(&mut self) -> Vec<String> {
        std::mem::take(&mut self.slots)
            .into_iter()
            .map(|s| s.input)
            .collect()
    }

    /// 写入紧凑字节编码（供可选存档域使用）。
    pub fn encode_into(&self, out: &mut Vec<u8>) {
        out.push(self.slots.len() as u8);
        for slot in &self.slots {
            put_str(out, &slot.input);
            put_str(out, &slot.output);
            out.extend(slot.elapsed_ms.to_le_bytes());
            out.extend(slot.duration_ms.to_le_bytes());
        }
    }

    /// 从字节切片解码一份直烤挂位集合。
    pub fn decode_from(buf: &mut &[u8]) -> Result<Self, &'static str> {
        let count = take_u8(buf)? as usize;
        if count > CAMPFIRE_COOK_SLOTS {
            return Err("篝火烤位超过上限");
        }
        let mut slots = Vec::with_capacity(count);
        for _ in 0..count {
            let input = take_str(buf)?;
            let output = take_str(buf)?;
            let elapsed_ms = take_u64(buf)?;
            let duration_ms = take_u64(buf)?;
            slots.push(CampfireCookSlot {
                input,
                output,
                elapsed_ms,
                duration_ms,
            });
        }
        Ok(Self { slots })
    }
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    out.extend((bytes.len() as u16).to_le_bytes());
    out.extend(bytes);
}

fn take_u8(buf: &mut &[u8]) -> Result<u8, &'static str> {
    let (&b, rest) = buf.split_first().ok_or("长度不足")?;
    *buf = rest;
    Ok(b)
}

fn take_u64(buf: &mut &[u8]) -> Result<u64, &'static str> {
    if buf.len() < 8 {
        return Err("长度不足");
    }
    let (head, rest) = buf.split_at(8);
    *buf = rest;
    Ok(u64::from_le_bytes(head.try_into().map_err(|_| "长度不足")?))
}

fn take_str(buf: &mut &[u8]) -> Result<String, &'static str> {
    if buf.len() < 2 {
        return Err("长度不足");
    }
    let (len_b, rest) = buf.split_at(2);
    let len = u16::from_le_bytes(len_b.try_into().map_err(|_| "长度不足")?) as usize;
    if rest.len() < len {
        return Err("长度不足");
    }
    let (s, tail) = rest.split_at(len);
    *buf = tail;
    std::str::from_utf8(s)
        .map(str::to_owned)
        .map_err(|_| "文本无效")
}
