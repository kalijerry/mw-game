//! 页面数据：宿主填好，页面包照着画。

use crate::{Account, Part, Short};

/// 一个管廊站的页面数据。
#[derive(Clone, Debug)]
pub struct ParkView {
    /// 站的种类。
    pub part: Part,
    /// 出口站的优先级。
    pub priority: u8,
    /// 最近一秒经手的流体键。
    pub fluid: Option<String>,
    /// 最近一秒经手的量，毫升。
    pub moved: u64,
    /// 出口站拿不满的原因。
    pub short: Option<Short>,
    /// 气柜的存量和容量。
    pub level: Option<(u64, u64)>,
    /// 全园用能账：流体键和账目。
    pub ledger: Vec<(String, Account)>,
    /// 送到的能量约合多少块煤。
    pub coal: u64,
}
