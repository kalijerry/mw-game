//! 网页监控的服务端一侧：探头清单、观看权限和画面采样。
//!
//! 权威线程每刻调用 [`Feed::publish_cameras`]；只有有人看着且到了节拍的探头才采样。
//! 权限与地图迷雾一致：账户所在队伍到过探头所在区块，才能看这台探头（服务端还没有领地数据）。

use super::blocks::Loaded;
use super::fog::FogStore;
use super::Feed;
use mw_camera::{Actor, ActorKind};
use mw_console_gateway::{CameraInfo, CameraProvider};
use mw_factory_host::{camera_volume, FactoryState};
use mw_map_world::BlockSource;
use mw_world::{BlockPos, Chunk, ChunkPos};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Default)]
struct Listed {
    cameras: Vec<CameraInfo>,
    block_names: Vec<String>,
}

/// 网关线程读的探头清单。
pub(super) struct ServerCameras {
    fog: Arc<FogStore>,
    listed: Mutex<Listed>,
}

impl ServerCameras {
    pub(super) fn new(fog: Arc<FogStore>) -> Self {
        Self {
            fog,
            listed: Mutex::default(),
        }
    }

    fn listed(&self) -> MutexGuard<'_, Listed> {
        self.listed.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn set_block_names(&self, names: Vec<String>) {
        self.listed().block_names = names;
    }
}

impl CameraProvider for ServerCameras {
    fn cameras(&self, account: u64) -> Vec<CameraInfo> {
        let fog = self.fog.team(account);
        self.listed()
            .cameras
            .iter()
            .filter(|c| fog.is_explored(c.pos[0] >> 4, c.pos[2] >> 4))
            .cloned()
            .collect()
    }

    fn block_names(&self) -> Vec<String> {
        self.listed().block_names.clone()
    }
}

fn id_of(pos: BlockPos) -> String {
    format!("{}_{}_{}", pos.x, pos.y, pos.z)
}

impl Feed {
    /// 更新探头清单，并给有人看的探头出一帧。`players` 在画面里只是匿名轮廓。
    pub fn publish_cameras(
        &self,
        factory: &FactoryState,
        game_ms: u64,
        chunks: &BTreeMap<ChunkPos, Chunk>,
        players: &[[f32; 3]],
    ) {
        let cameras = factory.cameras();
        let listed: Vec<CameraInfo> = cameras
            .iter()
            .map(|(pos, v)| CameraInfo {
                id: id_of(*pos),
                name: v.name.clone(),
                pos: [pos.x, pos.y, pos.z],
                powered: v.powered,
            })
            .collect();
        self.shared.cameras().listed().cameras = listed;
        let hub = self.shared.camera_hub();
        let terrain = Loaded {
            chunks,
            registry: &self.registry,
        };
        for id in hub.watched() {
            let Some((pos, view)) = cameras.iter().find(|(p, _)| id_of(*p) == id) else {
                // 探头拆掉了。
                hub.dark(&id, game_ms);
                continue;
            };
            if !view.powered {
                hub.dark(&id, view.last_on_ms);
                continue;
            }
            if !hub.due(&id, game_ms) {
                continue;
            }
            let volume = camera_volume(*pos, view);
            let mut scene = factory.camera_scene(&volume);
            scene.actors = players
                .iter()
                .map(|feet| Actor {
                    pos: feet.map(|v| (v * 32.0).floor() as i32),
                    kind: ActorKind::Player,
                })
                .collect();
            let block = |[x, y, z]: [i32; 3]| {
                terrain
                    .block(BlockPos::new(x, y, z))
                    .and_then(|b| u16::try_from(b.0).ok())
                    .unwrap_or(0)
            };
            hub.update(&id, game_ms, volume, block, |_| true, scene);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_teams_that_have_been_there_see_a_camera() {
        let fog = Arc::new(FogStore::default());
        fog.explore(3, 0, 0);
        let provider = ServerCameras::new(fog);
        provider.listed().cameras = [[1, 64, 1], [200, 64, 1]]
            .map(|pos| CameraInfo {
                id: id_of(BlockPos::new(pos[0], pos[1], pos[2])),
                name: String::new(),
                pos,
                powered: true,
            })
            .to_vec();
        let ids = |account| -> Vec<String> {
            provider
                .cameras(account)
                .into_iter()
                .map(|c| c.id)
                .collect()
        };
        assert_eq!(ids(3), ["1_64_1"]);
        assert!(ids(4).is_empty());
    }
}
