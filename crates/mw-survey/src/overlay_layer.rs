//! 矿脉与地下流体脉地图叠加层筛选、矩形查询、集合管理与二进制编解码。

use crate::map_overlay::{SiteOverlayNode, VeinStatus};
use crate::{Layer, SiteKey, SiteKind};
use mw_coord::Coord;
use mw_save::{Reader, Writer};
use std::collections::{BTreeMap, BTreeSet};

const OVERLAY_VERSION: u8 = 1;

/// 矿脉/流体脉叠加筛选条件。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OverlayFilter {
    /// 可选矿种/流体名白名单（匹配主矿种或任意副矿种）。
    pub species: Option<BTreeSet<String>>,
    /// 可选子串搜索词（大小写不敏感匹配主/副矿种）。
    pub query: Option<String>,
    /// 可选开采状态白名单。
    pub statuses: Option<BTreeSet<VeinStatus>>,
    /// 可选场地类型白名单。
    pub kinds: Option<BTreeSet<SiteKind>>,
}

impl OverlayFilter {
    /// 判断节点是否符合当前筛选条件。
    pub fn matches(&self, node: &SiteOverlayNode) -> bool {
        if let Some(kinds) = &self.kinds {
            if !kinds.contains(&node.kind) {
                return false;
            }
        }
        if let Some(statuses) = &self.statuses {
            if !statuses.contains(&node.status) {
                return false;
            }
        }
        if let Some(species) = &self.species {
            if !species.iter().any(|name| node.has_species(name)) {
                return false;
            }
        }
        if let Some(q) = &self.query {
            let needle = q.trim().to_ascii_lowercase();
            if !needle.is_empty() {
                let hit_primary = node.primary.to_ascii_lowercase().contains(&needle);
                let hit_sec = node
                    .secondary
                    .iter()
                    .any(|s| s.to_ascii_lowercase().contains(&needle));
                if !hit_primary && !hit_sec {
                    return false;
                }
            }
        }
        true
    }
}

/// 水平矩形查询区域（闭区间，64 位 `Coord`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RectQuery {
    /// X 下界（含）。
    pub min_x: Coord,
    /// X 上界（含）。
    pub max_x: Coord,
    /// Z 下界（含）。
    pub min_z: Coord,
    /// Z 上界（含）。
    pub max_z: Coord,
}

impl RectQuery {
    /// 由任意对角两点构造规范化矩形区域。
    pub const fn from_corners(a: [Coord; 2], b: [Coord; 2]) -> Self {
        let (min_x, max_x) = if a[0] <= b[0] {
            (a[0], b[0])
        } else {
            (b[0], a[0])
        };
        let (min_z, max_z) = if a[1] <= b[1] {
            (a[1], b[1])
        } else {
            (b[1], a[1])
        };
        Self {
            min_x,
            max_x,
            min_z,
            max_z,
        }
    }

    /// 矩形是否包含水平点 `(x, z)`。
    pub const fn contains_point(&self, x: Coord, z: Coord) -> bool {
        x >= self.min_x && x <= self.max_x && z >= self.min_z && z <= self.max_z
    }

    /// 矩形是否与以 `(cx, cz)` 为圆心、半径为 `radius` 的水平圆相交。
    pub fn intersects_circle(&self, cx: Coord, cz: Coord, radius: u32) -> bool {
        let clamped_x = cx.clamp(self.min_x, self.max_x);
        let clamped_z = cz.clamp(self.min_z, self.max_z);
        let dx = u128::from(cx.abs_diff(clamped_x));
        let dz = u128::from(cz.abs_diff(clamped_z));
        let r = u128::from(radius);
        dx.saturating_mul(dx).saturating_add(dz.saturating_mul(dz)) <= r.saturating_mul(r)
    }
}

/// 矿脉/流体脉叠加层集合（按 [`SiteKey`] 升序存储并去重）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OverlayLayer {
    nodes: BTreeMap<SiteKey, SiteOverlayNode>,
}

impl OverlayLayer {
    /// 插入或按确定性规则合并一个节点。
    pub fn upsert(&mut self, node: SiteOverlayNode) {
        let node = node.normalized();
        let key = node.key();
        self.nodes
            .entry(key)
            .and_modify(|prev| *prev = prev.merged(&node))
            .or_insert(node);
    }

    /// 获取指定键的节点。
    pub fn get(&self, key: &SiteKey) -> Option<&SiteOverlayNode> {
        self.nodes.get(key)
    }

    /// 返回节点总数。
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// 切换指定节点的状态；仅在 `at_ms >= node.updated_ms` 时生效。
    pub fn set_status(&mut self, key: &SiteKey, status: VeinStatus, at_ms: u64) -> bool {
        let Some(node) = self.nodes.get_mut(key) else {
            return false;
        };
        if at_ms < node.updated_ms {
            return false;
        }
        node.status = status;
        node.updated_ms = at_ms;
        if status == VeinStatus::Depleted {
            node.remaining = Some(0);
        }
        true
    }

    /// 从勘测层 [`Layer`] 同步实测读数与枯竭状态。
    pub fn sync_from_layer(&mut self, layer: &Layer) {
        for (key, entry) in &layer.entries {
            let Some(node) = self.nodes.get_mut(key) else {
                continue;
            };
            if let Some(r) = entry.reading {
                if r.at_ms >= node.updated_ms {
                    node.remaining = Some(r.remaining);
                    node.updated_ms = r.at_ms;
                    if r.remaining == 0 {
                        node.status = VeinStatus::Depleted;
                    }
                }
            }
        }
    }

    /// 按筛选条件返回所有匹配节点（按 [`SiteKey`] 升序）。
    pub fn filter_nodes(&self, filter: &OverlayFilter) -> Vec<&SiteOverlayNode> {
        self.nodes.values().filter(|n| filter.matches(n)).collect()
    }

    /// 按矩形区域（含节点覆盖半径相交）与筛选条件查询节点。
    pub fn query_rect(&self, rect: RectQuery, filter: &OverlayFilter) -> Vec<&SiteOverlayNode> {
        self.nodes
            .values()
            .filter(|n| rect.intersects_circle(n.pos[0], n.pos[2], n.radius) && filter.matches(n))
            .collect()
    }

    /// 团队共享合并：按 [`SiteKey`] 去重并合并每个节点。
    pub fn merge(&mut self, other: &Self) {
        for node in other.nodes.values() {
            self.upsert(node.clone());
        }
    }

    /// 编码为紧凑小端字节串。
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(OVERLAY_VERSION).u32(self.nodes.len() as u32);
        for node in self.nodes.values() {
            node.write_to(&mut w);
        }
        w.finish()
    }

    /// 从字节串严格校验并解码；拒绝未知版本、重复或未排序键与尾部多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        if r.u8()? != OVERLAY_VERSION {
            return Err("叠加层存档版本无效".into());
        }
        let n = r.u32()?;
        let mut out = Self::default();
        let mut prev: Option<SiteKey> = None;
        for _ in 0..n {
            let node = SiteOverlayNode::read_from(&mut r)?;
            let k = node.key();
            if prev.is_some_and(|p| p >= k) {
                return Err("叠加层键重复或未升序排列".into());
            }
            prev = Some(k);
            out.nodes.insert(k, node);
        }
        if !r.is_empty() {
            return Err("叠加层存档多余字节".into());
        }
        Ok(out)
    }
}
