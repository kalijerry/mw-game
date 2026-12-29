//! 库网窗口页的网络编码。

use super::*;

impl RemotePage {
    /// 这一页自成窗口（或只是一句提示），不需要终端的库存清单。
    pub fn stands_alone(&self) -> bool {
        !matches!(self, Self::Encoder { .. } | Self::Providers(_))
    }

    pub(crate) fn write(&self, w: &mut Writer) {
        match self {
            Self::Cabinet(c) => c.write(w),
            Self::Port {
                import,
                cards,
                slots,
                invert,
                fluid,
                items,
            } => {
                w.u32(4).u32(u32::from(*import)).u32(u32::from(*cards));
                w.u32(u32::from(*slots)).u32(u32::from(*invert));
                w.bytes(fluid.as_bytes()).u32(items.len() as u32);
                for item in items {
                    w.bytes(item.as_bytes());
                }
            }
            Self::Bulk {
                layers,
                item,
                used,
                cap,
                void_overflow,
            } => {
                w.u32(6).u32(*layers).bytes(item.as_bytes());
                w.u64(*used).u64(*cap).u32(u32::from(*void_overflow));
            }
            Self::Signal {
                item,
                target,
                level,
            } => {
                w.u32(5).bytes(item.as_bytes()).u32(*target).u32(*level);
            }
            Self::Drive(disks) => {
                w.u32(0).u32(disks.len() as u32);
                for disk in disks {
                    w.u32(u32::from(disk.is_some()));
                    if let Some(d) = disk {
                        w.bytes(d.item.as_bytes())
                            .u64(d.used)
                            .u64(d.cap)
                            .u32(u32::from(d.fluid))
                            .u32(d.priority as u32)
                            .u32(d.partition.map_or(u32::MAX, |n| n));
                    }
                }
            }
            Self::Encoder { blanks } => {
                w.u32(1).u64(*blanks);
            }
            Self::Providers(groups) => {
                w.u32(2).u32(groups.len().min(MAX_GROUPS) as u32);
                for g in groups.iter().take(MAX_GROUPS) {
                    put_group(w, g);
                }
            }
            Self::Provider { group, status } => {
                w.u32(7);
                put_group(w, group);
                put_lines(w, status);
            }
            Self::Notice(lines) => {
                w.u32(8);
                put_lines(w, lines);
            }
        }
    }

    pub(crate) fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        Ok(match r.u32()? {
            0 => Self::Drive(
                (0..count(r, MAX_PARTS)?)
                    .map(|_| {
                        if r.u32()? == 0 {
                            return Ok(None);
                        }
                        Ok(Some(RemoteDisk {
                            item: text(r)?,
                            used: r.u64()?,
                            cap: r.u64()?,
                            fluid: r.u32()? != 0,
                            priority: r.u32()? as i32 as i8,
                            partition: Some(r.u32()?).filter(|&n| n != u32::MAX),
                        }))
                    })
                    .collect::<Result<_, String>>()?,
            ),
            1 => Self::Encoder { blanks: r.u64()? },
            2 => Self::Providers(
                (0..count(r, MAX_GROUPS)?)
                    .map(|_| get_group(r))
                    .collect::<Result<_, String>>()?,
            ),
            3 => Self::Cabinet(RemoteCabinet::read(r)?),
            4 => Self::Port {
                import: r.u32()? != 0,
                cards: u8::try_from(r.u32()?).map_err(|_| "卡数超限")?,
                slots: u8::try_from(r.u32()?).map_err(|_| "指定格超限")?,
                invert: r.u32()? != 0,
                fluid: text(r)?,
                items: (0..count(r, usize::from(u8::MAX))?)
                    .map(|_| text(r))
                    .collect::<Result<_, String>>()?,
            },
            5 => Self::Signal {
                item: text(r)?,
                target: r.u32()?,
                level: r.u32()?,
            },
            6 => Self::Bulk {
                layers: r.u32()?,
                item: text(r)?,
                used: r.u64()?,
                cap: r.u64()?,
                void_overflow: r.u32()? != 0,
            },
            7 => Self::Provider {
                group: get_group(r)?,
                status: get_lines(r)?,
            },
            8 => Self::Notice(get_lines(r)?),
            _ => return Err("未知库网窗口".into()),
        })
    }
}

/// 一行状态最多的字节数。
const MAX_LINE: usize = 256;

fn put_lines(w: &mut Writer, lines: &[String]) {
    w.u32(lines.len().min(MAX_PARTS) as u32);
    for line in lines.iter().take(MAX_PARTS) {
        w.bytes(line.as_bytes());
    }
}

fn get_lines(r: &mut Reader<'_>) -> Result<Vec<String>, String> {
    (0..count(r, MAX_PARTS)?)
        .map(|_| {
            let b = r.bytes()?;
            if b.len() > MAX_LINE {
                return Err("状态行过长".into());
            }
            String::from_utf8(b.to_vec()).map_err(|e| e.to_string())
        })
        .collect()
}

fn put_group(w: &mut Writer, g: &RemoteProvider) {
    w.coords(g.pos)
        .bytes(g.block.as_bytes())
        .u32(g.cards.len() as u32);
    for card in &g.cards {
        match card {
            None => {
                w.u32(0);
            }
            Some(c) if c.fluid_inputs.is_empty() && c.fluid_outputs.is_empty() => {
                w.u32(1);
                put_named(w, &c.inputs);
                put_named(w, &c.outputs);
            }
            Some(c) => {
                w.u32(2);
                put_named(w, &c.inputs);
                put_named(w, &c.outputs);
                put_named(w, &c.fluid_inputs);
                put_named(w, &c.fluid_outputs);
            }
        }
    }
}

fn get_group(r: &mut Reader<'_>) -> Result<RemoteProvider, String> {
    let pos = r.coords()?;
    let block = text(r)?;
    let mut cards = Vec::new();
    for _ in 0..count(r, MAX_PARTS)? {
        cards.push(match r.u32()? {
            0 => None,
            1 => Some(RemoteCard {
                inputs: get_named(r)?,
                outputs: get_named(r)?,
                fluid_inputs: Vec::new(),
                fluid_outputs: Vec::new(),
            }),
            2 => Some(RemoteCard {
                inputs: get_named(r)?,
                outputs: get_named(r)?,
                fluid_inputs: get_named(r)?,
                fluid_outputs: get_named(r)?,
            }),
            _ => return Err("供料卡片编码版本不认识".into()),
        });
    }
    Ok(RemoteProvider { pos, block, cards })
}
