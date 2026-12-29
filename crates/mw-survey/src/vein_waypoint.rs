//! 矿脉叠加路标记录、持久化序列化（实现 [`Persist`]）与团队共享合并去重。

use crate::map_overlay::{icon_for_site, SiteOverlayNode, VeinStatus};
use crate::overlay_layer::OverlayLayer;
use crate::{SiteKey, SiteKind};
use mw_save::{Persist, Reader, Writer};
use std::collections::BTreeMap;

/// 矿脉叠加与路标独立存档域标识（不破坏既有 `survey` 域兼容性）。
pub const OVERLAY_DOMAIN: &str = "survey_overlay";
const WAYPOINT_VERSION: u8 = 1;
const SAVE_VERSION: u8 = 1;

/// 点击矿脉/流体脉节点生成的带图标路标记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VeinWaypoint {
    /// 关联场地键（含 64 位 `Coord`）。
    pub site: SiteKey,
    /// 矿种/流体图标标识。
    pub icon: String,
    /// 展示短标签。
    pub label: String,
    /// 主矿种/流体名。
    pub primary: String,
    /// 标点时的矿脉状态。
    pub status: VeinStatus,
    /// 最后更新的游戏毫秒时间戳（用于 LWW 团队合并）。
    pub updated_ms: u64,
    /// 是否处于激活显示状态（`false` 表示已删除墓碑，便于团队合并同步）。
    pub active: bool,
}

impl VeinWaypoint {
    /// 由叠加节点生成默认带矿种图标的激活路标。
    pub fn from_node(node: &SiteOverlayNode, at_ms: u64) -> Self {
        let label = if node.primary.is_empty() {
            match node.kind {
                SiteKind::Deposit => "矿脉".into(),
                SiteKind::FluidField => "流体脉".into(),
                SiteKind::Ruin => "遗迹".into(),
            }
        } else {
            node.primary.clone()
        };
        Self {
            site: node.key(),
            icon: icon_for_site(node.kind, &node.primary),
            label,
            primary: node.primary.clone(),
            status: node.status,
            updated_ms: at_ms,
            active: true,
        }
    }

    /// 合并两个同键路标（取较新时间戳；同刻优先保留激活状态）。
    pub fn merged(&self, other: &Self) -> Self {
        if other.updated_ms > self.updated_ms
            || (other.updated_ms == self.updated_ms && other.active && !self.active)
        {
            other.clone()
        } else {
            self.clone()
        }
    }

    fn write_to(&self, w: &mut Writer) {
        w.u8(self.site.kind as u8)
            .coords(self.site.pos)
            .str(&self.icon)
            .str(&self.label)
            .str(&self.primary)
            .u8(self.status.as_u8())
            .u64(self.updated_ms)
            .u8(u8::from(self.active));
    }

    fn read_from(r: &mut Reader<'_>) -> Result<Self, String> {
        let kind = match r.u8()? {
            0 => SiteKind::Deposit,
            1 => SiteKind::FluidField,
            2 => SiteKind::Ruin,
            _ => return Err("未知路标场地类型".into()),
        };
        let pos = r.coords()?;
        let icon = r.str()?.to_owned();
        let label = r.str()?.to_owned();
        let primary = r.str()?.to_owned();
        let status = VeinStatus::from_u8(r.u8()?).ok_or("未知路标矿脉状态")?;
        let updated_ms = r.u64()?;
        let active = match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err("路标激活标志无效".into()),
        };
        Ok(Self {
            site: SiteKey { kind, pos },
            icon,
            label,
            primary,
            status,
            updated_ms,
            active,
        })
    }
}

/// 矿脉路标簿：支持一键标点、墓碑删除、持久化序列化与团队合并去重。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VeinWaypointBook {
    items: BTreeMap<SiteKey, VeinWaypoint>,
}

impl VeinWaypointBook {
    /// 点击节点生成并写入带矿种图标的路标记录。
    pub fn pin_node(&mut self, node: &SiteOverlayNode, at_ms: u64) -> VeinWaypoint {
        let wp = VeinWaypoint::from_node(node, at_ms);
        self.upsert(wp.clone());
        wp
    }

    /// 使用自定义标签生成并写入路标记录。
    pub fn pin_with_label(
        &mut self,
        node: &SiteOverlayNode,
        label: impl Into<String>,
        at_ms: u64,
    ) -> VeinWaypoint {
        let mut wp = VeinWaypoint::from_node(node, at_ms);
        wp.label = label.into();
        self.upsert(wp.clone());
        wp
    }

    /// 插入或按 LWW 规则合并单条路标。
    pub fn upsert(&mut self, wp: VeinWaypoint) {
        let key = wp.site;
        self.items
            .entry(key)
            .and_modify(|prev| *prev = prev.merged(&wp))
            .or_insert(wp);
    }

    /// 标记指定场地路标为已删除（保留墓碑以支持团队共享合并）。
    pub fn remove(&mut self, key: &SiteKey, at_ms: u64) -> bool {
        let Some(wp) = self.items.get_mut(key) else {
            return false;
        };
        if at_ms < wp.updated_ms || !wp.active {
            return false;
        }
        wp.active = false;
        wp.updated_ms = at_ms;
        true
    }

    /// 查询指定场地的路标（包含墓碑）。
    pub fn get(&self, key: &SiteKey) -> Option<&VeinWaypoint> {
        self.items.get(key)
    }

    /// 列出所有激活状态的路标（按 [`SiteKey`] 升序）。
    pub fn active_waypoints(&self) -> Vec<&VeinWaypoint> {
        self.items.values().filter(|w| w.active).collect()
    }

    /// 激活路标数量。
    pub fn active_len(&self) -> usize {
        self.items.values().filter(|w| w.active).count()
    }

    /// 是否没有任何激活路标。
    pub fn is_empty(&self) -> bool {
        self.active_len() == 0
    }

    /// 团队共享合并去重（按 [`SiteKey`] 合并并保留较新记录）。
    pub fn merge(&mut self, other: &Self) {
        for wp in other.items.values() {
            self.upsert(wp.clone());
        }
    }

    /// 编码为紧凑小端字节串。
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(WAYPOINT_VERSION).u32(self.items.len() as u32);
        for wp in self.items.values() {
            wp.write_to(&mut w);
        }
        w.finish()
    }

    /// 从字节串严格校验并解码；拒绝未知版本、重复或未排序键与尾部多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        if r.u8()? != WAYPOINT_VERSION {
            return Err("路标簿存档版本无效".into());
        }
        let n = r.u32()?;
        let mut out = Self::default();
        let mut prev: Option<SiteKey> = None;
        for _ in 0..n {
            let wp = VeinWaypoint::read_from(&mut r)?;
            let k = wp.site;
            if prev.is_some_and(|p| p >= k) {
                return Err("路标键重复或未升序排列".into());
            }
            prev = Some(k);
            out.items.insert(k, wp);
        }
        if !r.is_empty() {
            return Err("路标簿存档多余字节".into());
        }
        Ok(out)
    }
}

/// 矿脉叠加层与路标簿的统一持久化容器（独立域 `survey_overlay`）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SurveyOverlaySave {
    /// 矿脉/流体脉叠加层。
    pub overlay: OverlayLayer,
    /// 带图标的矿脉路标簿。
    pub waypoints: VeinWaypointBook,
}

impl SurveyOverlaySave {
    /// 团队共享合并：同时合并叠加层与路标簿并按场地键去重。
    pub fn merge(&mut self, other: &Self) {
        self.overlay.merge(&other.overlay);
        self.waypoints.merge(&other.waypoints);
    }
}

impl Persist for SurveyOverlaySave {
    fn domain(&self) -> &'static str {
        OVERLAY_DOMAIN
    }

    fn save_state(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(SAVE_VERSION)
            .bytes(&self.overlay.encode())
            .bytes(&self.waypoints.encode());
        w.finish()
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = Reader::new(bytes);
        if r.u8()? != SAVE_VERSION {
            return Err("勘探叠加存档版本无效".into());
        }
        let overlay = OverlayLayer::decode(r.bytes()?)?;
        let waypoints = VeinWaypointBook::decode(r.bytes()?)?;
        if !r.is_empty() {
            return Err("勘探叠加存档多余字节".into());
        }
        *self = Self { overlay, waypoints };
        Ok(())
    }
}
