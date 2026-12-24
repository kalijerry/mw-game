//! 门、活板、栅栏门、推拉门、卷帘与布帘的右键开合：薄适配，规则在 `mw-mod-blocks`。
//!
//! 本机只传入钥匙（创造模式视为有）与门洞内的玩家身体，开合结果直接写本机世界并重画网格。
//! 联机时这类方块仍由服务端裁决，本机暂不预测。

mod archive;
pub(crate) mod ruins;

use crate::game::VoxelGame;

impl VoxelGame {}
