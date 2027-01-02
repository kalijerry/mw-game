//! 远程联机区块来源：异步请求授权场景，权威快照由主线程安装。

use mw_network::authority::{FarLand, MapRules};
use mw_world::{Chunk, ChunkPos, ChunkSource, WaterTones};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, RwLock};
use tokio::sync::mpsc;

/// 实现 [`ChunkSource`] 的远程区块请求与缓存源。
///
/// 区块流只使用异步接口。权威快照经主线程按序安装，不让旧缓存或占位块参与碰撞。
pub struct RemoteChunkSource {
    pub(crate) far: RwLock<Option<Arc<crate::far::Link>>>,
    cache: RwLock<HashMap<ChunkPos, Chunk>>,
    tones: RwLock<HashMap<ChunkPos, WaterTones>>,
    req_tx: mpsc::UnboundedSender<ChunkPos>,
    /// 服务端开放的水平、上下半径（区块），0 表示还不知道。
    view: AtomicU16,
    /// 服务端给的远景种子。
    land: RwLock<Option<FarLand>>,
    /// 服主对地图功能的限制。
    map_rules: RwLock<MapRules>,
}

impl RemoteChunkSource {
    /// 创建远程区块源及其对应的非阻塞请求接收端。
    pub fn pair() -> (Arc<Self>, mpsc::UnboundedReceiver<ChunkPos>) {
        let (req_tx, req_rx) = mpsc::unbounded_channel();
        (
            Arc::new(Self {
                far: RwLock::default(),
                cache: RwLock::new(HashMap::new()),
                tones: RwLock::new(HashMap::new()),
                req_tx,
                view: AtomicU16::new(0),
                land: RwLock::new(None),
                map_rules: RwLock::default(),
            }),
            req_rx,
        )
    }

    pub(crate) fn set_open_view(&self, view: [u8; 2]) {
        self.view.store(u16::from_le_bytes(view), Ordering::Relaxed);
    }

    /// 服务端开放的水平、上下半径；还没收到出生回复时为 `None`。
    pub(crate) fn open_view(&self) -> Option<[u8; 2]> {
        let view = self.view.load(Ordering::Relaxed).to_le_bytes();
        (view[0] > 0).then_some(view)
    }

    /// 服务端开放的水平半径；还没收到出生回复时为 `None`。
    pub(crate) fn open_radius(&self) -> Option<i32> {
        self.open_view().map(|[h, _]| i32::from(h))
    }

    pub(crate) fn set_land(&self, land: Option<FarLand>) {
        if let Ok(mut guard) = self.land.write() {
            *guard = land;
        }
    }

    pub(crate) fn set_map_rules(&self, rules: MapRules) {
        if let Ok(mut guard) = self.map_rules.write() {
            *guard = rules;
        }
    }

    pub(crate) fn map_rules(&self) -> MapRules {
        self.map_rules.read().map(|r| r.clone()).unwrap_or_default()
    }

    pub(crate) fn land(&self) -> Option<FarLand> {
        self.land.read().ok()?.clone()
    }

    /// 更新缓存中的远端权威区块副本，供后续卸载重载时立即命中。
    pub(crate) fn insert_cached(&self, pos: ChunkPos, chunk: &Chunk) {
        if let Ok(mut guard) = self.cache.write() {
            guard.insert(pos, chunk.clone());
        }
    }

    /// 记下服务端随区块给的水色；`None` 表示原色。
    pub(crate) fn set_water_tones(&self, pos: ChunkPos, tones: Option<WaterTones>) {
        if let Ok(mut guard) = self.tones.write() {
            match tones {
                Some(t) => guard.insert(pos, t),
                None => guard.remove(&pos),
            };
        }
    }

    pub(crate) fn remove_cached(&self, pos: ChunkPos) -> bool {
        self.cache
            .write()
            .is_ok_and(|mut guard| guard.remove(&pos).is_some())
    }

    /// 缓存锁异常时无法证实区块不存在，按可能已有缓存处理。
    pub(crate) fn may_have_cached(&self, pos: ChunkPos) -> bool {
        self.cache
            .read()
            .map_or(true, |cache| cache.contains_key(&pos))
    }

    /// 清空已缓存的区块数据。
    pub(crate) fn clear_cache(&self) {
        if let Ok(mut link) = self.far.write() {
            *link = None;
        }
        if let Ok(mut guard) = self.cache.write() {
            guard.clear();
        }
        if let Ok(mut guard) = self.tones.write() {
            guard.clear();
        }
    }
}

impl ChunkSource for RemoteChunkSource {
    fn deferred(&self) -> bool {
        true
    }

    fn water_tones(&self, pos: ChunkPos) -> Option<WaterTones> {
        self.tones.read().ok()?.get(&pos).copied()
    }

    fn try_generate(&self, pos: ChunkPos) -> Option<Chunk> {
        let _ = self.req_tx.send(pos);
        None
    }

    fn generate(&self, pos: ChunkPos) -> Chunk {
        let _ = self.req_tx.send(pos);
        self.cache
            .read()
            .ok()
            .and_then(|guard| guard.get(&pos).cloned())
            .unwrap_or_default()
    }
}
