//! 数据包清单校验、叠加与事务化重载的错误类型。

use std::fmt;

use super::ResourceCategory;

/// 数据包清单校验、叠加或重载错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DataPackError {
    /// 数据包标识符为空、过长或包含非法字符。
    InvalidPackId(String),
    /// 资源条目标识符为空、过长或格式非法。
    InvalidEntryId(String),
    /// 数据包清单格式版本不兼容。
    InvalidFormatVersion {
        /// 出错的数据包 ID。
        pack_id: String,
        /// 清单中声明的版本号。
        found: u32,
        /// 当前宿主期望的版本号。
        expected: u32,
    },
    /// 存在重复的数据包 ID。
    DuplicatePackId(String),
    /// 条目所属分类未在数据包清单中声明。
    UndeclaredCategory {
        /// 出错的数据包 ID。
        pack_id: String,
        /// 未声明的资源分类。
        category: ResourceCategory,
    },
    /// 单条资源内容解析或校验失败。
    ParseFailed {
        /// 出错的数据包 ID。
        pack_id: String,
        /// 出错的资源分类。
        category: ResourceCategory,
        /// 出错的条目标识符。
        entry_id: String,
        /// 失败原因说明。
        reason: String,
    },
}

impl fmt::Display for DataPackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPackId(id) => write!(f, "invalid pack id: {id}"),
            Self::InvalidEntryId(id) => write!(f, "invalid entry id: {id}"),
            Self::InvalidFormatVersion {
                pack_id,
                found,
                expected,
            } => write!(
                f,
                "incompatible format_version for pack '{pack_id}': found {found}, expected {expected}"
            ),
            Self::DuplicatePackId(id) => write!(f, "duplicate pack id: {id}"),
            Self::UndeclaredCategory { pack_id, category } => write!(
                f,
                "pack '{pack_id}' contains entry for undeclared category '{}'",
                category.word()
            ),
            Self::ParseFailed {
                pack_id,
                category,
                entry_id,
                reason,
            } => write!(
                f,
                "failed to parse {}/{entry_id} in pack '{pack_id}': {reason}",
                category.word()
            ),
        }
    }
}

impl std::error::Error for DataPackError {}
