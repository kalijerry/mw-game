//! 炽隙 1:8 传送门框几何校验与双向配对缓存账本（复用 `cinder_travel`，全确定性 `BTreeMap`）。

use std::collections::BTreeMap;

use crate::cinder_travel::{
    find_nearest_portal, portal_search_radius, scale_portal_horizontal, PortalCoordError,
    TravelDimension,
};
use crate::coords::{BlockPos, Coord};

/// 黑曜石传送门外框最小宽度（含两侧立柱）。
pub const PORTAL_MIN_OUTER_WIDTH: Coord = 4;
/// 黑曜石传送门外框最大宽度（含两侧立柱）。
pub const PORTAL_MAX_OUTER_WIDTH: Coord = 23;
/// 黑曜石传送门外框最小高度（含底边与顶边）。
pub const PORTAL_MIN_OUTER_HEIGHT: Coord = 5;
/// 黑曜石传送门外框最大高度（含底边与顶边）。
pub const PORTAL_MAX_OUTER_HEIGHT: Coord = 23;

/// 传送门矩形水平展开轴。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PortalAxis {
    /// 沿 X 轴展开（宽度方向为 +X）。
    X,
    /// 沿 Z 轴展开（宽度方向为 +Z）。
    Z,
}

/// 矩形黑曜石传送门外框描述。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PortalFrame {
    /// 左下角外框坐标 `(u=0, v=0)`。
    pub origin: BlockPos,
    /// 水平展开轴。
    pub axis: PortalAxis,
    /// 外框总宽度（4..=23）。
    pub outer_width: Coord,
    /// 外框总高度（5..=23）。
    pub outer_height: Coord,
}

impl PortalFrame {
    /// 内部净空宽度。
    pub const fn inner_width(self) -> Coord {
        self.outer_width - 2
    }
    /// 内部净空高度。
    pub const fn inner_height(self) -> Coord {
        self.outer_height - 2
    }
    /// 计算局部偏移 `(u, v)` 对应的世界坐标，溢出返回 `None`。
    pub fn checked_block_at(self, u: Coord, v: Coord) -> Option<BlockPos> {
        let (x, z) = match self.axis {
            PortalAxis::X => (self.origin.x.checked_add(u)?, self.origin.z),
            PortalAxis::Z => (self.origin.x, self.origin.z.checked_add(u)?),
        };
        Some(BlockPos::new(x, self.origin.y.checked_add(v)?, z))
    }
    /// 计算配对检索锚点（内部底层中点）。
    pub fn checked_anchor(self) -> Option<BlockPos> {
        let (w, h) = (self.outer_width, self.outer_height);
        is_valid_portal_size(w, h).then_some(())?;
        self.checked_block_at(w - 1, h - 1)?;
        self.checked_block_at(w / 2, 1)
    }
    /// 判断坐标是否位于内部净空矩形内。
    pub fn contains_interior(self, p: BlockPos) -> bool {
        let (w, h, o) = (self.outer_width, self.outer_height, self.origin);
        let Some(tr) = is_valid_portal_size(w, h)
            .then(|| self.checked_block_at(w - 1, h - 1))
            .flatten()
        else {
            return false;
        };
        let iy = p.y > o.y && p.y < tr.y;
        match self.axis {
            PortalAxis::X => iy && p.z == o.z && p.x > o.x && p.x < tr.x,
            PortalAxis::Z => iy && p.x == o.x && p.z > o.z && p.z < tr.z,
        }
    }
}

/// 传送门门框校验失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PortalFrameError {
    /// 外框尺寸 `(width, height)` 超出 `4×5..=23×23`。
    InvalidSize(Coord, Coord),
    /// 起点加外框尺寸溢出 64 位坐标。
    CoordOverflow,
    /// 非角点边框格不是黑曜石。
    MissingFrameBlock(BlockPos),
    /// 内部格未保持净空。
    BlockedInterior(BlockPos),
}

/// 判断外框尺寸是否在 `4×5..=23×23` 内。
pub const fn is_valid_portal_size(w: Coord, h: Coord) -> bool {
    w >= PORTAL_MIN_OUTER_WIDTH
        && w <= PORTAL_MAX_OUTER_WIDTH
        && h >= PORTAL_MIN_OUTER_HEIGHT
        && h <= PORTAL_MAX_OUTER_HEIGHT
}

/// 校验黑曜石门框矩形闭环与内部净空（四角格允许缺失）。
pub fn validate_portal_frame(
    f: PortalFrame,
    mut is_obs: impl FnMut(BlockPos) -> bool,
    mut is_clr: impl FnMut(BlockPos) -> bool,
) -> Result<PortalFrame, PortalFrameError> {
    let (w, h) = (f.outer_width, f.outer_height);
    if !is_valid_portal_size(w, h) {
        return Err(PortalFrameError::InvalidSize(w, h));
    }
    let (mu, mv) = (w - 1, h - 1);
    let err = PortalFrameError::CoordOverflow;
    f.checked_block_at(mu, mv).ok_or(err)?;
    for v in 0..h {
        for u in 0..w {
            let (eu, ev) = (u == 0 || u == mu, v == 0 || v == mv);
            if eu && ev {
                continue;
            }
            let pos = f.checked_block_at(u, v).ok_or(err)?;
            if (eu || ev) && !is_obs(pos) {
                return Err(PortalFrameError::MissingFrameBlock(pos));
            }
            if !(eu || ev || is_clr(pos)) {
                return Err(PortalFrameError::BlockedInterior(pos));
            }
        }
    }
    Ok(f)
}

/// 账本中的传送门唯一端点。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PortalEndpoint {
    /// 所在维度。
    pub dim: TravelDimension,
    /// 锚点坐标。
    pub anchor: BlockPos,
}
/// 账本记录的单座传送门条目。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortalEntry {
    /// 所在维度。
    pub dim: TravelDimension,
    /// 矩形外框。
    pub frame: PortalFrame,
    /// 缓存的配对目标端点。
    pub linked: Option<PortalEndpoint>,
}
type LedgerKey = ((u8, u16), BlockPos);
const fn dim_key(dim: TravelDimension) -> (u8, u16) {
    match dim {
        TravelDimension::Overworld => (0, 0),
        TravelDimension::CinderRift => (1, 0),
        TravelDimension::Other(id) => (2, id),
    }
}
const fn ep_key(ep: PortalEndpoint) -> LedgerKey {
    (dim_key(ep.dim), ep.anchor)
}
/// 确定性的 64 位 [`Coord`] 传送门双向配对缓存账本。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PortalLedger {
    entries: BTreeMap<LedgerKey, PortalEntry>,
}
impl PortalLedger {
    /// 创建空账本。
    pub const fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }
    /// 返回已登记传送门数量。
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    /// 判断账本是否为空。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    /// 登记传送门（调用方应先经 [`validate_portal_frame`] 校验材质与净空）。
    pub fn register(
        &mut self,
        dim: TravelDimension,
        frame: PortalFrame,
    ) -> Result<PortalEndpoint, PortalFrameError> {
        let (w, h) = (frame.outer_width, frame.outer_height);
        if !is_valid_portal_size(w, h) {
            return Err(PortalFrameError::InvalidSize(w, h));
        }
        let err = PortalFrameError::CoordOverflow;
        let anchor = frame.checked_anchor().ok_or(err)?;
        let (ep, linked) = (PortalEndpoint { dim, anchor }, None);
        self.clear_pointing_to(ep);
        self.entries
            .insert(ep_key(ep), PortalEntry { dim, frame, linked });
        Ok(ep)
    }
    /// 注销传送门并清除指向它的对端缓存。
    pub fn remove(&mut self, ep: PortalEndpoint) -> Option<PortalEntry> {
        let removed = self.entries.remove(&ep_key(ep));
        removed.is_some().then(|| self.clear_pointing_to(ep));
        removed
    }
    /// 查询端点记录。
    pub fn get(&self, ep: PortalEndpoint) -> Option<PortalEntry> {
        self.entries.get(&ep_key(ep)).copied()
    }
    /// 无副作用地按 1:8 换算与最近门规则检索目标维度候选门。
    pub fn find_nearest(
        &self,
        from_dim: TravelDimension,
        from_pos: BlockPos,
        dest: TravelDimension,
    ) -> Result<Option<PortalEndpoint>, PortalCoordError> {
        let (tx, tz) = scale_portal_horizontal(from_dim, dest, from_pos.x, from_pos.z)?;
        let dk = dim_key(dest);
        let lo = (dk, BlockPos::new(Coord::MIN, Coord::MIN, Coord::MIN));
        let cands: Vec<_> = self
            .entries
            .range(lo..)
            .take_while(|((k, _), _)| *k == dk)
            .map(|((_, p), _)| *p)
            .collect();
        let target = BlockPos::new(tx, from_pos.y, tz);
        let anchor = find_nearest_portal(target, &cands, portal_search_radius(dest));
        Ok(anchor.map(|anchor| PortalEndpoint { dim: dest, anchor }))
    }
    /// 解析并双向缓存 `from` 到 `dest` 的最近配对门。
    pub fn resolve_pair(
        &mut self,
        from: PortalEndpoint,
        dest: TravelDimension,
    ) -> Result<Option<PortalEndpoint>, PortalCoordError> {
        let Some(e) = self.get(from) else {
            return Ok(None);
        };
        if let Some(c) = e.linked.filter(|c| c.dim == dest && self.get(*c).is_some()) {
            return Ok(Some(c));
        }
        let found = self.find_nearest(from.dim, from.anchor, dest)?;
        if let Some(to) = found {
            self.clear_pointing_to(from);
            self.clear_pointing_to(to);
            self.set_link(from, Some(to));
            self.set_link(to, Some(from));
        }
        Ok(found)
    }
    /// 使指定端点的双向缓存失效。
    pub fn invalidate_link(&mut self, ep: PortalEndpoint) {
        self.set_link(ep, None);
        self.clear_pointing_to(ep);
    }
    /// 清空全部缓存配对。
    pub fn invalidate_all_links(&mut self) {
        self.entries.values_mut().for_each(|e| e.linked = None);
    }
    /// 按确定性顺序清空并重建主世界与炽隙间的双向配对，返回新建配对数。
    pub fn rebuild_links(&mut self) -> usize {
        self.invalidate_all_links();
        let keys: Vec<_> = self.entries.keys().copied().collect();
        let mut paired = 0;
        for (dk, anchor) in keys {
            let e = self.entries[&(dk, anchor)];
            if e.linked.is_some() {
                continue;
            }
            let dest = match e.dim {
                TravelDimension::Overworld => TravelDimension::CinderRift,
                TravelDimension::CinderRift => TravelDimension::Overworld,
                TravelDimension::Other(_) => continue,
            };
            let ep = PortalEndpoint { dim: e.dim, anchor };
            let Ok(Some(to)) = self.find_nearest(e.dim, anchor, dest) else {
                continue;
            };
            if self.get(to).is_some_and(|t| t.linked.is_none()) {
                self.set_link(ep, Some(to));
                self.set_link(to, Some(ep));
                paired += 1;
            }
        }
        paired
    }
    fn set_link(&mut self, ep: PortalEndpoint, target: Option<PortalEndpoint>) {
        if let Some(e) = self.entries.get_mut(&ep_key(ep)) {
            e.linked = target;
        }
    }
    fn clear_pointing_to(&mut self, target: PortalEndpoint) {
        self.entries
            .values_mut()
            .filter(|e| e.linked == Some(target))
            .for_each(|e| e.linked = None);
    }
}
