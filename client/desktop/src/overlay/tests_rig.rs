//! 测试帮手：一局本机世界（种子 7，半径 2 的区块）加上界面，给地图生物、远处补图、暂停时钟的测试用。

use super::Overlay;
use crate::gameui::GameUi;
use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_ui::Settings;

pub(super) fn rig() -> (Overlay, VoxelGame, GameUi) {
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
