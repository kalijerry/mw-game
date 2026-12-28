//! 库网写操作的字节编码。

use crate::craft_codec::{
    decode_chain_craft, decode_craft_recipe, encode_chain_craft, encode_craft_recipe,
};
use crate::op::{VaultOp, MAX_MOVE_QTY, MAX_ORDER_QTY};
use crate::GearOp;
use mw_save::{Reader, Writer};
use mw_world::Face;

/// 存取的资源名带附加数据，比登记键长。
const MAX_NAME: usize = mw_items::MAX_RESOURCE_NAME;
/// 一趟最多取的种类数。
const MAX_DRAW: u32 = 4096;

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
            Self::Craft { pattern, all } => {
                w.u32(9);
                for cell in pattern.iter() {
                    w.bytes(cell.as_deref().unwrap_or("").as_bytes());
                }
                w.u32(u32::from(*all));
            }
            Self::CraftRecipe {
                recipe_id,
                batches,
                pull_player,
            } => encode_craft_recipe(&mut w, recipe_id, *batches, *pull_player),
            Self::Supply(step) => {
                w.u32(12);
                step.write(&mut w);
            }
            Self::ChainCraft { steps, pull_player } => {
                encode_chain_craft(&mut w, steps, *pull_player);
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
            9 => {
                let mut pattern: [Option<String>; 9] = Default::default();
                for cell in &mut pattern {
                    let name = r.bytes()?;
                    if name.len() > MAX_NAME {
                        return Err("物品名长度不对".into());
                    }
                    let name = String::from_utf8(name.to_vec()).map_err(|e| e.to_string())?;
                    *cell = (!name.is_empty()).then_some(name);
                }
                let all = r.u32()? != 0;
                Self::Craft {
                    pattern: Box::new(pattern),
                    all,
                }
            }
            10 => decode_craft_recipe(&mut r)?,
            11 => decode_chain_craft(&mut r)?,
            12 => Self::Supply(crate::SupplyOp::read(&mut r)?),
            _ => return Err("未知库网操作".into()),
        };
        if !r.is_empty() {
            return Err("库网操作含多余数据".into());
        }
        Ok(op)
    }
}
