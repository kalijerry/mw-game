//! 从 `overlay` 拆出：`save`、`load_vitals`、`start_audio` 等。

use super::*;

impl Overlay {
    /// 存地图里改过的区域，`durable` 时等落盘。路标在路标域里，由
    /// [`Overlay::flush_waypoints`] 随存档批次写出。
    pub fn save(&mut self, durable: bool) -> Vec<String> {
        self.map_store.save(&self.dim, &mut self.cache, durable)
    }

    /// 体征与饮食随开档的玩家记录还原；保存由宿主统一暂存，见 `VoxelUi::stage`。
    pub fn load_vitals(&self, game: &mut mw_play::VoxelGame) {
        persist::load_vitals(game);
    }

    /// 接上声卡和资源包里的音效。开一局时调用一次；测试不调用，保持无声。
    pub fn start_audio(&mut self, pack: Option<PathBuf>) {
        self.start_audio_with_device(pack, None);
    }

    /// 接上指定输出设备的声卡和资源包里的音效（`None` 表示默认设备）。
    pub fn start_audio_with_device(&mut self, pack: Option<PathBuf>, device: Option<&str>) {
        self.sfx = crate::sfx::Sfx::open_with_device(pack, device);
    }

    /// 每帧一次，需要可写的游戏：执行网页排进来的订单与单机领地命令。
    pub fn run_web_orders(&mut self, game: &mut mw_play::VoxelGame) {
        if let Some(web) = &self.web {
            web.run_orders(game);
        }
    }

    /// 每帧一次：同步环境时钟，刷新地图缓存。帧率由窗口按实际展示间隔提供。
    pub fn update(&mut self, game: &mw_play::VoxelGame, _dt: f32, now: f64, _paused: bool) {
        self.now = now;
        self.follow_dimension(game);
        self.clock.sync_from_environment(&game.environment_view());
        self.clock.freeze(game.time_frozen());
        if let Some(web) = &mut self.web {
            web.tick(game, &self.waypoints);
        }
        self.info.read(game);
        self.lights.read(game);
        self.update_maps(game);
    }
}
