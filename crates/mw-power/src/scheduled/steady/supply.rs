//! 从 `steady` 拆出：截断后的供给快照与分叉树资格检查。

use super::MIN_SOURCES;
use crate::{Grid, Power, TermStatus};

/// 各电源此刻能出多少；各储能此刻能放多少、还能收多少。
pub(super) fn fill_supply(grid: &Grid, out: &mut Vec<(Power, Power)>) {
    out.clear();
    let spec = grid.spec();
    out.reserve((spec.sources.len() + spec.stores.len()).saturating_sub(out.capacity()));
    for (i, s) in spec.sources.iter().enumerate() {
        let most = s.max_output.min(s.port.capacity());
        out.push((grid.source_available(i).min(most), 0));
    }
    for (i, s) in spec.stores.iter().enumerate() {
        let (held, most) = (grid.stored(i), s.port.capacity());
        out.push((held.min(most), (s.capacity - held).min(most)));
    }
}

/// 只数还接着的电源和储能：拆掉的只留编号，重开存档后就没有了，不能影响走哪条规则。
/// 多端口储能的几个口共用限额，名单要靠完整求解。
pub(super) fn splits(grid: &Grid) -> bool {
    let (spec, topo) = (grid.spec(), grid.topology());
    let live = topo.source_status.iter();
    live.filter(|&&s| s == TermStatus::Ok).count() >= MIN_SOURCES
        && !(spec.stores.iter().zip(&topo.store_status))
            .any(|(s, &status)| s.shared.is_some() && status == TermStatus::Ok)
}
