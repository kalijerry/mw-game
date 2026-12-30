//! 副手、收纳包、升级槽、背部槽与合成格的点选，规则与单机界面一致：先看格子收不收手里的物品，
//! 不收的格子只许空手取出、或手里同种时补满；收的格子按左右键换位。
//! 升级槽和背部槽会改主背包与收纳包的格数：缩小后放不下的物品先找空位，
//! 仍放不下就整个操作作废，状态原样不动。

use crate::InvOp;
use mw_items::transfer::{click_left, click_right};
use mw_items::{Inventory, ItemId, ItemRegistry, PlayerInv};
use mw_runtime::Reject;

/// 选区编号。
const OFF: u16 = 0;
const PACK: u16 = 1;
const UPGRADE: u16 = 2;
const BACK: u16 = 3;
const GRID: u16 = 4;
/// 只用于放下：主背包。
const MAIN: u16 = 5;
/// 饰品槽：只能点选，不能拖放。
const TRINKET: u16 = 6;
/// 护甲槽：只能点选，不能拖放。
const ARMOR: u16 = 7;
/// 背包上的升级格：只能点选，不能拖放。
const PACK_UPGRADE: u16 = 8;
/// 绑定储物箱：按键 0/1 同普通格，2 整格取回背包，3 把主背包第 `slot` 格存进来。
const BOUND: u16 = 9;

fn part(p: &mut PlayerInv, sec: u16) -> &mut Inventory {
    match sec {
        OFF => &mut p.off,
        PACK => &mut p.pack,
        UPGRADE => &mut p.upgrades,
        BACK => &mut p.back,
        BOUND => &mut p.bound,
        _ => &mut p.grid,
    }
}

fn part_of<'a>(
    off: &'a mut Inventory,
    pack: &'a mut Inventory,
    upgrades: &'a mut Inventory,
    back: &'a mut Inventory,
    bound: &'a mut Inventory,
    grid: &'a mut Inventory,
    sec: u16,
) -> &'a mut Inventory {
    match sec {
        OFF => off,
        PACK => pack,
        UPGRADE => upgrades,
        BACK => back,
        BOUND => bound,
        _ => grid,
    }
}

fn allows(reg: &ItemRegistry, p: &PlayerInv, sec: u16, i: usize, item: ItemId) -> bool {
    match sec {
        OFF | GRID | BOUND => true,
        PACK => p.pack_allows(reg, item),
        UPGRADE => p.upgrade_allows(reg, i, item),
        _ => p.back_allows(reg, item),
    }
}

/// 改部件后让格数跟上；放不下东西就回到 `before` 并报错，成功时堆叠倍数随部件更新。
pub(crate) fn guarded(
    reg: &ItemRegistry,
    p: &mut PlayerInv,
    f: impl FnOnce(&mut PlayerInv) -> Result<(), Reject>,
) -> Result<(), Reject> {
    let before = p.clone();
    let factor = p.stack_factor(reg);
    let done = f(p).and_then(|()| {
        let next = p.stack_factor(reg);
        if next < factor && !p.counts_fit(reg, next) {
            return Err(Reject::Invalid("请先拆开超过卸核后上限的物品堆"));
        }
        if p.fit(reg).is_empty() {
            Ok(())
        } else {
            Err(Reject::Invalid("放不下卸下后多出的物品"))
        }
    });
    match done {
        Ok(()) => reg.set_stack_factor(p.stack_factor(reg)),
        Err(_) => {
            *p = before;
            reg.set_stack_factor(factor);
        }
    }
    done
}

pub(crate) fn run(reg: &ItemRegistry, p: &mut PlayerInv, op: &InvOp) -> Result<(), Reject> {
    if op.slot2 == TRINKET {
        return click_trinket(reg, p, op);
    }
    if op.slot2 == ARMOR {
        return click_armor(reg, p, op);
    }
    if op.slot2 == PACK_UPGRADE {
        return click_upgrade(reg, p, op);
    }
    if op.slot2 == BOUND && op.button == 3 {
        return stow(reg, p, usize::from(op.slot));
    }
    if op.slot2 == BOUND {
        click(reg, p, op)?;
        return base_capped(reg, p);
    }
    if op.slot2 > GRID {
        return Err(Reject::Invalid("未知选区"));
    }
    if (UPGRADE..=BACK).contains(&op.slot2) {
        return guarded(reg, p, |p| click(reg, p, op));
    }
    click(reg, p, op)
}

fn base_capped(reg: &ItemRegistry, p: &PlayerInv) -> Result<(), Reject> {
    let fits = |s: &mw_items::ItemStack| s.count <= reg.get(s.item).max_stack;
    if p.bound.slots().iter().flatten().all(fits) {
        Ok(())
    } else {
        Err(Reject::Invalid("绑定储物箱每格只放基础堆叠数"))
    }
}

fn stow(reg: &ItemRegistry, p: &mut PlayerInv, i: usize) -> Result<(), Reject> {
    let Some(s) = p.inv.get(i) else {
        return Err(Reject::Invalid("这一格是空的"));
    };
    // 按基础堆叠上限存，卸下增容核不会被箱子里的东西卡住。
    let factor = p.stack_factor(reg);
    reg.set_stack_factor(1);
    let rest = p.bound.insert(reg, s);
    reg.set_stack_factor(factor);
    if rest.is_some_and(|r| r.count == s.count) {
        return Err(Reject::Invalid("储物箱放满了"));
    }
    p.inv.set(i, rest);
    Ok(())
}

fn click_trinket(reg: &ItemRegistry, p: &mut PlayerInv, op: &InvOp) -> Result<(), Reject> {
    let i = usize::from(op.slot);
    if i >= p.trinkets.len() {
        return Err(Reject::Invalid("格号越界"));
    }
    match op.button {
        0 | 1 => p.click_trinket(reg, i),
        2 => p.unequip_trinket(reg, i),
        _ => return Err(Reject::Invalid("未知按键")),
    }
    Ok(())
}

fn click_armor(reg: &ItemRegistry, p: &mut PlayerInv, op: &InvOp) -> Result<(), Reject> {
    let i = usize::from(op.slot);
    if i >= p.armor.len() {
        return Err(Reject::Invalid("格号越界"));
    }
    match op.button {
        0 | 1 => p.click_armor(reg, i),
        2 => p.unequip_armor(reg, i),
        _ => return Err(Reject::Invalid("未知按键")),
    }
    Ok(())
}

fn click_upgrade(reg: &ItemRegistry, p: &mut PlayerInv, op: &InvOp) -> Result<(), Reject> {
    let i = usize::from(op.slot);
    let done = match op.button {
        0 | 1 => p.click_upgrade(reg, i),
        2 => p.take_upgrade(reg, i),
        _ => return Err(Reject::Invalid("未知按键")),
    };
    done.then_some(()).ok_or(Reject::Invalid("升级装取不了"))
}

fn click(reg: &ItemRegistry, p: &mut PlayerInv, op: &InvOp) -> Result<(), Reject> {
    let (i, sec) = (usize::from(op.slot), op.slot2);
    if i >= part(p, sec).len() {
        return Err(Reject::Invalid("格号越界"));
    }
    if op.button == 2 {
        let Some(s) = part(p, sec).get(i) else {
            return Ok(());
        };
        let rest = p.inv.insert(reg, s);
        part(p, sec).set(i, rest);
        return Ok(());
    }
    if op.button > 2 {
        return Err(Reject::Invalid("未知按键"));
    }
    let allowed = p.cursor.0.is_none_or(|c| allows(reg, p, sec, i, c.item));
    let cursor = &mut p.cursor;
    let inv = part_of(
        &mut p.off,
        &mut p.pack,
        &mut p.upgrades,
        &mut p.back,
        &mut p.bound,
        &mut p.grid,
        sec,
    );
    if !allowed {
        // 只许取：空手可取，手里是同种物品时补满。
        if let (Some(c), Some(s)) = (cursor.0, inv.get(i)) {
            if c.same_kind(&s) {
                let n = reg.max_stack(c.item).saturating_sub(c.count).min(s.count);
                inv.take_from(i, n);
                cursor.0 = Some(c.with_count(c.count + n));
            }
        }
        return Ok(());
    }
    match op.button {
        1 => click_right(reg, inv.slot_mut(i), cursor),
        _ => click_left(reg, inv.slot_mut(i), cursor),
    }
    Ok(())
}

/// 从光标放下 `button` 件到一格，规则同拖放里的单格：空格或同种且放得下才收。
pub(crate) fn place(reg: &ItemRegistry, p: &mut PlayerInv, op: &InvOp) -> Result<(), Reject> {
    if (op.slot2 > MAIN && op.slot2 != BOUND) || op.button == 0 {
        return Err(Reject::Invalid("放下的选区或件数无效"));
    }
    if (UPGRADE..=BACK).contains(&op.slot2) {
        return guarded(reg, p, |p| put(reg, p, op));
    }
    put(reg, p, op)?;
    if op.slot2 == BOUND {
        return base_capped(reg, p);
    }
    Ok(())
}

fn put(reg: &ItemRegistry, p: &mut PlayerInv, op: &InvOp) -> Result<(), Reject> {
    let (i, sec, n) = (usize::from(op.slot), op.slot2, u32::from(op.button));
    let Some(c) = p.cursor.0.filter(|c| c.count >= n) else {
        return Err(Reject::Invalid("光标上的件数不够"));
    };
    if sec != MAIN && !allows(reg, p, sec, i, c.item) {
        return Err(Reject::Invalid("这一格不收这件物品"));
    }
    let inv = if sec == MAIN {
        &mut p.inv
    } else {
        part(p, sec)
    };
    if i >= inv.len() {
        return Err(Reject::Invalid("格号越界"));
    }
    let max = reg.max_stack(c.item);
    let have = match inv.get(i) {
        None => 0,
        Some(s) if s.same_kind(&c) => s.count,
        _ => return Err(Reject::Invalid("这一格放着别的物品")),
    };
    if have + n > max {
        return Err(Reject::Invalid("这一格放不下"));
    }
    inv.set(i, Some(c.with_count(have + n)));
    p.cursor.0 = (c.count > n).then(|| c.with_count(c.count - n));
    Ok(())
}
