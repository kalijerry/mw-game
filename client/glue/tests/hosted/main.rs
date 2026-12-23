//!
//! 一个主题一个模块。台架见 `mw_net_glue::Stepper`。
//! 在进程内服务上跑的玩法测试，逐拍推进（#3351）。旧单机的测试按主题搬到这里，
//! 在进程内服务上跑的玩法测试，逐拍推进（#3351）。旧单机的测试搬到这里，台架见 `mw_net_glue::Stepper`。
//! 按搬测试的分工一组一个目录：新用例放进本组目录，只在本组的 `mod.rs` 里加 `mod 名字;`。
//! 这个文件不用改。共用帮手在 `common/`。
mod buckets;
mod common;
mod crafter;
mod creatures;
mod determinism;
mod doors;
mod factory;
mod furnaces;
mod hoppers;
mod kit;
mod logistics;
mod offhand;
mod region_disk;
mod saves;
mod stations;
mod survival;
mod vehicles;

pub(crate) use common::*;
