//! 版本化紧凑小端稀疏存档与增量快照二进制编解码（S07 / #3582 填充实现）。
//!
//! 不引入 `serde`；遇到截断、非法字节、超限条目数或未知高版本时必须返回 [`ArmorError::Codec`]。
use crate::config::ArmorBudgetConfig;
use crate::delta::ArmorDelta;
use crate::state::ArmorState;
use crate::types::ArmorError;

/// 当前装甲二进制存档格式版本号。
pub const ARMOR_CODEC_VERSION: u16 = 1;

/// 将运行期稀疏 [`ArmorState`] 编码为版本化小端字节流（待 S07 实现）。
pub fn encode_state(_state: &ArmorState) -> Vec<u8> {
    todo!("S07 (#3582) 实现稀疏存档编码")
}

/// 将版本化小端字节流解码为运行期稀疏 [`ArmorState`]（待 S07 实现）。
///
/// # Errors
///
/// 输入截断、版本不支持、条目超限或含非法字段时返回 [`ArmorError::Codec`]。
pub fn decode_state(_bytes: &[u8], _budget: &ArmorBudgetConfig) -> Result<ArmorState, ArmorError> {
    todo!("S07 (#3582) 实现稀疏存档解码")
}

/// 将量化增量快照 [`ArmorDelta`] 编码为紧凑小端字节流（待 S07 实现）。
pub fn encode_delta(_delta: &ArmorDelta) -> Vec<u8> {
    todo!("S07 (#3582) 实现增量快照编码")
}

/// 将紧凑小端字节流解码为量化增量快照 [`ArmorDelta`]（待 S07 实现）。
///
/// # Errors
///
/// 输入截断、版本不支持、条目超限或含重复/非法标识时返回 [`ArmorError::Codec`]。
pub fn decode_delta(_bytes: &[u8], _budget: &ArmorBudgetConfig) -> Result<ArmorDelta, ArmorError> {
    todo!("S07 (#3582) 实现增量快照解码")
}
