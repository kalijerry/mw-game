//! 当前游戏局的远处地表取样适配：核心实现位于 `mw-far-terrain`。

use crate::VoxelGame;
pub use mw_far_terrain::{FarKey, FarSource, FarSources, FarTerrain, HamletClearings};

impl VoxelGame {
    /// 仅在本机存档装配时绑定，不从网络接受文件名。
    pub fn bind_city_horizon(&mut self, dir: &std::path::Path) {
        self.horizon_changes = Some(Changes {
            root: dir.to_owned(),
            ..Default::default()
        });
        let path = dir.join("city.horizon");
        self.city_horizon = path.is_file().then_some(path);
    }

    /// 仅主世界的本地视野使用城市轮廓。
    pub fn city_horizon(&self) -> Option<&std::path::Path> {
        self.city_horizon
            .as_deref()
            .filter(|_| self.active_dimension().is_main())
    }

    /// 稳定标识活动维度的自然地表取样，返回种子、生成器版本及超平坦标志。
    /// 未知生成器版本或缺少远端种子时，不能复用磁盘上的样本。
    pub fn far_terrain_cache_identity(&self) -> Option<(i64, u32, bool)> {
        if self.city_horizon().is_some() {
            return None;
        }
        self.far_terrain_identity()
            .filter(|&(_, version, _)| matches!(version, 1 | 2))
    }

    /// 远端提供过地形快照时，摘要包含预设标识、版本和全部展开参数。
    pub fn far_landscape_digest(&self) -> Option<u64> {
        let (_, digest) = self.remote_edits.as_ref()?.landscape.as_ref()?;
        Some(*digest)
    }

    fn far_terrain_identity(&self) -> Option<(i64, u32, bool)> {
        let id = self.active_dimension();
        if let Some(edits) = &self.remote_edits {
            // 联机目前只为主维度提供种子和快照。不能自行推断服务端其他维度的预设。
            if !id.is_main() {
                return None;
            }
            let far = edits.far?;
            if edits.landscape.is_some() && (far.2 || far.1 != 1) {
                return None;
            }
            return Some(far);
        }
        let pin = if id.is_main() {
            &self.generator
        } else {
            &self.dims.defs().iter().find(|d| d.id == *id)?.pin
        };
        FarKey::natural(self.seed(), id, pin)
    }

    /// 当前维度的远处地表。无法重建同一套地形定义时不显示远景。
    pub fn far_terrain(&self) -> Option<FarTerrain> {
        if self.city_horizon().is_some() {
            return FarTerrain::new(0, true, 1);
        }
        let (seed, version, flat) = self.far_terrain_identity()?;
        if let Some((definition, _)) = self
            .remote_edits
            .as_ref()
            .and_then(|e| e.landscape.as_ref())
        {
            return FarTerrain::mountains(seed, version, definition).ok();
        }
        FarTerrain::new(seed, flat, version)
    }
}

use mw_world::{Chunk, ChunkPos};
use std::collections::{BTreeMap, BTreeSet};

/// 只保留已确认的本地编辑及其后续权威快照，绕过客户端预测层。
#[derive(Default)]
pub(crate) struct Changes {
    root: std::path::PathBuf,
    dimension: String,
    marked: BTreeSet<ChunkPos>,
    updates: std::sync::Mutex<BTreeMap<ChunkPos, (Chunk, bool)>>,
}

impl Changes {
    pub(crate) fn observe(&mut self, dimension: &str, pos: ChunkPos, chunk: &Chunk, edited: bool) {
        let Ok(updates) = self.updates.get_mut() else {
            return;
        };
        if self.dimension != dimension {
            self.dimension = dimension.to_owned();
            self.marked.clear();
            updates.clear();
        }
        if edited {
            if self.marked.len() >= 4096 {
                self.marked.pop_first();
            }
            self.marked.insert(pos);
        }
        if !edited && !self.marked.contains(&pos) {
            return;
        }
        if updates.len() >= 256 && !updates.contains_key(&pos) {
            updates.pop_first();
        }
        updates.insert(pos, (chunk.clone(), true));
    }
}

impl VoxelGame {
    /// 只由本地存档装配提供的世界目录；联机端无路径。
    pub fn horizon_root(&self) -> Option<&std::path::Path> {
        self.horizon_changes.as_ref().map(|c| c.root.as_path())
    }

    /// 交给远景后台的已确认编辑和邻区块，保留卸载前的最后一份快照。
    pub fn take_horizon_changes(&self) -> BTreeMap<ChunkPos, (Chunk, bool)> {
        let Some(changes) = self
            .horizon_changes
            .as_ref()
            .filter(|c| c.dimension == self.dims.active().as_str())
        else {
            return BTreeMap::new();
        };
        let Ok(mut pending) = changes.updates.lock() else {
            return BTreeMap::new();
        };
        let mut batch = std::mem::take(&mut *pending);
        drop(pending);
        for pos in batch.keys().copied().collect::<Vec<_>>() {
            for dx in -1..=1 {
                for dz in -1..=1 {
                    let p = ChunkPos {
                        x: pos.x + dx,
                        y: pos.y,
                        z: pos.z + dz,
                    };
                    if let std::collections::btree_map::Entry::Vacant(e) = batch.entry(p) {
                        if let Some(c) = self.dim.streamer.world().chunk(p) {
                            e.insert((c.clone(), false));
                        }
                    }
                }
            }
        }
        batch
    }

    /// 用于远景编辑防抖，已离开的区块应立即交付。
    pub fn horizon_loaded(&self, p: ChunkPos) -> bool {
        self.dim.streamer.world().is_loaded(p)
    }
}
