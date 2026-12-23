//! 迁移流程与宿主之间的边界类型：容器解码适配器与升级提示事件。
use crate::legacy::Legacy;

/// 迁移过程产生的原始提示事件，由上层按当前语言转换为界面文案。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationNotice {
    /// 升级完成，可能附带备份路径。
    Migrated(Option<String>),
    /// 升级已回滚，附带失败原因。
    RolledBack(String),
    /// 迁移期间隔离的文件名。
    Quarantined(String),
    /// 清理旧备份失败。
    CleanupFailed(String),
}

/// 将 `mw_migrate::Report` 转换为与宿主解耦的提示列表。
pub fn migrate_report_notices(report: &mw_migrate::Report) -> Vec<MigrationNotice> {
    let mut notices = Vec::new();
    match &report.outcome {
        mw_migrate::Outcome::Migrated => {
            notices.push(MigrationNotice::Migrated(report.backup.clone()));
        }
        mw_migrate::Outcome::RolledBack(reason) => {
            notices.push(MigrationNotice::RolledBack(reason.clone()));
        }
        mw_migrate::Outcome::NoOp | mw_migrate::Outcome::Refused(_) => {}
    }
    notices.extend(
        report
            .quarantined
            .iter()
            .cloned()
            .map(MigrationNotice::Quarantined),
    );
    if let Some(warn) = &report.cleanup_warning {
        notices.push(MigrationNotice::CleanupFailed(warn.clone()));
    }
    notices
}

/// 宿主持有的容器与锁定状态适配器，供迁移流程在不依赖具体容器集合的情况下预检和重编码。
pub trait ContainerTarget {
    /// 当前写出的箱子域版本号。
    fn chests_version(&self) -> u8;
    /// 当前写出的熔炉域版本号。
    fn furnaces_version(&self) -> u8;
    /// 容器锁域的存档键名。
    fn locks_state_key(&self) -> &str;
    /// 解码容器锁域字节并装入宿主状态。
    fn decode_locks(&mut self, bytes: &[u8]) -> Result<(), String>;
    /// 使用历史编号表解码箱子域字节并装入宿主状态。
    fn decode_chests(&mut self, bytes: &[u8], legacy: &mut Legacy<'_>) -> Result<(), String>;
    /// 将宿主当前箱子状态编码为现行版本字节。
    fn encode_chests(&self) -> Result<Vec<u8>, String>;
    /// 解码熔炉域字节并装入宿主状态。
    fn decode_furnaces(&mut self, bytes: &[u8]) -> Result<(), String>;
    /// 将宿主当前熔炉状态编码为现行版本字节。
    fn encode_furnaces(&self) -> Result<Vec<u8>, String>;
    /// 校验箱子与熔炉坐标不重叠。
    fn validate_positions(&self) -> Result<(), String>;
}
