//! 架空线路在工厂运行态里的接线：世界事件、投运时间、把投运的间隔配成远程输电对、存档和准星读数。

use mw_machine::Factory;
use mw_mod_gridline::{Fault, GridlineSite, LineView, Wire};
use mw_world::{BlockPos, BlockRegistry, Coord, World, WorldEvent};

use crate::FactoryState;

/// 首字节标记。
const TAG: u8 = b'G';
/// 编码长度。
const LEN: usize = 1 + 2 + 4 + 8 + 4 + 24;

/// 一个世界里的架空线路。
pub(crate) struct Gridline(GridlineSite);

impl Gridline {
    pub(crate) fn new(blocks: &dyn BlockRegistry) -> Self {
        Self(GridlineSite::new(blocks))
    }

    pub(crate) fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        self.0.apply(world, events);
    }

    /// 推进投运时间，让远程输电的配对和投运的线路一致。
    pub(crate) fn advance(&mut self, factory: &mut Factory, ms: u64) {
        self.0.advance(ms);
        let pairs = self.0.pairs();
        for bay in self.0.all_bays() {
            let want = pairs.iter().find_map(|&(a, b)| match bay {
                p if p == a => Some(b),
                p if p == b => Some(a),
                _ => None,
            });
            match (want, factory.cables.remote_partner(bay)) {
                (Some(w), have) if have != Some(w) => {
                    // 区块还没载入时配不上，下次再配。
                    let _ = factory.pair_remote(bay, w);
                }
                (None, Some(_)) => {
                    factory.unpair_remote(bay);
                }
                _ => {}
            }
        }
    }

    pub(crate) fn save(&self) -> Vec<u8> {
        self.0.save()
    }

    pub(crate) fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.0.load(bytes)
    }
}

/// 出线间隔的准星读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridCard {
    /// 0 是走通了，其余是走不通的原因。
    pub code: u8,
    /// 另有一回也在送电。
    pub ring: bool,
    /// 投运进度，千分数。
    pub progress: u32,
    /// 线路长度（格）。
    pub length: u64,
    /// 塔数。
    pub towers: u32,
    /// 出问题的那一格。
    pub at: [i64; 3],
}

impl GridCard {
    fn new(view: &LineView) -> Self {
        let (code, at) = match view.fault {
            None => (0, [0; 3]),
            Some(Fault::NoGantry) => (1, [0; 3]),
            Some(Fault::NoSwitchgear) => (2, [0; 3]),
            Some(Fault::NoTransformer) => (3, [0; 3]),
            Some(Fault::Blocked) => (4, [0; 3]),
            Some(Fault::Broken(p)) => (5, p),
            Some(Fault::NoFarBay(p)) => (6, p),
            Some(Fault::FarBay(p)) => (7, p),
        };
        Self {
            code,
            ring: view.ring,
            progress: view.progress,
            length: view.length,
            towers: u32::try_from(view.towers).unwrap_or(u32::MAX),
            at,
        }
    }

    /// 这段字节是不是线路读数。
    pub fn is_grid(bytes: &[u8]) -> bool {
        bytes.first() == Some(&TAG)
    }

    /// 编码为规范小端字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![TAG, self.code, u8::from(self.ring)];
        out.extend(self.progress.to_le_bytes());
        out.extend(self.length.to_le_bytes());
        out.extend(self.towers.to_le_bytes());
        out.extend(self.at.iter().flat_map(|v| v.to_le_bytes()));
        out
    }

    /// 解码并拒绝错误标记与长度不符。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let bad = || String::from("不是线路读数");
        if !Self::is_grid(bytes) || bytes.len() != LEN {
            return Err(bad());
        }
        let four = |i: usize| bytes[i..i + 4].try_into().map(u32::from_le_bytes);
        let eight = |i: usize| <[u8; 8]>::try_from(&bytes[i..i + 8]);
        let coord = |i: usize| eight(19 + 8 * i).map(i64::from_le_bytes);
        Ok(Self {
            code: bytes[1],
            ring: bytes[2] != 0,
            progress: four(3).map_err(|_| bad())?,
            length: eight(7).map(u64::from_le_bytes).map_err(|_| bad())?,
            towers: four(15).map_err(|_| bad())?,
            at: [
                coord(0).map_err(|_| bad())?,
                coord(1).map_err(|_| bad())?,
                coord(2).map_err(|_| bad())?,
            ],
        })
    }
}

impl FactoryState {
    /// `pos` 处出线间隔的线路读数；不是间隔为 `None`。
    pub fn grid_card(&self, pos: BlockPos) -> Option<GridCard> {
        self.gridline.0.view(pos).map(|v| GridCard::new(&v))
    }

    /// 中点在 `center` 水平 `radius` 格以内的导线跨段，近的在前。
    pub fn wire_marks(&self, center: [Coord; 3], radius: i32) -> Vec<Wire> {
        let away = |w: &Wire| {
            let off = |i: usize| (w.from[i] / 2 + w.to[i] / 2).abs_diff(center[i]);
            off(0).max(off(2))
        };
        let near = |w: &&Wire| away(w) <= u64::from(radius.unsigned_abs());
        let mut out: Vec<Wire> = self
            .gridline
            .0
            .wires()
            .iter()
            .filter(near)
            .copied()
            .collect();
        out.sort_by_key(away);
        out
    }
}
