//! 测试帮手：进程内服务开一个世界（种子 7），客户端接着它；界面一并装好。给地图生物、远处补图、暂停时钟的测试用。

use super::Overlay;
use crate::gameui::GameUi;
use mw_net_glue::Stepper;
use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_ui::Settings;
use std::path::Path;

/// 在 `dir` 建一个种子 7 的世界，由进程内服务接着开；返回界面、客户端和界面层。
pub(super) fn rig(dir: &Path) -> (Overlay, Stepper, GameUi) {
    mw_network::authority::create_world(dir, 7).unwrap();
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let game = Stepper::open(dir, cfg).unwrap();
    let ui = GameUi::new(Settings::default()).unwrap();
    (Overlay::new(None), game, ui)
}

/// 旧单机局（种子 7，半径 2 的区块）加界面。只给远程时钟搬不过去的用例用，搬完后删。
pub(super) fn local_rig() -> (Overlay, VoxelGame, GameUi) {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let game = VoxelGame::new(7, cfg).unwrap();
    let ui = GameUi::new(Settings::default()).unwrap();
    (Overlay::new(None), game, ui)
}
