//! 纯底座生态元数据线格式（`MWE1/E`）：下发幼体状态、停长标记、剪毛/毛色、命名牌与拴绳。
//! 所有栅栏坐标均为完整 64 位 [`Coord`]，按玩家已授权且已加载区块过滤。

use super::rules::MAX_NAME_TAG_CHARS;
use super::LeashTarget;
use crate::authority::wildlife::{wire as wwire, AuthorityGrants, Wildlife};
use anyhow::{ensure, Result};
use mw_coord::Coord;
use mw_mod_actors::ActorsRead;
use mw_session::PlayerId;

/// 单帧允许携带的生态元数据记录上限。
const MAX_ECO_ENTRIES: usize = 2048;
/// 单条命名牌编码字节上限（UTF-8）。
const MAX_NAME_TAG_BYTES: usize = MAX_NAME_TAG_CHARS * 4;

const FLAG_BABY: u8 = 1 << 0;
const FLAG_FROZEN: u8 = 1 << 1;
const FLAG_SHEARED: u8 = 1 << 2;

/// 经网络同步的拴绳目标。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EcoLeash {
    /// 由指定玩家牵引。
    Holder(u64),
    /// 拴系在指定 64 位 [`Coord`] 栅栏坐标。
    Fence([Coord; 3]),
}

/// 单只纯底座生态生物的可视元数据快照。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EcoActorMeta {
    /// 生物编号。
    pub id: u64,
    /// 当前是否处于幼体阶段。
    pub is_baby: bool,
    /// 是否已被停长金花永久冻结成长。
    pub growth_frozen: bool,
    /// 绵羊是否已被剪毛。
    pub sheared: bool,
    /// 绵羊 16 色毛色编号（0..=15）。
    pub wool_color: u8,
    /// 命名牌显示名。
    pub name_tag: Option<String>,
    /// 拴绳绑定目标。
    pub leash: Option<EcoLeash>,
}

/// 编码可见生态生物元数据：`[u32 count]` + 变长条目。
pub(in crate::authority) fn encode_ecology(items: &[EcoActorMeta]) -> Result<Vec<u8>> {
    ensure!(items.len() <= MAX_ECO_ENTRIES, "too many ecology records");
    let mut out = Vec::with_capacity(4 + items.len() * 16);
    out.extend_from_slice(&(items.len() as u32).to_le_bytes());
    for item in items {
        out.extend_from_slice(&item.id.to_le_bytes());
        let mut flags = 0u8;
        if item.is_baby {
            flags |= FLAG_BABY;
        }
        if item.growth_frozen {
            flags |= FLAG_FROZEN;
        }
        if item.sheared {
            flags |= FLAG_SHEARED;
        }
        out.push(flags);
        out.push(item.wool_color % 16);
        match item.name_tag.as_deref() {
            None => out.push(0),
            Some(name) => {
                let bytes = name.as_bytes();
                ensure!(bytes.len() <= MAX_NAME_TAG_BYTES, "name tag too long");
                out.push(bytes.len() as u8);
                out.extend_from_slice(bytes);
            }
        }
        match item.leash {
            None => out.push(0),
            Some(EcoLeash::Holder(pid)) => {
                out.push(1);
                out.extend_from_slice(&pid.to_le_bytes());
            }
            Some(EcoLeash::Fence(pos)) => {
                out.push(2);
                for c in pos {
                    out.extend_from_slice(&c.to_le_bytes());
                }
            }
        }
    }
    Ok(out)
}

/// 解码 `MWE1/E` 响应中的生态元数据列表。
pub fn decode_ecology(raw: &[u8]) -> Result<Vec<EcoActorMeta>> {
    ensure!(raw.len() >= 4, "truncated ecology header");
    let count = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]) as usize;
    ensure!(count <= MAX_ECO_ENTRIES, "too many ecology records");
    let mut cur = &raw[4..];
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let id = take_u64(&mut cur)?;
        let flags = take_u8(&mut cur)?;
        let wool_color = take_u8(&mut cur)?;
        ensure!(wool_color < 16, "invalid wool color");
        let name_len = usize::from(take_u8(&mut cur)?);
        ensure!(name_len <= MAX_NAME_TAG_BYTES, "oversized name tag");
        let name_tag = if name_len == 0 {
            None
        } else {
            ensure!(cur.len() >= name_len, "truncated name tag");
            let (head, rest) = cur.split_at(name_len);
            cur = rest;
            Some(std::str::from_utf8(head)?.to_owned())
        };
        let leash_tag = take_u8(&mut cur)?;
        let leash = match leash_tag {
            0 => None,
            1 => Some(EcoLeash::Holder(take_u64(&mut cur)?)),
            2 => {
                let x = take_i64(&mut cur)?;
                let y = take_i64(&mut cur)?;
                let z = take_i64(&mut cur)?;
                Some(EcoLeash::Fence([x, y, z]))
            }
            _ => anyhow::bail!("invalid leash tag {leash_tag}"),
        };
        out.push(EcoActorMeta {
            id,
            is_baby: flags & FLAG_BABY != 0,
            growth_frozen: flags & FLAG_FROZEN != 0,
            sheared: flags & FLAG_SHEARED != 0,
            wool_color,
            name_tag,
            leash,
        });
    }
    ensure!(cur.is_empty(), "trailing ecology bytes");
    Ok(out)
}

fn take_u8(cur: &mut &[u8]) -> Result<u8> {
    let (&b, rest) = cur.split_first().ok_or_else(|| anyhow::anyhow!("eof u8"))?;
    *cur = rest;
    Ok(b)
}

fn take_u64(cur: &mut &[u8]) -> Result<u64> {
    ensure!(cur.len() >= 8, "eof u64");
    let (head, rest) = cur.split_at(8);
    *cur = rest;
    Ok(u64::from_le_bytes(head.try_into().expect("8 bytes")))
}

fn take_i64(cur: &mut &[u8]) -> Result<i64> {
    ensure!(cur.len() >= 8, "eof i64");
    let (head, rest) = cur.split_at(8);
    *cur = rest;
    Ok(i64::from_le_bytes(head.try_into().expect("8 bytes")))
}

impl Wildlife {
    /// 按玩家已授权且已加载区块编码可见纯底座生物的元数据帧（`MWE1/E`）。
    pub(in crate::authority) fn encode_ecology_meta(
        &self,
        player: PlayerId,
        grants: &AuthorityGrants,
    ) -> Result<Vec<u8>> {
        let now_ms = self.actors.clock_ms();
        let mut items = Vec::new();
        for (&id, rec) in &self.ecology.records {
            let Some(actor) = self.actors.book().get(id) else {
                continue;
            };
            let pos = wwire::chunk(actor.pose.pos_mm);
            if !self.loaded.contains(&pos) || grants.subscription(player, pos).is_none() {
                continue;
            }
            let is_baby = self.ecology.is_baby(id, now_ms);
            // 发送当前已加载且已订阅区块内的生态记录（最多 MAX_ECO_ENTRIES 条）。
            let leash = rec.leash.map(|l| match l {
                LeashTarget::Holder(pid) => EcoLeash::Holder(pid),
                LeashTarget::Fence(cell) => EcoLeash::Fence(cell),
            });
            items.push(EcoActorMeta {
                id,
                is_baby,
                growth_frozen: rec.growth_frozen,
                sheared: rec.sheared,
                wool_color: rec.wool_color % 16,
                name_tag: rec.name_tag.clone(),
                leash,
            });
            if items.len() >= MAX_ECO_ENTRIES {
                break;
            }
        }
        encode_ecology(&items)
    }
}
