//! 宿主专用的驻留变化，外部玩家只能走地形编辑命令。
use super::*;
impl TerrainSystem {
    pub(super) fn mount(&mut self, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let (&action, rest) = bytes.split_first().ok_or("缺少地形操作")?;
        let mut r = Reader::new(rest);
        let [x, y, z] = r.coords()?;
        let p = ChunkPos::new(x, y, z);
        match action {
            0 if r.is_empty() => {
                self.chunks.remove(&p);
                self.fresh.push(TerrainEvent::Dropped(p));
            }
            1 => {
                let mut cells = Vec::with_capacity(CHUNK_VOLUME);
                for _ in 0..CHUNK_VOLUME {
                    let id = r.u32()?;
                    if id as usize >= self.names.names().len() {
                        return Err("未知地形方块".into());
                    }
                    cells.push(BlockId(id));
                }
                if !r.is_empty() {
                    return Err("地形载荷过长".into());
                }
                if self.chunks.contains_key(&p) {
                    return Err("不得替换驻留中的地形".into());
                }
                // 挂载时即收拢，让地形、快照、发布、工厂镜像和客户端共享同一份逐格数据。
                let mut chunk = Chunk::from_cells(&cells);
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
