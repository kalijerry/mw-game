//! 手提篮的纯槽位操作（左键、右键、拖放、整堆存入），供单机与联机共用同一规则。

use super::{basket_allows, BasketSlot, BASKET_SLOTS};

/// 对篮内一格执行左键交互；`allow` 判定 `(item, is_food)` 是否准入，`max_stack` 返回物品上限。
pub fn basket_left(
    slots: &mut [Option<BasketSlot>],
    index: usize,
    cursor: &mut Option<BasketSlot>,
    allow: &dyn Fn(&str) -> bool,
    max_stack: &dyn Fn(&str) -> u32,
) -> Result<bool, String> {
    if index >= BASKET_SLOTS || slots.len() != BASKET_SLOTS {
        return Err("手提篮格号越界".into());
    }
    let Some(cur) = cursor.clone() else {
        *cursor = slots[index].take();
        return Ok(cursor.is_some());
    };
    if !allow(&cur.item) {
        return Ok(false);
    }
    match &mut slots[index] {
        None => {
            slots[index] = cursor.take();
            Ok(true)
        }
        Some(have) if have.same_kind(&cur) => {
            let max = max_stack(&have.item);
            let add = cur.count.min(max.saturating_sub(have.count));
            if add == 0 {
                return Ok(false);
            }
            have.count += add;
            let left = cur.count - add;
            *cursor = (left > 0).then_some(BasketSlot { count: left, ..cur });
            Ok(true)
        }
        Some(_) => {
            let prev = slots[index].replace(cur);
            *cursor = prev;
            Ok(true)
        }
    }
}

/// 对篮内一格执行右键交互（空光标拿一半，有光标放一件或交换）。
pub fn basket_right(
    slots: &mut [Option<BasketSlot>],
    index: usize,
    cursor: &mut Option<BasketSlot>,
    allow: &dyn Fn(&str) -> bool,
    max_stack: &dyn Fn(&str) -> u32,
) -> Result<bool, String> {
    if index >= BASKET_SLOTS || slots.len() != BASKET_SLOTS {
        return Err("手提篮格号越界".into());
    }
    let Some(cur) = cursor.clone() else {
        let Some(have) = slots[index].clone() else {
            return Ok(false);
        };
        let take = have.count.div_ceil(2);
        let left = have.count - take;
        slots[index] = (left > 0).then(|| BasketSlot {
            count: left,
            ..have.clone()
        });
        *cursor = Some(BasketSlot {
            count: take,
            ..have
        });
        return Ok(true);
    };
    if !allow(&cur.item) {
        return Ok(false);
    }
    match &mut slots[index] {
        None => {
            slots[index] = Some(BasketSlot {
                count: 1,
                ..cur.clone()
            });
            let left = cur.count - 1;
            *cursor = (left > 0).then_some(BasketSlot { count: left, ..cur });
            Ok(true)
        }
        Some(have) if have.same_kind(&cur) => {
            if have.count >= max_stack(&have.item) {
                return Ok(false);
            }
            have.count += 1;
            let left = cur.count - 1;
            *cursor = (left > 0).then_some(BasketSlot { count: left, ..cur });
            Ok(true)
        }
        Some(_) => {
            let prev = slots[index].replace(cur);
            *cursor = prev;
            Ok(true)
        }
    }
}

/// 从光标往篮内一格放下至多 `count` 件（拖放时每格调用）。
pub fn basket_place(
    slots: &mut [Option<BasketSlot>],
    index: usize,
    cursor: &mut Option<BasketSlot>,
    count: u32,
    allow: &dyn Fn(&str) -> bool,
    max_stack: &dyn Fn(&str) -> u32,
) -> Result<bool, String> {
    if index >= BASKET_SLOTS || slots.len() != BASKET_SLOTS {
        return Err("手提篮格号越界".into());
    }
    let Some(cur) = cursor.clone() else {
        return Ok(false);
    };
    if count == 0 || !allow(&cur.item) || cur.count < count {
        return Ok(false);
    }
    let max = max_stack(&cur.item);
    match &mut slots[index] {
        None if count <= max => {
            slots[index] = Some(BasketSlot {
                count,
                ..cur.clone()
            });
        }
        Some(have) if have.same_kind(&cur) && max.saturating_sub(have.count) >= count => {
            have.count += count;
        }
        _ => return Ok(false),
    }
    let left = cur.count - count;
    *cursor = (left > 0).then_some(BasketSlot { count: left, ..cur });
    Ok(true)
}

/// 把一堆物品尽力存入篮子（先补同种未满格，再占空格），返回实际存入件数。
pub fn basket_put(
    slots: &mut [Option<BasketSlot>],
    item: &BasketSlot,
    is_food: bool,
    max_stack: u32,
) -> u32 {
    if slots.len() != BASKET_SLOTS || !basket_allows(&item.item, is_food) || max_stack == 0 {
        return 0;
    }
    let mut left = item.count;
    for slot in slots.iter_mut().flatten() {
        if left == 0 {
            break;
        }
        if slot.same_kind(item) {
            let add = left.min(max_stack.saturating_sub(slot.count));
            slot.count += add;
            left -= add;
        }
    }
    for slot in slots.iter_mut() {
        if left == 0 {
            break;
        }
        if slot.is_none() {
            let add = left.min(max_stack);
            *slot = Some(BasketSlot {
                item: item.item.clone(),
                count: add,
                data: item.data.clone(),
            });
            left -= add;
        }
    }
    item.count - left
}

/// 联机窗口对单个手提篮的操作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BasketOp {
    /// 左键点篮内第 `slot` 格。
    Left(usize),
    /// 右键点篮内第 `slot` 格。
    Right(usize),
    /// 从光标往篮内第 `slot` 格放下 `count` 件。
    Place {
        /// 篮内格号。
        slot: usize,
        /// 件数（至少 1）。
        count: u32,
    },
    /// Shift 点击篮内第 `slot` 格整格取出到背包。
    Take(usize),
    /// Shift 点击背包第 `inv_slot` 格存入篮子。
    Put(usize),
}

/// 把手提篮操作编码为意图命令的 `(verb, arg)`。
pub fn basket_op_text(hand_slot: usize, op: BasketOp) -> (&'static str, String) {
    match op {
        BasketOp::Left(slot) => ("left", format!("{hand_slot} {slot}")),
        BasketOp::Right(slot) => ("right", format!("{hand_slot} {slot}")),
        BasketOp::Place { slot, count } => ("place", format!("{hand_slot} {slot} {count}")),
        BasketOp::Take(slot) => ("take", format!("{hand_slot} {slot}")),
        BasketOp::Put(inv_slot) => ("put", format!("{hand_slot} {inv_slot}")),
    }
}

/// 解析意图命令的 `(verb, arg)`，返回 `(篮子所在快捷栏格, 操作)`。
pub fn parse_basket_op(verb: &str, arg: &str) -> Result<(usize, BasketOp), String> {
    let parts: Vec<&str> = arg.split_ascii_whitespace().collect();
    let num = |i: usize| -> Result<usize, String> {
        parts
            .get(i)
            .ok_or("缺少参数")?
            .parse::<usize>()
            .map_err(|_| "参数不是有效整数".to_owned())
    };
    let hand = num(0)?;
    let (op, expect) = match verb {
        "left" => (BasketOp::Left(num(1)?), 2),
        "right" => (BasketOp::Right(num(1)?), 2),
        "take" => (BasketOp::Take(num(1)?), 2),
        "put" => (BasketOp::Put(num(1)?), 2),
        "place" => {
            let slot = num(1)?;
            let count = parts
                .get(2)
                .ok_or("缺少件数")?
                .parse::<u32>()
                .map_err(|_| "件数无效".to_owned())?;
            if count == 0 {
                return Err("件数须为正".into());
            }
            (BasketOp::Place { slot, count }, 3)
        }
        _ => return Err("未知的手提篮操作".into()),
    };
    if parts.len() != expect {
        return Err("参数个数不对".into());
    }
    Ok((hand, op))
}
