//! 校验分配结果与有向线流的公开不变量，不依赖求解器内部状态。

use crate::feasible::feasible;
use crate::flow::slot;
use crate::{validate, Detailed, Options};
use mw_power::{AllocInput, LinkKind, TermStatus, Wait};
use std::collections::BTreeMap;

/// 分配结果校验失败时报告的违规类型。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Violation {
    /// 链路流量超限、方向非法、使用了不可用链路，或链路向量长度不匹配；字段为链路下标或实际长度。
    LinkOverCapacity(usize),
    /// 节点净功率不守恒，或输入拓扑校验失败（此时为节点总数）。
    NodeNotBalanced(usize),
    /// 供电端出力越限、状态非正常，或 `source_out` 长度不匹配；字段为供电端下标或实际长度。
    SourceOverCap(usize),
    /// 储能单端口或整台充放越限、状态非正常，或充放向量长度不匹配；字段为储能下标（或主条目下标）或实际长度。
    StoreOverCap(usize),
    /// 同节点同序号端口上的已准入负载总量超出端口容量。
    PortShared {
        /// 端口所属节点下标。
        node: usize,
        /// 节点内的端口序号。
        seq: u32,
    },
    /// 负载准入非整批、标识或长度不匹配、等待原因非法，或被拒负载在其余已批负载不变时仍可供给；字段为负载标识或实际长度。
    PartialBatch(usize),
    /// 非零有向线流图中存在环流。
    CircularFlow,
}

/// Check the public meter and terminal data without trusting the solver.
/// Class assignments aren't part of AllocInput. Maximality is checked
/// against all approved batches with the checker's own max flow.
pub fn check_allocation(i: &AllocInput, d: &Detailed) -> Result<(), Violation> {
    use Violation::*;
    let (s, t, a) = (i.spec, i.topo, &d.allocation);
    if validate(i, &Options::default()).is_err() {
        return Err(NodeNotBalanced(s.nodes));
    }
    if s.sources.len() != a.source_out.len() {
        return Err(SourceOverCap(a.source_out.len()));
    }
    if s.stores.len() != a.store_out.len() || s.stores.len() != a.store_in.len() {
        return Err(StoreOverCap(a.store_out.len().min(a.store_in.len())));
    }
    if s.links.len() != a.link_used.len() || s.links.len() != d.link_flow.len() {
        return Err(LinkOverCapacity(a.link_used.len().min(d.link_flow.len())));
    }
    if i.loads.len() != a.loads.len() {
        return Err(PartialBatch(a.loads.len()));
    }
    let mut net = vec![0i128; s.nodes];
    let mut outgoing = vec![Vec::new(); s.nodes];
    let mut incoming = vec![0usize; s.nodes];
    for (j, l) in s.links.iter().enumerate() {
        let f = d.link_flow[j];
        if f.unsigned_abs() != a.link_used[j]
            || a.link_used[j] > l.capacity
            || f != 0 && !t.link_usable(l)
            || f < 0 && l.kind == LinkKind::Diode
        {
            return Err(LinkOverCapacity(j));
        }
        if f == 0 {
            continue;
        }
        net[l.a] -= i128::from(f);
        net[l.b] += i128::from(f);
        let (from, to) = if f > 0 { (l.a, l.b) } else { (l.b, l.a) };
        outgoing[from].push(to);
        incoming[to] += 1;
    }
    for (j, v) in s.sources.iter().enumerate() {
        let n = a.source_out[j];
        if n == 0 {
            continue;
        }
        if n > v.max_output.min(i.source_avail[j]).min(v.port.capacity())
            || t.source_status[j] != TermStatus::Ok
        {
            return Err(SourceOverCap(j));
        }
        net[v.port.node] += i128::from(n);
    }
    for (j, v) in s.stores.iter().enumerate() {
        let (give, take) = (a.store_out[j], a.store_in[j]);
        if give == 0 && take == 0 {
            continue;
        }
        if give > i.store_avail[j].min(v.port.capacity())
            || take > i.store_room[j].min(v.port.capacity())
            || t.store_status[j] != TermStatus::Ok
        {
            return Err(StoreOverCap(j));
        }
        net[v.port.node] += i128::from(give) - i128::from(take);
        // 多端口储能整台的充放不超过主条目的限额。
        if let Some(k) = slot(s, j) {
            let total = |flow: &[u64]| -> u64 {
                (0..s.stores.len())
                    .filter(|&v| slot(s, v) == Some(k))
                    .map(|v| flow[v])
                    .sum()
            };
            let limit = s.stores[k].port.capacity();
            if total(&a.store_out) > i.store_avail[k].min(limit)
                || total(&a.store_in) > i.store_room[k].min(limit)
            {
                return Err(StoreOverCap(k));
            }
        }
    }
    let mut left = BTreeMap::new();
    let mut granted = Vec::new();
    let mut rejected = Vec::new();
    for (l, r) in i.loads.iter().zip(&a.loads) {
        if l.id != r.id || r.granted != 0 && r.granted != l.demand {
            return Err(PartialBatch(l.id));
        }
        let status = t.load_status(l);
        if status != TermStatus::Ok {
            if r.wait != Wait::Status(status) || r.granted != 0 {
                return Err(PartialBatch(l.id));
            }
            continue;
        }
        let (node, seq) = (l.port.node, l.port.seq);
        let room = left.entry((node, seq)).or_insert(l.port.capacity());
        if r.granted > *room {
            return Err(PortShared { node, seq });
        }
        *room -= r.granted;
        net[node] -= i128::from(r.granted);
        if r.granted == l.demand {
            if r.wait != Wait::None {
                return Err(PartialBatch(l.id));
            }
            granted.push(*l);
        } else {
            if matches!(r.wait, Wait::None | Wait::Status(_))
                || matches!(r.wait,Wait::Link(k) if k>=s.links.len())
            {
                return Err(PartialBatch(l.id));
            }
            rejected.push(*l);
        }
    }
    if let Some(j) = net.iter().position(|n| *n != 0) {
        return Err(NodeNotBalanced(j));
    }
    // Kahn's algorithm on the nonzero directed flow graph, including
    // parallel links: no positive circulation can survive the elimination.
    let mut roots: Vec<_> = (0..s.nodes).filter(|&v| incoming[v] == 0).collect();
    while let Some(v) = roots.pop() {
        for &u in &outgoing[v] {
            incoming[u] -= 1;
            if incoming[u] == 0 {
                roots.push(u)
            }
        }
    }
    if incoming.iter().any(|&n| n > 0) {
        return Err(CircularFlow);
    }
    for l in rejected {
        let room = left[&(l.port.node, l.port.seq)];
        if room < l.demand {
            continue;
        }
        granted.push(l);
        if feasible(i, &granted) {
            return Err(PartialBatch(l.id));
        }
        granted.pop();
    }
    Ok(())
}
