//! 从 `save` 拆出：`decode_tails`、`decode_legacy`。

use super::*;

pub(super) fn decode_tails(d: &mut Dec<'_>) -> Result<Tails, String> {
    let mut saplings = Saplings::default();
    let mut wild = WildPlants::default();
    let mut extras = Extras::default();
    while !d.is_empty() {
        match d.u32()? {
            SAPLINGS_V1 => {
                for _ in 0..d.u32()? {
                    let pos = read_pos(d)?;
                    let due_ms = d.u64()?;
                    saplings.0.insert(
                        pos,
                        SaplingState {
                            planted_ms: 0,
                            stage: SAPLING_STAGES - 1,
                            due_ms,
                            blocked: None,
                        },
                    );
                }
            }
            SAPLINGS_V2 => {
                for _ in 0..d.u32()? {
                    let pos = read_pos(d)?;
                    let planted_ms = d.u64()?;
                    let stage = d.u8()?;
                    let due_ms = d.u64()?;
                    let blocked = decode_block(d.u8()?)?;
                    saplings.0.insert(
                        pos,
                        SaplingState {
                            planted_ms,
                            stage: stage.min(SAPLING_STAGES - 1),
                            due_ms,
                            blocked,
                        },
                    );
                }
            }
            WILD_V1 => {
                for _ in 0..d.u32()? {
                    let pos = read_pos(d)?;
                    let kind = WildPlantKind::from_code(d.u8()?)
                        .ok_or_else(|| "未知的自然植物类型".to_owned())?;
                    let planted_ms = d.u64()?;
                    let max_height = d.u8()?;
                    let due_ms = d.u64()?;
                    let blocked = decode_block(d.u8()?)?;
                    wild.0.insert(
                        pos,
                        WildPlantState {
                            kind,
                            planted_ms,
                            max_height,
                            due_ms,
                            blocked,
                        },
                    );
                }
            }
            tag => extras.read(tag, d)?,
        }
    }
    Ok((saplings, wild, extras))
}

pub(super) fn decode_legacy(
    bytes: &[u8],
    fresh: &FarmSystem,
) -> Result<(FarmSystem, WaterCache), String> {
    let mut d = Dec::new(bytes);
    d.u32()?;
    let count = d.u32()? as usize;
    // 条数不设上限，预分配按剩余数据夹紧，损坏的条数读到末尾即报错。
    let mut cells = Vec::with_capacity(count.min(bytes.len() / 12));
    for _ in 0..count {
        let pos = read_pos(&mut d)?;
        let soil = Soil::decode(&mut d)?;
        let plot = match d.u8()? {
            0 => None,
            1 => Some(Plot::decode(&mut d)?),
            v => return Err(format!("非法作物存在标志 {v}")),
        };
        cells.push((pos, soil, plot));
    }
    let mut cache = WaterCache::new();
    if !d.is_empty() {
        if d.u32()? != WATER_V1 {
            return Err("未知的农田灌溉缓存版本".into());
        }
        for &(pos, _, _) in &cells {
            match d.u64()? {
                UNSAMPLED => {}
                n if valid_water(pos, n.to_le_bytes()) => {
                    cache.insert(pos, n.to_le_bytes());
                }
                _ => return Err("非法的灌溉计数".into()),
            }
        }
        d.finish()?;
    }
    let mut farm = fresh.clone();
    for (pos, soil, plot) in cells {
        let at = pos_of(pos);
        match plot {
            Some(plot) => farm.adopt(at, plot, soil),
            None => farm.adopt_tilled(at, soil),
        }
        .map_err(|_| "重复的耕地坐标".to_string())?;
    }
    Ok((farm, cache))
}
