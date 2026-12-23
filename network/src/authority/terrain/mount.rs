//! 宿主专用的驻留变化，外部玩家只能走地形编辑命令。
use super::*;

// 0 卸载，1 逐格编号，2 留给成批编辑。3 用一个字节存调色板长度减一，
// 接着是各项的方块编号。单色块到此为止，混合块再跟每格一个字节的下标。
const COMPACT: u8 = 3;
const SLOTS: usize = u8::MAX as usize + 1;

pub(super) fn is_command(player: u64, payload: &[u8]) -> bool {
    player == 0 && matches!(payload.first().copied(), Some(0 | 1 | COMPACT))
}

pub(in crate::authority) fn encode(pos: ChunkPos, chunk: Option<&Chunk>) -> Vec<u8> {
    let mut out = Vec::with_capacity(32);
    out.push(0);
    mw_coord::put3(&mut out, [pos.x, pos.y, pos.z]);
    let Some(chunk) = chunk else { return out };
    let palette = chunk.palette();
    let live = chunk.present().count();
    if live == 1 {
        let first = chunk.present().next().expect("只有一种方块");
        out[0] = COMPACT;
        out.push(0);
        out.extend(first.0.to_le_bytes());
    } else if palette.len() <= SLOTS && live == palette.len() {
        out[0] = COMPACT;
        out.push((palette.len() - 1) as u8);
        out.reserve(palette.len() * 4 + CHUNK_VOLUME);
        for id in palette {
            out.extend(id.0.to_le_bytes());
        }
        out.extend((0..CHUNK_VOLUME).map(|i| chunk.palette_index(i) as u8));
    } else {
        // 调色板过宽或还有废弃项时沿用原格式，只传仍用到的编号。
        out[0] = 1;
        out.reserve(CHUNK_VOLUME * 4);
        for (_, id) in chunk.iter() {
            out.extend(id.0.to_le_bytes());
        }
    }
    out
}

/// 两种格式共用编号校验、建块和收拢。调色板次序和修订号都与原来的逐格写法一致。
fn decode(action: u8, bytes: &[u8], names: usize) -> Result<Chunk, String> {
    let (n, body) = if action == COMPACT {
        let (&last, body) = bytes.split_first().ok_or("缺少地形调色板")?;
        (usize::from(last) + 1, body)
    } else {
        (CHUNK_VOLUME, bytes)
    };
    let (entries, slots) = body.split_at_checked(n * 4).ok_or("地形编号不全")?;
    let indexed = action == COMPACT && n > 1;
    let expected = if indexed { CHUNK_VOLUME } else { 0 };
    if slots.len() != expected {
        return Err("地形载荷长度不符".into());
    }
    let mut r = Reader::new(entries);
    let mut ids = Vec::with_capacity(n);
    for _ in 0..n {
        let id = BlockId(r.u32()?);
        if id.0 as usize >= names {
            return Err("未知地形方块".into());
        }
        if action == COMPACT && ids.contains(&id) {
            return Err("重复地形方块".into());
        }
        ids.push(id);
    }
    if n == 1 {
        if ids[0] == mw_world::AIR {
            return Ok(Chunk::default());
        }
        ids.resize(CHUNK_VOLUME, ids[0]);
    } else if indexed {
        let mut cells = Vec::with_capacity(CHUNK_VOLUME);
        let mut seen = [false; SLOTS];
        for &slot in slots {
            let slot = usize::from(slot);
            cells.push(*ids.get(slot).ok_or("地形调色板下标越界")?);
            seen[slot] = true;
        }
        if seen[..n].contains(&false) {
            return Err("地形调色板含未使用的编号".into());
        }
        ids = cells;
    }
    Ok(Chunk::from_cells(&ids))
}

impl TerrainSystem {
    pub(super) fn mount(&mut self, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let (&action, mut rest) = bytes.split_first().ok_or("缺少地形操作")?;
        let [x, y, z] = mw_coord::take3(&mut rest).map_err(|e| e.to_string())?;
        let p = ChunkPos::new(x, y, z);
        match action {
            0 if rest.is_empty() => {
                self.chunks.remove(&p);
                self.fresh.push(TerrainEvent::Dropped(p));
            }
            1 | COMPACT => {
                let mut chunk = decode(action, rest, self.names.names().len())?;
                if self.chunks.contains_key(&p) {
                    return Err("不得替换驻留中的地形".into());
                }
                // 挂载时即收拢，让地形、快照、发布、工厂镜像和客户端共享同一份逐格数据。
                chunk.condense();
                self.chunks.insert(p, chunk);
                self.fresh.push(TerrainEvent::Mounted(p));
            }
            _ => return Err("无效的地形操作".into()),
        }
        self.snapshot_dirty.insert(p);
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests;
