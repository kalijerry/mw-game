//! 自动玩家：不开窗口，像真人一样用键鼠输入和背包点选把一局生存从空手往后推，
//! 记下每一步花的游戏时间、点击次数、等待和卡住的原因。
//!
//! 规矩：只走玩家能走的入口（每帧输入、背包与容器动作、机器窗口上的按钮），不改世界、不发物品、
//! 不传送。看得见的矿才算知道，挖开以后才知道后面是什么。
//!
//! 分工：
//! - [`sources`] 把配方翻成做法，[`know`] 给每样东西估价；[`goals`] 是要依次做到的里程碑。
//! - [`bot`] 是身体，[`hands`] 是背包；[`path`] 找路，[`walk`] 照着走。
//! - [`sense`] 记见闻，[`sight`] 判断看不看得见；[`search`] 找东西，[`gather`] 挖。
//! - [`make`] 合成，[`furnace`] 烧炼，[`plant`] 摆设备，[`mold`] 想铸造的槽，[`power`] 接电，[`rigs`] 大机器配套与库网站点，[`machine`] 用机器。
//! - [`voyage`] 规划远外域航行与采钨/铀，[`endgame`] 负责终局微粒、致密核、星核燃料与跃迁门点火。
//! - `link` 接进程内服务，`station` 读写机器。
//! - `fluid` 摆泵接管，照流体配方做东西。
//! - [`plan_plant`] 把一样东西的做法树（含整厂工序）排成文字。
//! - [`works`] 照图纸建整座厂房，接墙外的水电并投产。
//! - [`fight`] 应付敌怪，[`night`] 过夜和收尸；[`diary`] 记账并写报告，[`batch`] 做多种子汇总与门禁判定。
#![warn(missing_docs)]

pub mod base_play;
pub mod batch;
pub mod bot;
mod collector;
pub mod diary;
pub mod endgame;
pub mod fight;
mod fluid;
mod foundry;
pub mod furnace;
pub mod gather;
pub mod goals;
pub mod goals_base;
pub mod goals_factory;
pub mod goals_light;
pub mod goals_side;
pub mod goals_sky;
pub mod hands;
mod head_start;
mod hunt;
pub mod know;
mod ledge;
mod link;
pub mod machine;
pub mod make;
pub mod mold;
pub mod night;
pub mod path;
pub mod plan_plant;
pub mod plant;
pub mod power;
pub mod pregather;
pub mod rigs;
pub mod search;
pub mod sense;
mod server;
pub mod sight;
mod sky;
pub mod sources;
mod stash;
mod station;
mod swim;
pub mod vault_order;
pub mod voyage;
pub mod walk;
mod wind;
pub mod works;
