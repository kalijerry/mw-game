//! 记录开着时，隔一会儿把有了结论的操作的服务端记录取回来，放进同一个记录器。

use super::vehicles::Watching;
use super::Worker;
use mw_network::authority::MAX_OP_RECORDS;
use mw_optrace::{Kind, OpLog};
use std::collections::HashSet;
use std::time::Duration;

/// 多久看一次。
const EVERY: Duration = Duration::from_secs(1);

/// 有了结论、还没问过的操作号。
fn waiting(ops: &OpLog, asked: &HashSet<u64>) -> Vec<u64> {
    let events = ops.events();
    let done = events.iter().filter(|e| e.kind == Kind::Reply && e.op != 0);
    let mut fresh: Vec<u64> = done
        .map(|e| e.op)
        .filter(|op| !asked.contains(op))
        .collect();
    fresh.sort_unstable();
    fresh.dedup();
    fresh.truncate(MAX_OP_RECORDS);
    fresh
}

impl Worker {
    pub(super) fn watch_op_records(&self) -> Watching {
        let (client, mode, ops) = (self.client.clone(), self.cfg.mode, self.ops.clone());
        Watching::new(tokio::spawn(async move {
            if !mw_optrace::AVAILABLE {
                return;
            }
            let mut asked = HashSet::new();
            loop {
                tokio::time::sleep(EVERY).await;
                if !ops.enabled() {
                    continue;
                }
                let fresh = waiting(&ops, &asked);
                if fresh.is_empty() {
                    continue;
                }
                match client.fetch_op_records(mode, &fresh).await {
                    Ok(Some(records)) => ops.record_server(&records),
                    // 服主没授权：这一局不再问。
                    Ok(None) => return,
                    // 掉线或服务端太旧：这批放过，下一批再试。
                    Err(_) => {}
                }
                asked.extend(fresh);
            }
        }))
    }
}
