//! 单机地图提供者：地表列、路标和探头图层。

use super::{orders, ACCOUNT, DIM};
use mw_console_gateway::{MapProvider, ViewSource};
use mw_map::Column;
use mw_map_world::ColumnStore;
use mw_world::Coord;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

/// 单机还没有基地总览数据，先给一份空视图，网页的地图页可用。
pub(super) struct EmptyOverview(pub(super) Arc<orders::Orders>);
impl ViewSource for EmptyOverview {
    fn snapshot(&self, account: u64) -> Result<Vec<u8>, String> {
        if account != ACCOUNT {
            return Err("no_access".to_owned());
        }
        self.0.snapshot()
    }
    fn version(&self) -> u64 {
        1
    }
    fn overview(&self, _account: u64) -> Option<Value> {
        Some(json!({"version": 1, "now_ms": 0, "territories": []}))
    }
}

/// 读已探索地表。没有文件是正常的；文件损坏时从空白开始。
pub(super) fn load_store(file: Option<&std::path::Path>) -> ColumnStore {
    let Some(bytes) = file.and_then(|f| std::fs::read(f).ok()) else {
        return ColumnStore::new();
    };
    ColumnStore::decode(&bytes).unwrap_or_else(|_| ColumnStore::new())
}

/// 游戏线程写、网关线程读的路标与领地图层。
#[derive(Default)]
pub(super) struct Layers {
    pub(super) waypoints: Vec<(String, Coord, Coord)>,
    pub(super) claims: Vec<(Coord, Coord, i32, i32, String)>,
}

pub(super) struct Provider {
    pub(super) store: Arc<ColumnStore>,
    pub(super) layers: Arc<Mutex<Layers>>,
    #[cfg(feature = "factory")]
    pub(super) cameras: Arc<mw_console_gateway::CameraBoard>,
}

impl MapProvider for Provider {
    fn dimensions(&self) -> Vec<String> {
        vec![DIM.to_owned()]
    }
    fn column(&self, _dim: &str, x: Coord, z: Coord) -> Option<Column> {
        self.store.column(x, z)
    }
    fn layer(&self, _account: u64, dim: &str, kind: &str) -> Option<Value> {
        let l = self.layers.lock().ok()?;
        match kind {
            "waypoints" => Some(Value::Array(
                l.waypoints
                    .iter()
                    .map(|(name, x, z)| json!({"x": x, "z": z, "name": name}))
                    .collect(),
            )),
            "claims" if dim == DIM => Some(Value::Array(
                l.claims
                    .iter()
                    .map(|(x, z, w, h, name)| json!({"x": x, "z": z, "w": w, "h": h, "name": name}))
                    .collect(),
            )),
            "claims" => Some(json!([])),
            #[cfg(feature = "factory")]
            "cameras" => Some(Value::Array(self.cameras.markers(_account))),
            #[cfg(not(feature = "factory"))]
            "cameras" => Some(json!([])),
            _ => None,
        }
    }
}
