//! 库网从点击开始的端到端测试（#3728）：新单机的进程内服务端，输入是按键、右键和窗口里的
//! 鼠标点击，命令经桌面端自己的转发发出。`rig` 是台架，其余模块按玩法分。

mod auto_cards;
mod batch_feed;
mod cards;
mod devices;
mod gadgets;
mod memory;
mod orders;
mod patterns;
mod ports;
mod predict;
mod rig;
mod tools;
