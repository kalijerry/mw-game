//! 从完整配置命令的编解码边界求当前入口或出口能保存的源码长度。

use super::{rule_item, BlockPos, KIND_CONFIGURE, MAX_SOURCE, SCRIPT_PREFIX};
use mw_net::AuthorityCommand;

pub(super) fn command_fits(pos: BlockPos, item: String) -> bool {
    // 修订号由发送端填写，固定宽度不影响长度。
    let cmd = AuthorityCommand::Factory {
        pos: [pos.x, pos.y, pos.z],
        kind: KIND_CONFIGURE,
        item,
        count: 1,
        expect_rev: 0,
    };
    cmd.encode()
        .and_then(|bytes| AuthorityCommand::decode(&bytes))
        .is_ok_and(|decoded| decoded == cmd)
}

pub(super) fn source_limit(pos: BlockPos, exit: Option<u8>) -> usize {
    // 命令总上限未公开。固定位置、出口和前缀后，仅源码字节数影响长度，
    // 二分时同时覆盖编码端和解码端限制。每次打开窗口只计算一次。
    let mut low = 0;
    let mut high = MAX_SOURCE;
    while low < high {
        let mid = (low + high).div_ceil(2);
        let rule = format!("{SCRIPT_PREFIX}{}", "x".repeat(mid));
        if command_fits(pos, rule_item(exit, &rule)) {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    low
}
