//! [`VaultOp`] 的字节编解码与载荷边界校验。

use mw_save::{Reader, Writer};
use mw_world::Face;

use crate::craft_op::{MAX_CHAIN_STEPS, MAX_CRAFT_BATCHES, MAX_TOTAL_RUNS};
use crate::{GearOp, VaultOp, MAX_MOVE_QTY, MAX_ORDER_QTY};

const MAX_NAME: usize = 64;
const MAX_DRAW: u32 = 4096;
const MAX_RECIPE_ID: usize = 128;

fn read_name(r: &mut Reader<'_>) -> Result<String, String> {
    let name = r.bytes()?;
    if name.is_empty() || name.len() > MAX_NAME {
        return Err("物品名长度不对".into());
    }
    String::from_utf8(name.to_vec()).map_err(|e| e.to_string())
}

fn read_qty(r: &mut Reader<'_>) -> Result<u32, String> {
    match r.u32()? {
        n @ 1..=MAX_MOVE_QTY => Ok(n),
        _ => Err("存取数量超限".into()),
    }
}

fn read_recipe_id(r: &mut Reader<'_>) -> Result<String, String> {
    let raw = r.bytes()?;
    if raw.is_empty() || raw.len() > MAX_RECIPE_ID {
        return Err("配方标识长度超限".into());
    }
    String::from_utf8(raw.to_vec()).map_err(|e| e.to_string())
}

fn read_flag(r: &mut Reader<'_>) -> Result<bool, String> {
    match r.u32()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("布尔标志值非法".into()),
    }
}

impl VaultOp {
    /// 编码为字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        match self {
            Self::OrderStart { item, qty } => {
                w.u32(0).bytes(item.as_bytes()).u64(*qty);
            }
            Self::OrderCancel { id } => {
                w.u32(1).u64(*id);
            }
            Self::Take { item, qty } => {
                w.u32(2).bytes(item.as_bytes()).u32(*qty);
            }
            Self::Put { slot, item, qty } => {
                w.u32(3)
                    .u32(u32::from(*slot))
                    .bytes(item.as_bytes())
                    .u32(*qty);
            }
            Self::Gear(gear) => {
                w.u32(4);
                gear.write(&mut w);
            }
            Self::Keep { item, target } => {
                w.u32(5).bytes(item.as_bytes()).u64(*target);
            }
            Self::Draw { items } => {
                w.u32(6).u32(items.len() as u32);
                for (item, qty) in items {
                    w.bytes(item.as_bytes()).u32(*qty);
                }
            }
            Self::CutFace { face } => {
                w.u32(7).u32(u32::from(*face));
            }
            Self::TakeFluid {
                slot,
                fluid,
                buckets,
            } => {
                w.u32(8)
                    .u32(u32::from(*slot))
                    .bytes(fluid.as_bytes())
                    .u32(*buckets);
            }
            Self::Craft {
                recipe_id,
                batches,
                pull_player,
            } => {
                w.u32(9)
                    .bytes(recipe_id.as_bytes())
                    .u32(*batches)
                    .u32(u32::from(*pull_player));
            }
            Self::ChainCraft { steps, pull_player } => {
                w.u32(10).u32(steps.len() as u32);
                for (rid, runs) in steps {
                    w.bytes(rid.as_bytes()).u32(*runs);
                }
                w.u32(u32::from(*pull_player));
            }
        }
        w.finish()
    }

    /// 解码，拒绝未知种类、越界取值与多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let op = match r.u32()? {
            0 => {
                let item = read_name(&mut r)?;
                let qty = r.u64()?;
                if qty == 0 || qty > MAX_ORDER_QTY {
                    return Err("订单数量超限".into());
                }
                Self::OrderStart { item, qty }
            }
            1 => Self::OrderCancel { id: r.u64()? },
            2 => Self::Take {
                item: read_name(&mut r)?,
                qty: read_qty(&mut r)?,
            },
            3 => Self::Put {
                slot: u16::try_from(r.u32()?).map_err(|_| "背包格序号超限")?,
                item: read_name(&mut r)?,
                qty: read_qty(&mut r)?,
            },
            4 => Self::Gear(GearOp::read(&mut r)?),
            5 => {
                let item = read_name(&mut r)?;
                let target = r.u64()?;
                if target == 0 || target > MAX_ORDER_QTY {
                    return Err("常备数量超限".into());
                }
                Self::Keep { item, target }
            }
            6 => {
                let n = r.u32()?;
                if n == 0 || n > MAX_DRAW {
                    return Err("取料种类数超限".into());
                }
                let row = |r: &mut Reader<'_>| Ok((read_name(r)?, read_qty(r)?));
                let items: Result<_, String> = (0..n).map(|_| row(&mut r)).collect();
                Self::Draw { items: items? }
            }
            7 => match u8::try_from(r.u32()?) {
                Ok(face) if usize::from(face) < Face::ALL.len() => Self::CutFace { face },
                _ => return Err("断面的面序号超限".into()),
            },
            8 => Self::TakeFluid {
                slot: u16::try_from(r.u32()?).map_err(|_| "背包格序号超限")?,
                fluid: read_name(&mut r)?,
                buckets: read_qty(&mut r)?,
            },
            9 => decode_craft(&mut r)?,
            10 => decode_chain_craft(&mut r)?,
            _ => return Err("未知库网操作".into()),
        };
        if !r.is_empty() {
            return Err("库网操作含多余数据".into());
        }
        Ok(op)
    }
}

fn decode_craft(r: &mut Reader<'_>) -> Result<VaultOp, String> {
    let recipe_id = read_recipe_id(r)?;
    let batches = r.u32()?;
    if batches == 0 || batches > MAX_CRAFT_BATCHES {
        return Err("终端合成批次数超限".into());
    }
    Ok(VaultOp::Craft {
        recipe_id,
        batches,
        pull_player: read_flag(r)?,
    })
}

fn decode_chain_craft(r: &mut Reader<'_>) -> Result<VaultOp, String> {
    let n = r.u32()? as usize;
    if n == 0 || n > MAX_CHAIN_STEPS {
        return Err("终端连锁步骤数超限".into());
    }
    let mut steps = Vec::with_capacity(n);
    let mut total = 0u32;
    for _ in 0..n {
        let rid = read_recipe_id(r)?;
        let runs = r.u32()?;
        if runs == 0 || runs > MAX_CRAFT_BATCHES {
            return Err("终端连锁步数次超限".into());
        }
        total = total
            .checked_add(runs)
            .filter(|&t| t <= MAX_TOTAL_RUNS)
            .ok_or_else(|| "终端连锁总次数超限".to_owned())?;
        steps.push((rid, runs));
    }
    Ok(VaultOp::ChainCraft {
        steps,
        pull_player: read_flag(r)?,
    })
}
