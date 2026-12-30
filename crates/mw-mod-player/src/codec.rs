//! 玩家状态的二进制编码，存档域 `base:player` 版本 2（单份背包）。
//!
//! 读入旧版版本 1（含 `survival` 与 `creative` 两份）时，**以生存那份为准**，
//! 创造那份按生存堆叠上限尝试放入空位，放不下/多余物品丢弃。物品一律写稳定键名。

use crate::core::Entry;
use crate::rec::{from_rec, read_opt, to_rec, write_opt};
use crate::stage::{read_pose, read_respawn, write_pose, write_respawn};
use crate::{Mode, PlayerCore, PlayersState};
use mw_items::{
    save::merge_legacy_creative, Cursor, Inventory, ItemRegistry, PlayerInv, PlayerProgress,
};
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;
use std::sync::Arc;

const MAX_SLOTS: usize = 1024;
const MAX_PLAYERS: usize = 1 << 20;
const PROGRESS_TAIL_TAG: &str = "MWPG";
/// 绑定储物箱里有东西的玩家单独记在尾段。
const BOUND_TAIL_TAG: &str = "MWBD";

fn write_inv(w: &mut Writer, reg: &ItemRegistry, inv: &Inventory) {
    w.u32(inv.len() as u32);
    for s in inv.slots() {
        write_opt(w, s.map(|s| to_rec(reg, s)).as_ref());
    }
}

fn read_stack(
    r: &mut Reader<'_>,
    reg: &ItemRegistry,
) -> Result<Option<mw_items::ItemStack>, String> {
    match read_opt(r)? {
        None => Ok(None),
        Some(rec) => from_rec(reg, &rec)
            .map(Some)
            .ok_or_else(|| format!("未登记的物品 {}", rec.key)),
    }
}

fn read_inv(r: &mut Reader<'_>, reg: &ItemRegistry) -> Result<Inventory, String> {
    let n = r.u32()? as usize;
    if n > MAX_SLOTS {
        return Err("背包格数超限".into());
    }
    let mut inv = Inventory::new(n);
    for i in 0..n {
        inv.set(i, read_stack(r, reg)?);
    }
    Ok(inv)
}

fn write_player_inv(w: &mut Writer, reg: &ItemRegistry, p: &PlayerInv) {
    w.u32(p.selected as u32).u32(p.locked.len() as u32);
    for &i in &p.locked {
        w.u32(i as u32);
    }
    write_opt(w, p.cursor.0.map(|s| to_rec(reg, s)).as_ref());
    for inv in [
        &p.inv,
        &p.upgrades,
        &p.back,
        &p.pack,
        &p.off,
        &p.trinkets,
        &p.armor,
    ] {
        write_inv(w, reg, inv);
    }
}

fn read_player_inv(r: &mut Reader<'_>, reg: &ItemRegistry) -> Result<PlayerInv, String> {
    let selected = r.u32()? as usize;
    let nl = r.u32()? as usize;
    if selected >= mw_items::player::HOTBAR || nl > MAX_SLOTS {
        return Err("手持格或锁定格无效".into());
    }
    let mut locked = Vec::with_capacity(nl.min(64));
    for _ in 0..nl {
        locked.push(r.u32()? as usize);
    }
    let cursor = Cursor(read_stack(r, reg)?);
    let inv = read_inv(r, reg)?;
    if locked.iter().any(|&i| i >= inv.len()) {
        return Err("锁定格越界".into());
    }
    Ok(PlayerInv {
        inv,
        cursor,
        selected,
        locked,
        upgrades: read_inv(r, reg)?,
        back: read_inv(r, reg)?,
        pack: read_inv(r, reg)?,
        off: read_inv(r, reg)?,
        trinkets: read_inv(r, reg)?,
        armor: read_inv(r, reg)?,
        bound: mw_items::BoundChest::default().0,
        grid: Inventory::new(mw_items::player::GRID_SLOTS),
    })
}

/// 编码全体玩家（版本 2 单份背包），按玩家号升序，同一状态编码结果相同。
pub(crate) fn save_state(st: &PlayersState) -> Vec<u8> {
    let reg = st.registry();
    let mut w = Writer::new();
    w.u32(st.entries.len() as u32);
    for (id, e) in &st.entries {
        w.u64(*id)
            .u64(e.rev)
            .u64(e.updated_ms)
            .u8(e.core.mode.code());
        write_pose(&mut w, &e.core.pose);
        match &e.core.respawn {
            None => {
                w.u8(0);
            }
            Some(rp) => {
                w.u8(1);
                write_respawn(&mut w, rp);
            }
        }
        write_player_inv(&mut w, reg, &e.core.inv);
    }
    let with_progress: Vec<_> = st
        .entries
        .iter()
        .filter(|(_, e)| !e.core.progress.is_default())
        .collect();
    if !with_progress.is_empty() {
        w.str(PROGRESS_TAIL_TAG).u32(with_progress.len() as u32);
        for (id, e) in with_progress {
            let p = e.core.progress;
            w.u64(*id)
                .u64(p.xp)
                .u64(p.total_xp_earned)
                .u64(p.ench_nonce);
        }
    }
    let with_bound: Vec<_> = st
        .entries
        .iter()
        .filter(|(_, e)| e.core.inv.bound.slots().iter().any(Option::is_some))
        .collect();
    if !with_bound.is_empty() {
        w.str(BOUND_TAIL_TAG).u32(with_bound.len() as u32);
        for (id, e) in with_bound {
            w.u64(*id);
            write_inv(&mut w, reg, &e.core.inv.bound);
        }
    }
    w.finish()
}

/// 尾段按进度、绑定箱的顺序出现，没有内容的整段省略。
fn read_tails(
    r: &mut Reader<'_>,
    reg: &ItemRegistry,
    entries: &mut BTreeMap<u64, Entry>,
) -> Result<(), String> {
    let extra = || "玩家存档存在多余字节".to_owned();
    if r.is_empty() {
        return Ok(());
    }
    let mut tag = r.str()?.to_owned();
    if tag == PROGRESS_TAIL_TAG {
        for_each_tail_player(r, entries, |r, entry| {
            entry.core.progress = PlayerProgress {
                xp: r.u64()?,
                total_xp_earned: r.u64()?,
                ench_nonce: r.u64()?,
            };
            Ok(())
        })?;
        if r.is_empty() {
            return Ok(());
        }
        tag = r.str()?.to_owned();
    }
    if tag != BOUND_TAIL_TAG {
        return Err(extra());
    }
    for_each_tail_player(r, entries, |r, entry| {
        entry.core.inv.bound = read_inv(r, reg)?;
        Ok(())
    })?;
    if r.is_empty() {
        Ok(())
    } else {
        Err(extra())
    }
}

fn for_each_tail_player(
    r: &mut Reader<'_>,
    entries: &mut BTreeMap<u64, Entry>,
    mut read: impl FnMut(&mut Reader<'_>, &mut Entry) -> Result<(), String>,
) -> Result<(), String> {
    let count = r.u32()? as usize;
    if count > entries.len() {
        return Err("尾段玩家数超限".into());
    }
    let mut prev_id: Option<u64> = None;
    for _ in 0..count {
        let id = r.u64()?;
        if prev_id.is_some_and(|p| p >= id) {
            return Err("尾段玩家号未升序或重复".into());
        }
        prev_id = Some(id);
        let entry = entries
            .get_mut(&id)
            .ok_or_else(|| "尾段含未知玩家号".to_owned())?;
        read(r, entry)?;
    }
    Ok(())
}

/// 解码并全体校验，任何错误都不产生部分状态。`legacy_dual` 为真时按旧版 v1 读取两份背包并合并。
pub(crate) fn restore_state(
    reg: Arc<ItemRegistry>,
    bytes: &[u8],
    legacy_dual: bool,
) -> Result<PlayersState, String> {
    let mut r = Reader::new(bytes);
    let n = r.u32()? as usize;
    if n > MAX_PLAYERS {
        return Err("玩家数超限".into());
    }
    let mut entries = BTreeMap::new();
    for _ in 0..n {
        let id = r.u64()?;
        let (rev, updated_ms) = (r.u64()?, r.u64()?);
        let mode = Mode::from_code(r.u8()?).ok_or("模式码无效")?;
        let pose = read_pose(&mut r)?;
        let respawn = match r.u8()? {
            0 => None,
            1 => Some(read_respawn(&mut r)?),
            _ => return Err("重生点标记无效".into()),
        };
        let inv = if legacy_dual {
            // 旧版 v1 双背包：以生存那份为准，创造那份放不下/多余物品丢弃。
            let survival = read_player_inv(&mut r, &reg)?;
            let creative = read_player_inv(&mut r, &reg)?;
            merge_legacy_creative(&reg, survival, &creative)
        } else {
            read_player_inv(&mut r, &reg)?
        };
        let core = PlayerCore {
            mode,
            pose,
            respawn,
            inv,
            progress: PlayerProgress::default(),
        };
        let entry = Entry {
            core,
            rev,
            updated_ms,
        };
        if entries.insert(id, entry).is_some() {
            return Err("玩家号重复".into());
        }
    }
    read_tails(&mut r, &reg, &mut entries)?;
    Ok(PlayersState {
        reg,
        entries,
        recipes: Default::default(),
    })
}
