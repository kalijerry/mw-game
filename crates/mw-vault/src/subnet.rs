//! 轻量级子网与通道透传路由判定：仅允许经白/黑名单过滤后的原料与成品在主网与子网间交换。

use std::collections::{BTreeMap, BTreeSet};

use crate::federation::NetId;
use crate::media::Medium;
use crate::Key;

/// 资源过滤模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterMode {
    /// 白名单：仅集合内的资源允许通过；空集合表示全部拦截。
    AllowList,
    /// 黑名单：集合内的资源禁止通过；空集合表示全部放行。
    DenyList,
}

/// 按 `(Medium, Key)` 过滤资源进出的规则。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceFilter {
    /// 过滤模式。
    pub mode: FilterMode,
    /// 名单集合。
    pub entries: BTreeSet<(Medium, Key)>,
}

impl Default for ResourceFilter {
    fn default() -> Self {
        Self::allow_all()
    }
}

impl ResourceFilter {
    /// 放行全部资源。
    pub fn allow_all() -> Self {
        Self {
            mode: FilterMode::DenyList,
            entries: BTreeSet::new(),
        }
    }

    /// 拦截全部资源。
    pub fn block_all() -> Self {
        Self {
            mode: FilterMode::AllowList,
            entries: BTreeSet::new(),
        }
    }

    /// 仅放行给定集合内的资源。
    pub fn allow_only(entries: impl IntoIterator<Item = (Medium, Key)>) -> Self {
        Self {
            mode: FilterMode::AllowList,
            entries: entries.into_iter().collect(),
        }
    }

    /// 拦截给定集合内的资源，其余放行。
    pub fn deny(entries: impl IntoIterator<Item = (Medium, Key)>) -> Self {
        Self {
            mode: FilterMode::DenyList,
            entries: entries.into_iter().collect(),
        }
    }

    /// 给定资源是否允许通过该过滤器。
    pub fn allows(&self, medium: Medium, key: Key) -> bool {
        let hit = self.entries.contains(&(medium, key));
        match self.mode {
            FilterMode::AllowList => hit,
            FilterMode::DenyList => !hit,
        }
    }
}

/// 子网与上级网络之间的出入口透传策略。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TunnelPolicy {
    /// 允许从上级网络流入子网的资源（原料）。
    pub inbound: ResourceFilter,
    /// 允许从子网流出到上级网络的资源（成品）。
    pub outbound: ResourceFilter,
    /// 是否允许通道作为中间跳透传其它子网的流量。
    pub passthrough: bool,
}

/// 一条独立子网的拓扑与过滤定义。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subnet {
    /// 子网编号。
    pub id: NetId,
    /// 上级网络编号；`None` 表示根主网。
    pub parent: Option<NetId>,
    /// 与上级网络交换时的过滤与透传策略。
    pub policy: TunnelPolicy,
}

/// 子网注册错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubnetError {
    /// `parent` 指向自身或会形成环路。
    Cycle,
}

/// 子网路由器：确定性判定任意两张网络之间某个资源是否允许流通。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubnetRouter {
    subnets: BTreeMap<NetId, Subnet>,
}

impl SubnetRouter {
    /// 创建空的子网路由器。
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册或更新一条子网定义；拒绝自环或祖先成环。
    pub fn register(&mut self, subnet: Subnet) -> Result<(), SubnetError> {
        if let Some(mut cur) = subnet.parent {
            let mut seen = BTreeSet::from([subnet.id]);
            loop {
                if !seen.insert(cur) {
                    return Err(SubnetError::Cycle);
                }
                match self.subnets.get(&cur).and_then(|s| s.parent) {
                    Some(p) => cur = p,
                    None => break,
                }
            }
        }
        self.subnets.insert(subnet.id, subnet);
        Ok(())
    }

    /// 移除子网定义。
    pub fn remove(&mut self, id: NetId) -> Option<Subnet> {
        self.subnets.remove(&id)
    }

    /// 查询子网定义。
    pub fn get(&self, id: NetId) -> Option<&Subnet> {
        self.subnets.get(&id)
    }

    /// 是否允许 `child` 将指定资源导出到其上级网络。
    pub fn can_export(&self, child: NetId, medium: Medium, key: Key) -> bool {
        self.subnets
            .get(&child)
            .is_some_and(|s| s.parent.is_some() && s.policy.outbound.allows(medium, key))
    }

    /// 是否允许上级网络将指定资源导入 `child`。
    pub fn can_import(&self, child: NetId, medium: Medium, key: Key) -> bool {
        self.subnets
            .get(&child)
            .is_some_and(|s| s.parent.is_some() && s.policy.inbound.allows(medium, key))
    }

    /// 判定 `(medium, key)` 能否从 `from` 经子网边界及透传通道到达 `to`。
    pub fn route_allowed(&self, from: NetId, to: NetId, medium: Medium, key: Key) -> bool {
        if from == to {
            return true;
        }
        let from_chain = self.ancestors(from);
        let to_chain = self.ancestors(to);
        let lca = from_chain.iter().find(|id| to_chain.contains(id)).copied();
        let Some(lca) = lca else {
            return false;
        };
        let up_hops = from_chain
            .iter()
            .take_while(|&&id| id != lca)
            .copied()
            .collect::<Vec<_>>();
        let down_hops = to_chain
            .iter()
            .take_while(|&&id| id != lca)
            .copied()
            .collect::<Vec<_>>();
        let multi_hop = up_hops.len() + down_hops.len() > 1;
        for (i, id) in up_hops.iter().enumerate() {
            let Some(s) = self.subnets.get(id) else {
                return false;
            };
            if !s.policy.outbound.allows(medium, key) {
                return false;
            }
            if multi_hop && i > 0 && !s.policy.passthrough {
                return false;
            }
        }
        for (i, id) in down_hops.iter().enumerate() {
            let Some(s) = self.subnets.get(id) else {
                return false;
            };
            if !s.policy.inbound.allows(medium, key) {
                return false;
            }
            if multi_hop && i > 0 && !s.policy.passthrough {
                return false;
            }
        }
        true
    }

    /// 返回从 `from` 出发可向哪些网络发送 `(medium, key)`，结果按编号升序。
    pub fn reachable_for(&self, from: NetId, medium: Medium, key: Key) -> Vec<NetId> {
        let mut out = BTreeSet::from([from]);
        for &id in self.subnets.keys() {
            if self.route_allowed(from, id, medium, key) {
                out.insert(id);
            }
        }
        out.into_iter().collect()
    }

    fn ancestors(&self, start: NetId) -> Vec<NetId> {
        let mut chain = Vec::new();
        let mut seen = BTreeSet::new();
        let mut cur = Some(start);
        while let Some(id) = cur {
            if !seen.insert(id) {
                break;
            }
            chain.push(id);
            cur = self.subnets.get(&id).and_then(|s| s.parent);
        }
        chain
    }
}
