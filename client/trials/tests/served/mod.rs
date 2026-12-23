//! 场景测试经本地服务读写：机器和站点的状态以服务端为准。

#![allow(dead_code)]

use mw_network::authority::{AuthorityConfig, AuthorityGrants, AuthorityService, Scene};
use mw_packs::{describe_site, SitePage};
use mw_world::{BlockPos, ChunkPos, Coord};
use mw_worldgen::FLAT_SURFACE;
use std::path::PathBuf;
use std::sync::Arc;

/// 场景坐标：y 相对地面。
pub fn at(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, FLAT_SURFACE as Coord + y, z)
}

fn arr(p: BlockPos) -> [Coord; 3] {
    [p.x, p.y, p.z]
}

pub struct Served {
    service: Arc<AuthorityService>,
    dir: PathBuf,
}

impl Served {
    /// 搭好场景 `id` 再开服。
    pub fn trial(id: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mw-trial-{id}-{}", std::process::id()));
        mw_trials::build(id, &dir).unwrap();
        let origin = [ChunkPos::new(0, 0, 0)].into();
        let grants = AuthorityGrants::for_owner(&[0; 32], "test", origin).unwrap();
        let service = AuthorityService::open(AuthorityConfig::from_saved(&dir, grants)).unwrap();
        Self { service, dir }
    }

    pub fn stage<R: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Scene<'_>) -> R + Send + 'static,
    ) -> R {
        self.service.stage(move |scene| Ok(work(scene))).unwrap()
    }

    /// 走和 `frames` 个画面帧（每秒 60 帧）一样长的游戏时间。
    pub fn frames(&self, frames: usize) {
        self.stage(move |s| s.beats(frames.div_ceil(3)).unwrap());
    }

    /// `p` 处站点的页面，和界面上看到的同一套描述。
    pub fn page(&self, p: BlockPos) -> SitePage {
        self.stage(move |s| {
            let factory = s.factory().unwrap();
            let sites = factory.sites.as_ref().unwrap();
            let mut page = describe_site(sites.sim(), arr(p)).expect("站点页");
            page.add_stock(&factory.site_tray(p));
            page
        })
    }

    pub fn press(&self, p: BlockPos, key: &str) {
        let key = key.to_owned();
        self.stage(move |s| s.press(arr(p), &key).unwrap());
    }

    pub fn feed(&self, p: BlockPos, item: &str, n: u32) {
        let item = item.to_owned();
        self.stage(move |s| s.feed(arr(p), &item, n).unwrap());
    }

    pub fn command(&self, target: &str, op: &str, p: BlockPos, args: &str) {
        let [target, op, args] = [target, op, args].map(str::to_owned);
        self.stage(move |s| {
            let sites = s.factory().unwrap().sites.as_mut().unwrap();
            sites.command(&target, &op, p, &args).unwrap();
        });
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        self.service.close();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
